//! The one task that owns the machine: its driver, the job that is loaded, and the state that
//! every client sees. Clients ask it to do things through [`Request`]s and read the state from a
//! `watch` channel, so that a client that joins late has the current state at once.

use crate::config::Config;
use crate::protocol::{Connection, Job, MachineStatus, Snapshot};
use machine::fake::{FakeGrbl, Faults, Profile};
use machine::grbl::{self, Command, Driver, Event};
use machine::status::{State, Status};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::Duration;
use tokio::sync::{broadcast, mpsc, oneshot, watch};

/// What a client wants done.
#[derive(Debug)]
pub enum Action {
    Connect(String),
    Disconnect,
    /// The bytes of a toolpath.
    Upload(Vec<u8>),
    Start,
    Pause,
    Resume,
    Stop,
    Unlock,
}

pub struct Request {
    pub action: Action,
    /// What was done: for an upload, the number of lines of the job.
    pub reply: oneshot::Sender<Result<Option<u32>, String>>,
}

/// The ways to reach the hub.
#[derive(Clone)]
pub struct Handle {
    pub requests: mpsc::Sender<Request>,
    pub state: watch::Receiver<Snapshot>,
    /// Errors that belong to everybody: a machine that refused a command of the job.
    pub errors: broadcast::Sender<String>,
}

pub fn spawn(config: Arc<Config>) -> (Handle, impl Future<Output = ()>) {
    let (requests_tx, requests_rx) = mpsc::channel(32);
    let (state_tx, state_rx) = watch::channel(Snapshot::default());
    let (errors, _) = broadcast::channel(16);
    let handle = Handle {
        requests: requests_tx,
        state: state_rx,
        errors: errors.clone(),
    };
    let hub = Hub {
        config,
        state: state_tx,
        errors,
        snapshot: Snapshot::default(),
        driver: None,
        generation: 0,
        port: String::new(),
        lines: None,
    };
    (handle, hub.run(requests_rx))
}

struct Hub {
    config: Arc<Config>,
    state: watch::Sender<Snapshot>,
    errors: broadcast::Sender<String>,
    snapshot: Snapshot,
    driver: Option<Driver>,
    /// Which driver the events belong to, so that those of an old one are ignored.
    generation: u64,
    port: String,
    /// The G-code of the uploaded job.
    lines: Option<Vec<String>>,
}

/// Events of a driver, with the number of the driver.
type Tagged = (u64, Event);

impl Hub {
    async fn run(mut self, mut requests: mpsc::Receiver<Request>) {
        let (events_tx, mut events) = mpsc::channel::<Tagged>(256);
        loop {
            tokio::select! {
                request = requests.recv() => {
                    let Some(request) = request else { return };
                    let result = self.act(request.action, &events_tx);
                    let _ = request.reply.send(result);
                }
                Some((generation, event)) = events.recv() => {
                    if generation == self.generation {
                        self.on_event(event);
                    }
                }
            }
            let snapshot = self.snapshot.clone();
            self.state.send_if_modified(|current| {
                let changed = *current != snapshot;
                *current = snapshot;
                changed
            });
        }
    }

    fn running(&self) -> bool {
        matches!(self.snapshot.job, Job::Running { .. })
    }

    fn driver(&self) -> Result<&Driver, String> {
        self.driver
            .as_ref()
            .ok_or_else(|| "not connected".to_string())
    }

    fn act(
        &mut self,
        action: Action,
        events: &mpsc::Sender<Tagged>,
    ) -> Result<Option<u32>, String> {
        match action {
            Action::Connect(port) => self.connect(&port, events),
            Action::Disconnect => {
                if self.running() {
                    return Err("a job is running, stop it first".to_string());
                }
                self.driver()?.send(Command::Disconnect);
                self.driver = None;
                self.generation += 1;
                self.snapshot.connection = Connection::Disconnected;
                self.snapshot.status = None;
                Ok(None)
            }
            Action::Upload(bytes) => {
                if self.running() {
                    return Err("a job is running".to_string());
                }
                let toolpath =
                    toolpath::from_bytes(&bytes).map_err(|e| format!("not a toolpath: {e}"))?;
                let lines = post::gcode(&toolpath, &self.config.machine.profile)
                    .map_err(|e| format!("cannot make G-code of the toolpath: {e}"))?;
                let count = lines.len() as u32;
                self.snapshot.job = Job::Loaded { lines: count };
                self.lines = Some(lines);
                Ok(Some(count))
            }
            Action::Start => {
                if self.running() {
                    return Err("a job is running".to_string());
                }
                let lines = self.lines.clone().ok_or("no job is uploaded")?;
                self.send(Command::Start(lines)).map(|()| None)
            }
            Action::Pause => self.send(Command::Pause).map(|()| None),
            Action::Resume => self.send(Command::Resume).map(|()| None),
            Action::Stop => self.send(Command::Stop).map(|()| None),
            Action::Unlock => {
                if self.running() {
                    return Err("a job is running".to_string());
                }
                self.send(Command::Unlock).map(|()| None)
            }
        }
    }

    fn send(&self, command: Command) -> Result<(), String> {
        if self.driver()?.send(command) {
            Ok(())
        } else {
            Err("the driver has ended".to_string())
        }
    }

    fn connect(
        &mut self,
        port: &str,
        events: &mpsc::Sender<Tagged>,
    ) -> Result<Option<u32>, String> {
        if self.driver.is_some() {
            return Err("already connected".to_string());
        }
        let config = grbl::Config::default();
        let (driver, receiver) = if let Some(fake) = port.strip_prefix("fake:") {
            if !self.config.fake {
                return Err(
                    "fake machines are not allowed, set fake = true in the configuration"
                        .to_string(),
                );
            }
            let (profile, faults) = parse_fake(fake)?;
            let (device, _) = FakeGrbl::spawn(profile, faults);
            grbl::connect(device, config)
        } else {
            let device = machine::serial::open(port, self.config.machine.baud)
                .map_err(|e| format!("cannot open {port}: {e}"))?;
            grbl::connect(device, config)
        };
        self.generation += 1;
        self.driver = Some(driver);
        self.port = port.to_string();
        forward(receiver, self.generation, events.clone());
        Ok(None)
    }

    fn on_event(&mut self, event: Event) {
        match event {
            Event::Connected { version, status } => {
                self.snapshot.connection = Connection::Connected {
                    port: self.port.clone(),
                    version: version.map(|v| v.text),
                };
                self.snapshot.status = Some(convert(&status));
            }
            Event::Status(status) => self.snapshot.status = Some(convert(&status)),
            Event::JobStarted { lines } => {
                self.snapshot.job = Job::Running {
                    acked: 0,
                    total: lines as u32,
                    paused: false,
                };
            }
            Event::Progress { acked, total } => {
                if let Job::Running { paused, .. } = self.snapshot.job {
                    self.snapshot.job = Job::Running {
                        acked: acked as u32,
                        total: total as u32,
                        paused,
                    };
                }
            }
            Event::Paused | Event::Resumed => {
                if let Job::Running { acked, total, .. } = self.snapshot.job {
                    let paused = matches!(event, Event::Paused);
                    self.snapshot.job = Job::Running {
                        acked,
                        total,
                        paused,
                    };
                }
            }
            Event::Finished => self.snapshot.job = Job::Finished,
            Event::Stopped => self.snapshot.job = Job::Stopped,
            Event::Failed { reason } => self.snapshot.job = Job::Failed { reason },
            Event::Rejected { reason } | Event::UnlockFailed { reason } => {
                let _ = self.errors.send(reason);
            }
            Event::Unlocked => {}
            Event::Lost { reason } => {
                self.snapshot.connection = Connection::Lost { reason };
                self.snapshot.status = None;
                self.driver = None;
            }
        }
    }
}

/// Carries the events of a driver, which has a plain channel, into the async world.
fn forward(receiver: Receiver<Event>, generation: u64, events: mpsc::Sender<Tagged>) {
    thread::spawn(move || {
        while let Ok(event) = receiver.recv() {
            if events.blocking_send((generation, event)).is_err() {
                return;
            }
        }
    });
}

fn convert(status: &Status) -> MachineStatus {
    let state = match &status.state {
        State::Idle => "Idle",
        State::Run => "Run",
        State::Hold(_) => "Hold",
        State::Alarm => "Alarm",
        State::Door => "Door",
        State::Other(name) => name,
    };
    MachineStatus {
        state: state.to_string(),
        position: status.position,
    }
}

/// `laser` or `mill`, and after a `?` the faults of a machine made for a test, as in
/// `laser?line_ms=100&drop=3`: the time of the planner per line, and the replies after which the
/// connection is closed.
fn parse_fake(text: &str) -> Result<(Profile, Faults), String> {
    let (name, options) = text.split_once('?').unwrap_or((text, ""));
    let profile = match name {
        "laser" => Profile::laser(),
        "mill" => Profile::mill(),
        other => return Err(format!("there is no fake machine {other:?}")),
    };
    let mut faults = Faults::default();
    for option in options.split('&').filter(|o| !o.is_empty()) {
        let number = |value: &str| {
            value
                .parse::<u64>()
                .map_err(|_| format!("bad option {option:?}"))
        };
        match option.split_once('=') {
            Some(("line_ms", value)) => faults.line_time = Duration::from_millis(number(value)?),
            Some(("drop", value)) => faults.drop_after_lines = Some(number(value)? as usize),
            _ => return Err(format!("bad option {option:?}")),
        }
    }
    Ok((profile, faults))
}
