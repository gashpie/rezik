//! The driver of a machine that speaks GRBL.
//!
//! A driver owns the serial port in a thread of its own. It is told what to do through
//! [`Command`]s and says what happens through [`Event`]s, both on channels, so that a server
//! can use it from any thread. It does nothing to the machine that it was not told to do: connecting
//! only looks, and unlocking is a command of its own.
//!
//! The driver looks at the machine with `?` every few tenths of a second. That byte is answered at
//! once in every state, even while the machine is busy and does not answer the lines (the reply to
//! a final `M5` comes only when all the motion is done). So the machine is taken as lost only when
//! it says nothing at all for [`Config::silence_limit`], and not when an `ok` is late.

pub use crate::driver::{Command, Driver, Event, Lost, Version};
use crate::serial::Port;
use crate::status::{State, Status, parse_adjusted, parse_parameters, parse_status};
use crate::stream::{Streamer, Window, is_ok, prepare};
use crate::time::Limits;
use std::io::{self, ErrorKind};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

/// How long a homing cycle may take, during which the machine says nothing.
const HOMING_LIMIT: Duration = Duration::from_secs(180);

/// The size of the receive buffer when the machine does not say it: the careful value of a
/// classic GRBL.
const DEFAULT_RX_BUFFER: usize = 128;

#[derive(Debug, Clone)]
pub struct Config {
    /// How long a read waits for a byte. The driver looks at its commands in between.
    pub poll: Duration,
    /// How often the machine is asked for its status.
    pub status_every: Duration,
    /// How long the machine may say nothing at all before it is taken as lost.
    pub silence_limit: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            poll: Duration::from_millis(50),
            status_every: Duration::from_millis(200),
            silence_limit: Duration::from_secs(5),
        }
    }
}

/// Starts a driver on a port. It looks at the machine and then says [`Event::Connected`].
pub fn connect<P: Port>(port: P, config: Config) -> (Driver, Receiver<Event>) {
    let (command_tx, command_rx) = mpsc::channel();
    let (event_tx, event_rx) = mpsc::channel();
    let thread = thread::spawn(move || {
        let mut runner = Runner {
            port,
            config,
            events: event_tx,
            commands: command_rx,
            partial: Vec::new(),
            last_heard: Instant::now(),
            last_status_request: Instant::now(),
            status: None,
            offset: None,
            adjusted: (100, 100),
            version: None,
            job: None,
            homing: false,
            probe: None,
            closed: false,
        };
        runner.run();
    });
    (Driver::new(command_tx, thread), event_rx)
}

/// Why the loop ends.
enum Exit {
    /// Told to, or nobody listens any more.
    Disconnected,
    Lost(Lost, String),
}

type Run<T> = Result<T, Exit>;

struct Job {
    streamer: Streamer,
    paused: bool,
    last_progress: Instant,
    progress_sent: usize,
}

struct Runner<P: Port> {
    port: P,
    config: Config,
    events: Sender<Event>,
    commands: Receiver<Command>,
    /// The part of a line from the machine that has no end yet.
    partial: Vec<u8>,
    /// When a byte last came from the machine.
    last_heard: Instant,
    last_status_request: Instant,
    status: Option<Status>,
    /// The offset of the work coordinates that the machine said last.
    offset: Option<(f64, f64, f64)>,
    /// The feed and the power in % of what is programmed.
    adjusted: (u8, u8),
    version: Option<Version>,
    job: Option<Job>,
    /// A homing cycle runs. GRBL says nothing during it, not even to `?`.
    homing: bool,
    /// A probe runs: the thickness of its plate, and whether the machine said it touched.
    probe: Option<(f64, Option<bool>)>,
    /// Nobody receives the events any more.
    closed: bool,
}

/// `[VER:1.1h.20190825:]` and `[OPT:V,15,128]` of `$I`.
fn parse_version(lines: &[String]) -> Option<Version> {
    let ver = lines.iter().find_map(|l| l.strip_prefix("[VER:"))?;
    let text = ver.trim_end_matches(']').trim_end_matches(':').to_string();
    let rx_buffer = lines
        .iter()
        .find_map(|l| l.strip_prefix("[OPT:"))
        .and_then(|opt| {
            opt.trim_end_matches(']')
                .rsplit(',')
                .next()?
                .parse::<usize>()
                .ok()
        })
        .filter(|&n| n >= 16)
        .unwrap_or(DEFAULT_RX_BUFFER);
    Some(Version { text, rx_buffer })
}

/// The size of the planner in `[OPT:V,15,128]`.
fn parse_blocks(lines: &[String]) -> Option<usize> {
    let options = lines.iter().find_map(|l| l.strip_prefix("[OPT:"))?;
    options.split(',').nth(1)?.parse().ok().filter(|&n| n > 0)
}

fn lost_write(error: io::Error) -> Exit {
    Exit::Lost(Lost::Broken, format!("cannot write to the port: {error}"))
}

impl<P: Port> Runner<P> {
    fn run(&mut self) {
        let _ = self.port.set_poll_timeout(self.config.poll);
        let exit = match self.handshake() {
            Ok(()) => loop {
                if let Err(exit) = self.step() {
                    break exit;
                }
            },
            Err(exit) => exit,
        };
        if let Exit::Lost(why, reason) = exit {
            self.progress(true);
            if self.job.take().is_some() {
                self.emit(Event::Failed {
                    reason: reason.clone(),
                });
            }
            self.emit(Event::Lost { reason, why });
        }
    }

    fn emit(&mut self, event: Event) {
        if self.events.send(event).is_err() {
            self.closed = true;
        }
    }

    fn write(&mut self, bytes: &[u8]) -> Run<()> {
        self.port.write_all(bytes).map_err(lost_write)
    }

    /// What the port gives within the poll time, possibly nothing.
    fn read_chunk(&mut self) -> Run<Vec<u8>> {
        let mut chunk = [0u8; 256];
        match self.port.read(&mut chunk) {
            Ok(0) => Err(Exit::Lost(
                Lost::Broken,
                "the machine closed the connection".to_string(),
            )),
            Ok(n) => {
                self.last_heard = Instant::now();
                Ok(chunk[..n].to_vec())
            }
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted
                ) =>
            {
                Ok(Vec::new())
            }
            Err(e) => Err(Exit::Lost(
                Lost::Broken,
                format!("cannot read from the port: {e}"),
            )),
        }
    }

    /// The finished lines in what has come, without their line ends.
    fn lines_from(&mut self, bytes: &[u8]) -> Vec<String> {
        self.partial.extend_from_slice(bytes);
        let mut lines = Vec::new();
        while let Some(end) = self.partial.iter().position(|&b| b == b'\n') {
            let raw: Vec<u8> = self.partial.drain(..=end).collect();
            let text = String::from_utf8_lossy(&raw).trim().to_string();
            if !text.is_empty() {
                lines.push(text);
            }
        }
        lines
    }

    /// Reads for up to `limit` and shows every line to `visit`, until it says that it has what
    /// it waited for. False if the time ran out.
    fn read_until(&mut self, limit: Duration, mut visit: impl FnMut(&str) -> bool) -> Run<bool> {
        let deadline = Instant::now() + limit;
        while Instant::now() < deadline {
            let bytes = self.read_chunk()?;
            for line in self.lines_from(&bytes) {
                if visit(&line) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// Looks at the machine: its status, and its version if it listens to `$I`.
    fn handshake(&mut self) -> Run<()> {
        self.write(b"?")?;
        self.last_status_request = Instant::now();
        let mut status = None;
        self.read_until(self.config.silence_limit, |line| {
            status = parse_status(line);
            status.is_some()
        })?;
        let Some(status) = status else {
            return Err(Exit::Lost(
                Lost::Silent,
                format!(
                    "the machine does not answer: silence for {} ms",
                    self.config.silence_limit.as_millis()
                ),
            ));
        };
        // An alarm accepts `$I`. The door state ignores every line, so it is not asked there.
        let mut version = None;
        let mut limits = Limits::default();
        let listens = matches!(status.state, State::Idle | State::Alarm);
        if listens {
            self.write(b"$I\n")?;
            let mut lines = Vec::new();
            self.read_until(Duration::from_secs(2), |line| {
                lines.push(line.to_string());
                is_ok(line)
            })?;
            version = parse_version(&lines);
            limits.blocks = parse_blocks(&lines).unwrap_or(limits.blocks);
        }
        self.status = Some(status.clone());
        self.version = version.clone();
        self.emit(Event::Connected { version, status });
        if listens {
            self.read_offset()?;
            self.write(b"$$\n")?;
            let mut lines = Vec::new();
            self.read_until(Duration::from_secs(2), |line| {
                lines.push(line.to_string());
                is_ok(line) || line.starts_with("error")
            })?;
            limits.read(&lines);
            self.emit(Event::Limits(limits));
        }
        Ok(())
    }

    /// Asks the machine where its work zero is (`$#`). Not from `WCO:` in the reports: the
    /// mill (TTC450 Ultra) does not change that field when its zero is set.
    fn read_offset(&mut self) -> Run<()> {
        self.write(b"$#\n")?;
        let mut lines = Vec::new();
        self.read_until(Duration::from_secs(2), |line| {
            lines.push(line.to_string());
            is_ok(line.split('<').next().unwrap_or("").trim())
        })?;
        if let Some(offset) = parse_parameters(&lines)
            && self.offset != Some(offset)
        {
            self.offset = Some(offset);
            self.emit(Event::Offset(offset));
        }
        Ok(())
    }

    /// One turn of the loop.
    fn step(&mut self) -> Run<()> {
        loop {
            match self.commands.try_recv() {
                Ok(command) => self.command(command)?,
                Err(TryRecvError::Empty) => break,
                // The handle is gone, so nobody can tell the driver anything.
                Err(TryRecvError::Disconnected) => return Err(Exit::Disconnected),
            }
        }
        if let Some(job) = self.job.as_mut()
            && !job.paused
        {
            while let Some(line) = job.streamer.next_to_send() {
                self.port.write_all(line.as_bytes()).map_err(lost_write)?;
            }
        }
        if self.last_status_request.elapsed() >= self.config.status_every {
            self.write(b"?")?;
            self.last_status_request = Instant::now();
        }
        let bytes = self.read_chunk()?;
        for line in self.lines_from(&bytes) {
            self.line(&line)?;
        }
        self.progress(false);
        let limit = if self.homing {
            HOMING_LIMIT
        } else {
            self.config.silence_limit
        };
        if self.last_heard.elapsed() > limit {
            return Err(Exit::Lost(
                Lost::Silent,
                format!(
                    "no answer from the machine: silence for {} ms",
                    self.last_heard.elapsed().as_millis()
                ),
            ));
        }
        if self.closed {
            return Err(Exit::Disconnected);
        }
        Ok(())
    }

    /// A line from the machine: a status report, or a reply to a line of the job. A report may
    /// come glued to the end of a reply (`ok<Idle|...>`), because it is not sent as a line of its
    /// own, so the part before it is a reply and the rest a report.
    fn line(&mut self, line: &str) -> Run<()> {
        let (reply, report) = match line.find('<') {
            Some(at) => line.split_at(at),
            None => (line, ""),
        };
        if let Some(status) = parse_status(report) {
            self.on_status(status);
        }
        if let Some(adjusted) = parse_adjusted(report) {
            self.on_adjusted(adjusted);
        }
        let reply = reply.trim();
        if reply.is_empty() {
            return Ok(());
        }
        if let Some(code) = reply.strip_prefix("ALARM:").and_then(|n| n.parse().ok()) {
            self.emit(Event::Alarm(code));
            self.homing = false;
            if self.probe.take().is_some() {
                self.reject(format!("the probe touched nothing (alarm {code})"));
            }
            self.progress(true);
            if self.job.take().is_some() {
                self.halt()?;
                self.emit(Event::Failed {
                    reason: format!("the machine went into alarm {code}"),
                });
            }
            return Ok(());
        }
        // The answer to `$H` comes when the cycle is over.
        if self.homing && (is_ok(reply) || reply.starts_with("error")) {
            self.homing = false;
            if is_ok(reply) {
                self.emit(Event::Homed);
                return Ok(());
            }
        }
        // The place of the touch comes before the `ok` of the probe: `[PRB:0.000,0.000,-3.200:1]`.
        if let Some((_, touched)) = self.probe.as_mut()
            && reply.starts_with("[PRB:")
        {
            *touched = Some(reply.ends_with(":1]"));
            return Ok(());
        }
        if (is_ok(reply) || reply.starts_with("error"))
            && let Some((plate, touched)) = self.probe.take()
        {
            if !is_ok(reply) {
                self.reject(format!("the machine refused to probe: {reply}"));
            } else if touched == Some(true) {
                let line = format!("G10 L20 P1 Z{plate:.3}\n");
                self.set_zero(line.as_bytes(), Event::ZSet, "the zero of Z")?;
            } else {
                self.reject("the probe touched nothing".to_string());
            }
            return Ok(());
        }
        // Outside of a job only a jog and homing are answered here, and an `ok` says nothing new.
        if self.job.is_none() && reply.starts_with("error") {
            self.reject(format!("the machine refused the command: {reply}"));
        }
        if let Some(job) = self.job.as_mut()
            && let Err(error) = job.streamer.receive(format!("{reply}\n").as_bytes())
        {
            let reason = error.to_string();
            self.job = None;
            self.halt()?;
            self.emit(Event::Failed { reason });
        }
        Ok(())
    }

    fn on_adjusted(&mut self, (feed, power): (u8, u8)) {
        if self.adjusted != (feed, power) {
            self.adjusted = (feed, power);
            self.emit(Event::Adjusted { feed, power });
        }
    }

    fn on_status(&mut self, status: Status) {
        if self.status.as_ref() != Some(&status) {
            self.emit(Event::Status(status.clone()));
        }
        let idle = status.state == State::Idle;
        self.status = Some(status);
        // The last `ok` came before this report, so the motion is done when it says idle.
        if idle && self.job.as_ref().is_some_and(|job| job.streamer.done()) {
            self.progress(true);
            self.job = None;
            self.emit(Event::Finished);
        }
    }

    /// Says how far the job is, not more often than every 100 ms unless `now` or it is done.
    fn progress(&mut self, now: bool) {
        let Some(job) = self.job.as_mut() else { return };
        let acked = job.streamer.acked();
        let due =
            now || job.streamer.done() || job.last_progress.elapsed() >= Duration::from_millis(100);
        if acked != job.progress_sent && due {
            job.progress_sent = acked;
            job.last_progress = Instant::now();
            let total = job.streamer.total();
            self.emit(Event::Progress { acked, total });
        }
    }

    fn command(&mut self, command: Command) -> Run<()> {
        match command {
            Command::Start(lines) => self.start(lines)?,
            // GRBL answers every line, so nothing is paced.
            Command::Pace { .. } => {}
            Command::Pause => {
                if self.job.as_ref().is_some_and(|job| !job.paused) {
                    self.write(b"!")?;
                    self.job.as_mut().unwrap().paused = true;
                    self.emit(Event::Paused);
                }
            }
            Command::Resume => {
                if self.job.as_ref().is_some_and(|job| job.paused) {
                    self.write(b"~")?;
                    self.job.as_mut().unwrap().paused = false;
                    self.emit(Event::Resumed);
                }
            }
            Command::Stop => {
                // The answers that have come by now say how far the job is.
                self.progress(true);
                let had_job = self.job.take().is_some();
                self.halt()?;
                if had_job {
                    self.emit(Event::Stopped);
                }
            }
            Command::Unlock => self.unlock()?,
            Command::SetOrigin => {
                self.set_zero(b"G10 L20 P1 X0 Y0\n", Event::OriginSet, "the origin")?
            }
            Command::SetZ(z) => {
                let line = format!("G10 L20 P1 Z{z:.3}\n");
                self.set_zero(line.as_bytes(), Event::ZSet, "the zero of Z")?
            }
            Command::Probe {
                travel,
                feed,
                plate,
            } => self.probe(travel, feed, plate)?,
            Command::Jog {
                x,
                y,
                z,
                feed,
                relative,
            } => {
                let state = self.status.as_ref().map(|status| status.state.clone());
                let ready =
                    state == Some(State::Idle) || state == Some(State::Other("Jog".to_string()));
                if self.job.is_some() {
                    self.reject("a job is running".to_string());
                } else if !ready {
                    self.reject(format!("the machine is not idle ({state:?})"));
                } else {
                    let mode = if relative { "G91" } else { "G90" };
                    let z = if z == 0.0 {
                        String::new()
                    } else {
                        format!(" Z{z:.3}")
                    };
                    let line = format!("$J={mode} G21 X{x:.3} Y{y:.3}{z} F{feed:.0}\n");
                    self.write(line.as_bytes())?;
                }
            }
            Command::JogCancel => self.write(&[0x85])?,
            Command::Home => {
                let state = self.status.as_ref().map(|status| status.state.clone());
                if self.job.is_some() {
                    self.reject("a job is running".to_string());
                } else if self.homing {
                    self.reject("the machine is homing".to_string());
                } else if !matches!(state, Some(State::Idle | State::Alarm)) {
                    self.reject(format!("the machine is not idle ({state:?})"));
                } else {
                    self.write(b"$H\n")?;
                    self.homing = true;
                }
            }
            Command::AdjustFeed(by) => self.adjust(by, 0x90)?,
            Command::AdjustPower(by) => self.adjust(by, 0x99)?,
            Command::Disconnect => return Err(Exit::Disconnected),
        }
        Ok(())
    }

    fn reject(&mut self, reason: String) {
        self.emit(Event::Rejected { reason });
    }

    /// The bytes of GRBL for 100 %, +10, -10, +1 and -1 % follow one another from `first`. What they
    /// did comes with a report.
    fn adjust(&mut self, by: i8, first: u8) -> Run<()> {
        let steps = [0, 10, -10, 1, -1];
        match (0..).zip(steps).find(|&(_, step)| step == by) {
            _ if self.job.is_none() => self.reject("no job is running".to_string()),
            Some((at, _)) => self.write(&[first + at])?,
            None => self.reject(format!("a step of {by} % is not possible")),
        }
        Ok(())
    }

    fn not_started(&mut self, reason: String) {
        self.emit(Event::NotStarted { reason });
    }

    fn start(&mut self, lines: Vec<String>) -> Run<()> {
        if self.job.is_some() {
            self.not_started("a job is running".to_string());
            return Ok(());
        }
        let state = self.status.as_ref().map(|status| status.state.clone());
        if state != Some(State::Idle) {
            self.not_started(format!("the machine is not idle ({state:?})"));
            return Ok(());
        }
        if lines.is_empty() {
            self.not_started("the job has no lines".to_string());
            return Ok(());
        }
        let rx_buffer = self
            .version
            .as_ref()
            .map_or(DEFAULT_RX_BUFFER, |v| v.rx_buffer);
        match Streamer::new(lines, Window::Counting(rx_buffer)) {
            Err(error) => self.not_started(error.to_string()),
            Ok(streamer) => {
                // What was changed in the job before must not be in this one.
                self.write(&[0x90, 0x99])?;
                self.on_adjusted((100, 100));
                let total = streamer.total();
                self.job = Some(Job {
                    streamer,
                    paused: false,
                    last_progress: Instant::now(),
                    progress_sent: 0,
                });
                self.emit(Event::JobStarted { lines: total });
            }
        }
        Ok(())
    }

    /// Stop in steps: feed hold, wait (at most a second) until the machine stands, then a soft reset,
    /// which also switches the laser off, wait for its banner, and look at the machine again.
    fn halt(&mut self) -> Run<()> {
        // A reset ends a homing cycle and a probe too.
        self.homing = false;
        self.probe = None;
        self.write(b"!")?;
        let hold_by = Instant::now() + Duration::from_secs(1);
        loop {
            self.write(b"?")?;
            let mut stopped = false;
            let mut reports = Vec::new();
            self.read_until(Duration::from_millis(150), |line| {
                if let Some(status) = parse_status(line) {
                    // Hold:1 is still slowing down, and a reset then loses the position.
                    stopped = !matches!(status.state, State::Run | State::Hold(1));
                    reports.push(status);
                }
                stopped
            })?;
            for status in reports {
                self.on_status(status);
            }
            if stopped || Instant::now() > hold_by {
                break;
            }
        }
        self.write(&[0x18])?;
        let banner = self.read_until(Duration::from_secs(5), |line| line.contains("Grbl"))?;
        if !banner {
            return Err(Exit::Lost(
                Lost::Silent,
                "no answer to the soft reset".to_string(),
            ));
        }
        self.write(b"?")?;
        let mut report = None;
        self.read_until(Duration::from_secs(2), |line| {
            report = parse_status(line);
            report.is_some()
        })?;
        if let Some(status) = report {
            self.on_status(status);
        }
        // The reset has put them back.
        self.on_adjusted((100, 100));
        self.partial.clear();
        Ok(())
    }

    /// Makes the place of the head the work zero and waits for the answer of the machine.
    /// Sends a `G10 L20` and waits for its answer. `what` is said when it is refused.
    fn set_zero(&mut self, line: &[u8], done: Event, what: &str) -> Run<()> {
        let state = self.status.as_ref().map(|status| status.state.clone());
        if self.job.is_some() {
            self.reject("a job is running".to_string());
            return Ok(());
        }
        if state != Some(State::Idle) {
            self.reject(format!("the machine is not idle ({state:?})"));
            return Ok(());
        }
        self.write(line)?;
        let mut answer = None;
        self.read_until(Duration::from_secs(2), |line| {
            // A report may be glued to the reply, see `line`.
            let reply = line.split('<').next().unwrap_or("").trim();
            if is_ok(reply) || reply.starts_with("error") {
                answer = Some(reply.to_string());
            }
            answer.is_some()
        })?;
        match answer.as_deref() {
            Some(reply) if is_ok(reply) => {
                self.emit(done);
                self.read_offset()?;
            }
            Some(reply) => self.reject(format!("the machine refused to set {what}: {reply}")),
            None => self.reject(format!("no answer to setting {what}")),
        }
        Ok(())
    }

    /// Starts a probe down in Z. The target is absolute in the work coordinates (jobs leave the
    /// machine in `G90`), so the height has to be known from a report. The answer is waited for
    /// in `line`, because the probe takes as long as the tool goes down and a Stop must still work.
    fn probe(&mut self, travel: f64, feed: f64, plate: f64) -> Run<()> {
        let status = self.status.as_ref();
        let state = status.map(|status| status.state.clone());
        let height = status
            .and_then(|status| status.position)
            .zip(self.offset)
            .map(|(position, offset)| position.2 - offset.2);
        if self.job.is_some() {
            self.reject("a job is running".to_string());
        } else if state != Some(State::Idle) {
            self.reject(format!("the machine is not idle ({state:?})"));
        } else if let Some(height) = height {
            let target = height - travel;
            self.write(format!("G90 G38.2 Z{target:.3} F{feed:.0}\n").as_bytes())?;
            self.probe = Some((plate, None));
        } else {
            self.reject("the height of the tool is not known yet".to_string());
        }
        Ok(())
    }

    fn unlock(&mut self) -> Run<()> {
        if self.job.is_some() {
            self.reject("a job is running".to_string());
            return Ok(());
        }
        let result = prepare(&mut self.port, true);
        self.partial.clear();
        self.last_heard = Instant::now();
        match result {
            Ok(text) => {
                if let Some(status) = parse_status(&text) {
                    self.on_status(status);
                }
                self.emit(Event::Unlocked);
            }
            Err(error) => self.emit(Event::UnlockFailed {
                reason: error.to_string(),
            }),
        }
        Ok(())
    }
}
