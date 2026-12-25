//! The driver of a plotter that speaks HPGL and never answers.
//!
//! The plotter has no flow control and says nothing, so the driver cannot know what it does. It
//! sends one command, waits as long as the move of that command takes at the speed of the
//! machine (and as long as the tool takes to go up or down, when the command changes that), and
//! sends the next one. So the memory of the plotter never holds more than what the
//! head has not reached yet. The speed is the one that the user set on the panel of the plotter:
//! with a higher number here the memory overflows and the cut is ruined.
//!
//! What follows from the silence: there is no state and no position but the one that is counted from the pace, the head is moved and the
//! origin is set on the panel, a stop or a pause only stops the sending (what the plotter has
//! already got is still carried out), and a lost machine is known only when the system refuses a
//! write or a read, as it does for a USB adapter that was pulled out.

use crate::driver::{Command, Driver, Event, Lost};
use crate::serial::Port;
use crate::status::{State, Status};
use std::io::ErrorKind;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct Config {
    /// How long a read waits. The driver looks at its commands in between.
    pub poll: Duration,
    /// The speed of the head, in mm/s, as it is set on the panel of the plotter.
    pub speed: f64,
    /// How long the plotter takes to lift or lower its tool, with the stop and the start of the
    /// head around it. Without it the driver gets ahead of a job of many short lines, and a pause
    /// or a stop comes late.
    pub tool_time: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            poll: Duration::from_millis(20),
            speed: 100.0,
            tool_time: Duration::from_millis(80),
        }
    }
}

/// The units of HPGL in a millimetre.
pub(crate) const UNITS_PER_MM: f64 = 40.0;

/// How often the progress of a job is told at most.
const PROGRESS_EVERY: Duration = Duration::from_millis(100);

/// How often it is told where the head should be.
const STATUS_EVERY: Duration = Duration::from_millis(200);

/// The place that a command moves to, if it is a move: `PU10,20;` and `PD10,20;`.
pub fn target(command: &str) -> Option<(i64, i64)> {
    let numbers = command
        .strip_prefix("PU")
        .or_else(|| command.strip_prefix("PD"))?
        .strip_suffix(';')?;
    let (x, y) = numbers.split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

/// How long the head needs from `from` to `to`, both in units of HPGL.
pub fn move_time(from: (i64, i64), to: (i64, i64), speed: f64) -> Duration {
    let units = (((to.0 - from.0).pow(2) + (to.1 - from.1).pow(2)) as f64).sqrt();
    Duration::from_secs_f64(units / UNITS_PER_MM / speed)
}

/// Follows the head through the commands of a job, which starts at the origin with the tool up.
#[derive(Debug, Default)]
pub struct Pace {
    /// Where the last command moves the head to, and whether it put the tool down.
    at: (i64, i64),
    down: bool,
}

impl Pace {
    /// How long the plotter takes for the next command.
    pub fn take(&mut self, line: &str, config: &Config) -> Duration {
        let Some(to) = target(line) else {
            return Duration::ZERO;
        };
        let mut time = move_time(self.at, to, config.speed);
        self.at = to;
        let down = line.starts_with("PD");
        if down != self.down {
            time += config.tool_time;
            self.down = down;
        }
        time
    }
}

/// Where the head should be, in mm from the origin: the plotter does not say it, but the commands are sent at its pace.
fn on_the_way(job: &Job, to: (i64, i64), now: Instant) -> (f64, f64, f64) {
    let whole = (job.free_at - job.began).as_secs_f64();
    let part = if whole > 0.0 {
        ((now - job.began).as_secs_f64() / whole).min(1.0)
    } else {
        1.0
    };
    let between = |from: i64, to: i64| (from as f64 + (to - from) as f64 * part) / UNITS_PER_MM;
    (between(job.from.0, to.0), between(job.from.1, to.1), 0.0)
}

/// Starts a driver on a port. It sends nothing until it is given a job.
pub fn connect<P: Port>(port: P, config: Config) -> (Driver, Receiver<Event>) {
    let (command_tx, command_rx) = mpsc::channel();
    let (event_tx, event_rx) = mpsc::channel();
    let thread = thread::spawn(move || {
        Runner {
            port,
            config,
            events: event_tx,
            commands: command_rx,
            job: None,
            pace: Pace::default(),
            aimed: None,
        }
        .run();
    });
    (Driver::new(command_tx, thread), event_rx)
}

struct Job {
    lines: Vec<String>,
    sent: usize,
    paused: bool,
    /// When the move of the last command that was sent has ended.
    free_at: Instant,
    /// Where and when that move began.
    from: (i64, i64),
    began: Instant,
    last_progress: Instant,
    last_status: Instant,
}

struct Runner<P: Port> {
    port: P,
    config: Config,
    events: Sender<Event>,
    commands: Receiver<Command>,
    job: Option<Job>,
    /// Where the commands that were sent have moved the head.
    pace: Pace,
    /// The head was sent to a place since the last job, and this is when it gets there.
    aimed: Option<Instant>,
}

fn idle() -> Status {
    Status {
        state: State::Idle,
        position: None,
        probe: false,
    }
}

impl<P: Port> Runner<P> {
    fn run(&mut self) {
        let _ = self.port.set_poll_timeout(self.config.poll);
        self.emit(Event::Connected {
            version: None,
            status: idle(),
        });
        let lost = loop {
            match self.step() {
                Ok(true) => {}
                Ok(false) => return,
                Err(reason) => break reason,
            }
        };
        if self.job.take().is_some() {
            self.emit(Event::Failed {
                reason: lost.clone(),
            });
        }
        self.emit(Event::Lost {
            reason: lost,
            why: Lost::Broken,
        });
    }

    fn emit(&mut self, event: Event) {
        let _ = self.events.send(event);
    }

    fn reject(&mut self, what: &str) {
        self.emit(Event::Rejected {
            reason: format!("a plotter cannot {what} from the application: use its panel"),
        });
    }

    fn write(&mut self, line: &str) -> Result<(), String> {
        self.port
            .write_all(line.as_bytes())
            .and_then(|()| self.port.flush())
            .map_err(|e| format!("cannot write to the port: {e}"))
    }

    /// Waits for at most `limit`. The plotter says nothing, so a read only waits, and tells when
    /// the line is gone.
    fn wait(&mut self, limit: Duration) -> Result<(), String> {
        let _ = self
            .port
            .set_poll_timeout(limit.max(Duration::from_millis(1)));
        let mut ignored = [0u8; 64];
        match self.port.read(&mut ignored) {
            Ok(0) => Err("the machine closed the connection".to_string()),
            Ok(_) => Ok(()),
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted
                ) =>
            {
                Ok(())
            }
            Err(e) => Err(format!("cannot read from the port: {e}")),
        }
    }

    /// One turn of the loop. `Ok(false)` ends the driver, an error is a lost machine.
    fn step(&mut self) -> Result<bool, String> {
        loop {
            match self.commands.try_recv() {
                Ok(command) => {
                    if !self.obey(command)? {
                        return Ok(false);
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(false),
            }
        }
        let now = Instant::now();
        let Some(job) = &mut self.job else {
            self.wait(self.config.poll)?;
            return Ok(true);
        };
        if job.last_status.elapsed() >= STATUS_EVERY {
            job.last_status = now;
            let status = Status {
                state: State::Run,
                position: Some(on_the_way(job, self.pace.at, now)),
                probe: false,
            };
            let _ = self.events.send(Event::Status(status));
        }
        if job.paused || now < job.free_at {
            let limit = job
                .free_at
                .saturating_duration_since(now)
                .min(self.config.poll);
            let limit = if job.paused { self.config.poll } else { limit };
            self.wait(limit)?;
            return Ok(true);
        }
        if job.sent == job.lines.len() {
            // The move of the last command has ended.
            self.job = None;
            self.emit(Event::Finished);
            self.emit(Event::Status(idle()));
            return Ok(true);
        }
        let line = job.lines[job.sent].clone();
        self.write(&line)?;
        let job = self.job.as_mut().expect("a job runs");
        job.sent += 1;
        job.from = self.pace.at;
        job.began = Instant::now();
        job.free_at = job.began + self.pace.take(&line, &self.config);
        let (sent, total) = (job.sent, job.lines.len());
        if sent == total || job.last_progress.elapsed() >= PROGRESS_EVERY {
            job.last_progress = Instant::now();
            self.emit(Event::Progress { acked: sent, total });
        }
        Ok(true)
    }

    /// `Ok(false)` ends the driver.
    fn obey(&mut self, command: Command) -> Result<bool, String> {
        match command {
            Command::Start(lines) => {
                if self.job.is_some() {
                    self.emit(Event::NotStarted {
                        reason: "a job is running".to_string(),
                    });
                    return Ok(true);
                }
                self.emit(Event::JobStarted { lines: lines.len() });
                self.emit(Event::Status(Status {
                    state: State::Run,
                    position: None,
                    probe: false,
                }));
                // The head was sent somewhere and may still be on the way, or the panel puts it at the origin before a job,
                // or it stands where the last job has left it: then the longer way is counted.
                let aimed = self.aimed.take();
                let first = lines
                    .iter()
                    .find_map(|line| target(line))
                    .unwrap_or_default();
                let far = |from| move_time(from, first, self.config.speed);
                if aimed.is_none() && far((0, 0)) >= far(self.pace.at) {
                    self.pace = Pace::default();
                }
                self.job = Some(Job {
                    lines,
                    sent: 0,
                    paused: false,
                    free_at: aimed.unwrap_or_else(Instant::now),
                    from: self.pace.at,
                    began: Instant::now(),
                    last_progress: Instant::now(),
                    last_status: Instant::now(),
                });
            }
            Command::Pace { speed, tool_time } => {
                self.config.speed = speed;
                self.config.tool_time = tool_time;
            }
            Command::Pause => {
                if let Some(job) = &mut self.job
                    && !job.paused
                {
                    job.paused = true;
                    self.emit(Event::Paused);
                }
            }
            Command::Resume => {
                if let Some(job) = &mut self.job
                    && job.paused
                {
                    job.paused = false;
                    self.emit(Event::Resumed);
                }
            }
            Command::Stop => {
                if let Some(job) = self.job.take() {
                    // Nothing more is sent, but the tool must not stay down where the plotter
                    // ends what it has got.
                    if job.sent > 0 {
                        self.write(&format!("PU{},{};", self.pace.at.0, self.pace.at.1))?;
                    }
                    self.emit(Event::Stopped);
                    self.emit(Event::Status(idle()));
                }
            }
            Command::Unlock => self.reject("be unlocked"),
            Command::SetOrigin | Command::SetZ(_) => self.reject("set the origin"),
            Command::Probe { .. } => self.reject("probe"),
            // The raised head goes to a place that is counted from the origin.
            Command::Jog {
                x,
                y,
                relative: false,
                ..
            } if self.job.is_none() => {
                let units = |mm: f64| (mm * UNITS_PER_MM).round() as i64;
                let to = (units(x), units(y));
                let line = format!("PU{},{};", to.0, to.1);
                self.write(&line)?;
                let now = Instant::now();
                let free = self.aimed.map_or(now, |at| at.max(now));
                self.aimed = Some(free + self.pace.take(&line, &self.config));
                let mm = |units: i64| units as f64 / UNITS_PER_MM;
                self.emit(Event::Status(Status {
                    position: Some((mm(to.0), mm(to.1), 0.0)),
                    ..idle()
                }));
            }
            Command::Jog { .. } | Command::JogCancel => self.reject("move the head"),
            Command::Home => self.reject("home"),
            Command::AdjustFeed(_) | Command::AdjustPower(_) => self.reject("change its speed"),
            Command::Disconnect => return Ok(false),
        }
        Ok(true)
    }
}
