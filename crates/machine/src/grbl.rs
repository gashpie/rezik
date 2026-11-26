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

use crate::serial::Port;
use crate::status::{State, Status, parse_offset, parse_status};
use crate::stream::{Streamer, Window, is_ok, prepare};
use std::io::{self, ErrorKind};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::{self, JoinHandle};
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

/// What `$I` said, if the machine could be asked.
#[derive(Debug, Clone, PartialEq)]
pub struct Version {
    /// For example `1.1h.20190825` of grbl-sim or `1.5C.20220217` of the laser.
    pub text: String,
    /// The receive buffer in bytes: the last number of `[OPT:...]`, or the careful 128.
    pub rx_buffer: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Cut these lines. Only when the machine is idle and nothing runs.
    Start(Vec<String>),
    Pause,
    Resume,
    /// Feed hold, then a soft reset, which also switches the laser off. Always carried out.
    Stop,
    /// Clear an alarm (`$X`) or the door state (soft reset). It skips a lock of the machine, so
    /// it happens only when it is asked for, and not while a job runs.
    Unlock,
    /// Make the place of the head the zero of the work coordinates G54 (`G10 L20 P1 X0 Y0`). Only
    /// when the machine is idle and nothing runs.
    SetOrigin,
    /// Move the head (`$J=`): by `x` and `y` mm if `relative`, or to that place of the work
    /// coordinates. In mm/min. Only when the machine is idle or jogs already, and nothing runs.
    Jog {
        x: f64,
        y: f64,
        feed: f64,
        relative: bool,
    },
    /// Stop the jogs (0x85), as when the button is let go. It does nothing to a job.
    JogCancel,
    /// Run the homing cycle (`$H`). Only when the machine is idle or in alarm, and nothing runs.
    /// The driver sends it whenever it is told to: whether a machine may home is decided above.
    Home,
    /// End the driver. The machine is left as it is.
    Disconnect,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The machine has been looked at. The version is `None` in a state that ignores `$I`.
    Connected {
        version: Option<Version>,
        status: Status,
    },
    /// The state or the position changed.
    Status(Status),
    JobStarted {
        lines: usize,
    },
    Progress {
        acked: usize,
        total: usize,
    },
    Paused,
    Resumed,
    /// Every line is answered and the machine is idle again.
    Finished,
    /// The job was stopped by a `Stop`.
    Stopped,
    /// The job has failed, and the machine was held and reset.
    Failed {
        reason: String,
    },
    /// A command was not carried out, and why.
    Rejected {
        reason: String,
    },
    Unlocked,
    /// The work zero is where the head stands.
    OriginSet,
    /// The homing cycle has ended and the machine knows where it is.
    Homed,
    /// The machine went into an alarm, with its number (`ALARM:9`).
    Alarm(u8),
    /// Where the work zero is in the coordinates of the machine, when the machine says it and it
    /// is not what it was.
    Offset((f64, f64, f64)),
    UnlockFailed {
        reason: String,
    },
    /// The machine is gone: the connection closed, an error of the port, or silence. The driver
    /// has ended.
    Lost {
        reason: String,
        why: Lost,
    },
}

/// In which way a machine is gone, for a text that a user understands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lost {
    /// Nothing answers like GRBL: the wrong port or speed, or the machine is switched off.
    Silent,
    /// The line itself failed: the cable was pulled out, or the machine closed it.
    Broken,
}

/// The handle of a driver.
pub struct Driver {
    commands: Sender<Command>,
    thread: Option<JoinHandle<()>>,
}

impl Driver {
    /// Gives a command. False if the driver has ended.
    pub fn send(&self, command: Command) -> bool {
        self.commands.send(command).is_ok()
    }

    /// Waits until the driver has ended.
    pub fn join(mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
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
            version: None,
            job: None,
            homing: false,
            closed: false,
        };
        runner.run();
    });
    let driver = Driver {
        commands: command_tx,
        thread: Some(thread),
    };
    (driver, event_rx)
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
    version: Option<Version>,
    job: Option<Job>,
    /// A homing cycle runs. GRBL says nothing during it, not even to `?`.
    homing: bool,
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
        if matches!(status.state, State::Idle | State::Alarm) {
            self.write(b"$I\n")?;
            let mut lines = Vec::new();
            self.read_until(Duration::from_secs(2), |line| {
                lines.push(line.to_string());
                is_ok(line)
            })?;
            version = parse_version(&lines);
        }
        self.status = Some(status.clone());
        self.version = version.clone();
        self.emit(Event::Connected { version, status });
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
        if let Some(offset) = parse_offset(report)
            && self.offset != Some(offset)
        {
            self.offset = Some(offset);
            self.emit(Event::Offset(offset));
        }
        if let Some(status) = parse_status(report) {
            self.on_status(status);
        }
        let reply = reply.trim();
        if reply.is_empty() {
            return Ok(());
        }
        if let Some(code) = reply.strip_prefix("ALARM:").and_then(|n| n.parse().ok()) {
            self.emit(Event::Alarm(code));
            self.homing = false;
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
            Command::Start(lines) => self.start(lines),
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
                let had_job = self.job.take().is_some();
                self.halt()?;
                if had_job {
                    self.emit(Event::Stopped);
                }
            }
            Command::Unlock => self.unlock()?,
            Command::SetOrigin => self.set_origin()?,
            Command::Jog {
                x,
                y,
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
                    self.write(format!("$J={mode} G21 X{x:.3} Y{y:.3} F{feed:.0}\n").as_bytes())?;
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
            Command::Disconnect => return Err(Exit::Disconnected),
        }
        Ok(())
    }

    fn reject(&mut self, reason: String) {
        self.emit(Event::Rejected { reason });
    }

    fn start(&mut self, lines: Vec<String>) {
        if self.job.is_some() {
            return self.reject("a job is running".to_string());
        }
        let state = self.status.as_ref().map(|status| status.state.clone());
        if state != Some(State::Idle) {
            return self.reject(format!("the machine is not idle ({state:?})"));
        }
        if lines.is_empty() {
            return self.reject("the job has no lines".to_string());
        }
        let rx_buffer = self
            .version
            .as_ref()
            .map_or(DEFAULT_RX_BUFFER, |v| v.rx_buffer);
        match Streamer::new(lines, Window::Counting(rx_buffer)) {
            Err(error) => self.reject(error.to_string()),
            Ok(streamer) => {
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
    }

    /// Stop in steps: feed hold, wait (at most a second) until the machine stands, then a soft reset,
    /// which also switches the laser off, wait for its banner, and look at the machine again.
    fn halt(&mut self) -> Run<()> {
        // A reset ends a homing cycle too.
        self.homing = false;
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
        self.partial.clear();
        Ok(())
    }

    /// Makes the place of the head the work zero and waits for the answer of the machine.
    fn set_origin(&mut self) -> Run<()> {
        let state = self.status.as_ref().map(|status| status.state.clone());
        if self.job.is_some() {
            self.reject("a job is running".to_string());
            return Ok(());
        }
        if state != Some(State::Idle) {
            self.reject(format!("the machine is not idle ({state:?})"));
            return Ok(());
        }
        self.write(b"G10 L20 P1 X0 Y0\n")?;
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
            Some(reply) if is_ok(reply) => self.emit(Event::OriginSet),
            Some(reply) => self.reject(format!("the machine refused to set the origin: {reply}")),
            None => self.reject("no answer to setting the origin".to_string()),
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
