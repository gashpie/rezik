//! The one task that owns the machine: its driver, the job that is loaded, and the state that
//! every client sees. Clients ask it to do things through [`Request`]s and read the state from a
//! `watch` channel, so that a client that joins late has the current state at once.

use crate::config::{Config, MachineConfig};
use crate::protocol::{Connection, Fault, Job, MachineSettings, MachineStatus, Snapshot};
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
    SetOrigin,
    /// By this many mm of the drawing.
    Jog(f64, f64),
    JogCancel,
    Outline,
    GoToOrigin,
    Home,
    SetSettings(MachineSettings),
}

pub struct Request {
    pub action: Action,
    /// What was done: for an upload, the number of lines of the job.
    /// A failure is its message and its kind.
    pub reply: oneshot::Sender<Result<Option<u32>, (String, Fault)>>,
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
    let snapshot = Snapshot {
        homing_allowed: config.machine.homing,
        settings: MachineSettings::from(&config.machine),
        ..Snapshot::default()
    };
    // The first state already has what the configuration says, for a client that comes before
    // anything happens.
    let (state_tx, state_rx) = watch::channel(snapshot.clone());
    let (errors, _) = broadcast::channel(16);
    let handle = Handle {
        requests: requests_tx,
        state: state_rx,
        errors: errors.clone(),
    };
    let hub = Hub {
        machine: config.machine.clone(),
        config,
        state: state_tx,
        errors,
        snapshot,
        driver: None,
        generation: 0,
        port: String::new(),
        lines: None,
        outline: None,
        outlining: false,
        position: None,
        offset: None,
        fault: Fault::Other,
    };
    (handle, hub.run(requests_rx))
}

struct Hub {
    /// As the server was started; the settings of the machine may have changed since.
    config: Arc<Config>,
    /// The settings of the machine of now.
    machine: MachineConfig,
    state: watch::Sender<Snapshot>,
    errors: broadcast::Sender<String>,
    snapshot: Snapshot,
    driver: Option<Driver>,
    /// Which driver the events belong to, so that those of an old one are ignored.
    generation: u64,
    port: String,
    /// The G-code of the uploaded job.
    lines: Option<Vec<String>>,
    /// The G-code that runs around what the job burns, if it burns anything.
    outline: Option<Vec<String>>,
    /// What runs is the outline, after which the job is ready again.
    outlining: bool,
    /// What the machine said last: its state and position, and where the work zero is.
    position: Option<Status>,
    offset: Option<(f64, f64, f64)>,
    /// The kind of the failure of the action that is carried out, when it has one.
    fault: Fault,
}

/// No jog is longer than this, in mm: a machine with no limit switches does not stop at its end.
const LONGEST_JOG: f64 = 1000.0;

/// Events of a driver, with the number of the driver.
type Tagged = (u64, Event);

impl Hub {
    async fn run(mut self, mut requests: mpsc::Receiver<Request>) {
        let (events_tx, mut events) = mpsc::channel::<Tagged>(256);
        loop {
            tokio::select! {
                request = requests.recv() => {
                    let Some(request) = request else { return };
                    self.fault = Fault::Other;
                    let result = self.act(request.action, &events_tx);
                    let fault = self.fault;
                    let _ = request.reply.send(result.map_err(|message| (message, fault)));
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
                self.forget_machine();
                Ok(None)
            }
            Action::Upload(bytes) => {
                if self.running() {
                    return Err("a job is running".to_string());
                }
                let toolpath =
                    toolpath::from_bytes(&bytes).map_err(|e| format!("not a toolpath: {e}"))?;
                let lines = post::gcode(&toolpath, &self.machine.profile)
                    .map_err(|e| format!("cannot make G-code of the toolpath: {e}"))?;
                let outline = post::outline(&toolpath, &self.machine.profile)
                    .map_err(|e| format!("cannot make G-code of the toolpath: {e}"))?;
                let count = lines.len() as u32;
                self.snapshot.job = Job::Loaded { lines: count };
                self.lines = Some(lines);
                self.outline = outline;
                Ok(Some(count))
            }
            Action::Start | Action::Outline => {
                if self.running() {
                    return Err("a job is running".to_string());
                }
                let lines = self.lines.clone().ok_or("no job is uploaded")?;
                let outlining = matches!(action, Action::Outline);
                let lines = if outlining {
                    self.outline.clone().ok_or("the job burns nothing")?
                } else {
                    lines
                };
                self.driver()?;
                self.with_origin()?;
                self.send(Command::Start(lines))?;
                self.outlining = outlining;
                Ok(None)
            }
            Action::SetOrigin => {
                if self.running() {
                    return Err("a job is running".to_string());
                }
                self.send(Command::SetOrigin).map(|()| None)
            }
            Action::Jog(dx, dy) => {
                if self.running() {
                    return Err("a job is running".to_string());
                }
                let length = dx.hypot(dy);
                if !length.is_finite() || length == 0.0 || length > LONGEST_JOG {
                    return Err(format!(
                        "a jog must be more than 0 and at most {LONGEST_JOG} mm"
                    ));
                }
                let (x, y) = post::jog(dx, dy, &self.machine.profile);
                self.jog(x, y, true)
            }
            Action::GoToOrigin => {
                if self.running() {
                    return Err("a job is running".to_string());
                }
                self.driver()?;
                self.with_origin()?;
                self.jog(0.0, 0.0, false)
            }
            Action::JogCancel => self.send(Command::JogCancel).map(|()| None),
            Action::Home => {
                if self.running() {
                    return Err("a job is running".to_string());
                }
                self.driver()?;
                if !self.machine.homing {
                    return Err(
                        "homing is not allowed for this machine: if it has limit switches that work, set homing = true in the configuration"
                            .to_string(),
                    );
                }
                self.send(Command::Home).map(|()| None)
            }
            Action::SetSettings(settings) => {
                if self.running() {
                    return Err("a job is running".to_string());
                }
                let machine = MachineConfig::from(settings);
                machine.check().map_err(|e| e.to_string())?;
                // Written first: settings that could not be kept are not used either.
                let mut file = (*self.config).clone();
                file.machine = machine.clone();
                file.save()
                    .map_err(|e| format!("cannot write the configuration: {e}"))?;
                self.snapshot.homing_allowed = machine.homing;
                self.snapshot.settings = MachineSettings::from(&machine);
                self.machine = machine;
                // The G-code of the job was made for the old settings.
                self.lines = None;
                self.outline = None;
                self.snapshot.job = Job::None;
                Ok(None)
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

    /// The origin was set in this connection. GRBL keeps its work zero when it is switched off,
    /// so without this a job could run from the zero of another day.
    fn with_origin(&self) -> Result<(), String> {
        if self.snapshot.origin_set {
            Ok(())
        } else {
            Err(
                "set the origin first: move the head to the corner of the sheet and set it"
                    .to_string(),
            )
        }
    }

    fn jog(&self, x: f64, y: f64, relative: bool) -> Result<Option<u32>, String> {
        let feed = self.machine.jog_feed;
        self.send(Command::Jog {
            x,
            y,
            feed,
            relative,
        })
        .map(|()| None)
    }

    /// The port on which a machine answered is the one that is offered first the next time. A
    /// fake machine with options of a test is not remembered.
    fn remember_port(&mut self) {
        let test = self.port.starts_with("fake:") && self.port.contains('?');
        if test || self.machine.port.as_deref() == Some(&self.port) {
            return;
        }
        let mut file = (*self.config).clone();
        file.machine = self.machine.clone();
        file.machine.port = Some(self.port.clone());
        // The machine works also when the file cannot be written; the user is told.
        if let Err(e) = file.save() {
            let _ = self
                .errors
                .send(format!("cannot write the configuration: {e}"));
            return;
        }
        self.machine = file.machine;
        self.snapshot.settings = MachineSettings::from(&self.machine);
    }

    /// Nothing is known of a machine that is not connected.
    fn forget_machine(&mut self) {
        self.snapshot.status = None;
        self.snapshot.origin_set = false;
        self.snapshot.alarm = None;
        self.position = None;
        self.offset = None;
        self.outlining = false;
    }

    /// The state of the machine for the clients, from what it said last.
    fn show_status(&mut self) {
        let offset = self.offset;
        self.snapshot.status = self.position.as_ref().map(|status| {
            let mut shown = convert(status);
            shown.work_position = status
                .position
                .zip(offset)
                .map(|(p, o)| (p.0 - o.0, p.1 - o.1, p.2 - o.2));
            shown
        });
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
            let device = machine::serial::open(port, self.machine.baud).map_err(|e| {
                self.fault = fault_of(&e);
                format!("cannot open {port}: {e}")
            })?;
            grbl::connect(device, config)
        };
        self.generation += 1;
        self.forget_machine();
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
                self.position = Some(status);
                self.show_status();
                self.remember_port();
            }
            Event::Status(status) => {
                // The number of an alarm is shown for as long as the machine is in it.
                if status.state != State::Alarm {
                    self.snapshot.alarm = None;
                }
                self.position = Some(status);
                self.show_status();
            }
            Event::Alarm(code) => self.snapshot.alarm = Some(code),
            // The zero of the machine has moved, and the origin with it.
            Event::Homed => self.snapshot.origin_set = false,
            Event::Offset(offset) => {
                self.offset = Some(offset);
                self.show_status();
            }
            Event::OriginSet => self.snapshot.origin_set = true,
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
            // After the outline, also one that was stopped, the job is ready as it was.
            Event::Finished | Event::Stopped if self.outlining => {
                self.outlining = false;
                let lines = self.lines.as_ref().map_or(0, |lines| lines.len() as u32);
                self.snapshot.job = Job::Loaded { lines };
            }
            Event::Finished => self.snapshot.job = Job::Finished,
            Event::Stopped => self.snapshot.job = Job::Stopped,
            Event::Failed { reason } => self.snapshot.job = Job::Failed { reason },
            Event::Rejected { reason } | Event::UnlockFailed { reason } => {
                let _ = self.errors.send(reason);
            }
            Event::Unlocked => {}
            Event::Lost { reason, why } => {
                let fault = match why {
                    grbl::Lost::Silent => Fault::NoAnswer,
                    grbl::Lost::Broken => Fault::LineBroken,
                };
                self.snapshot.connection = Connection::Lost { reason, fault };
                self.forget_machine();
                self.driver = None;
            }
        }
    }
}

/// Why a port could not be opened, as far as the system says it.
fn fault_of(error: &std::io::Error) -> Fault {
    use std::io::ErrorKind;
    // The serial library keeps the text of the system but not always its kind.
    let text = error.to_string().to_lowercase();
    match error.kind() {
        ErrorKind::NotFound => Fault::PortNotFound,
        ErrorKind::PermissionDenied => Fault::PortDenied,
        ErrorKind::ResourceBusy => Fault::PortBusy,
        _ if text.contains("busy") => Fault::PortBusy,
        _ if text.contains("permission denied") || text.contains("access is denied") => {
            Fault::PortDenied
        }
        _ if text.contains("no such file") || text.contains("cannot find the file") => {
            Fault::PortNotFound
        }
        _ => Fault::Other,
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
        work_position: None,
    }
}

/// `laser` or `mill`, and after a `?` the faults of a machine made for a test, as in
/// `laser?line_ms=100&drop=3`: the time of the planner per line, the replies after which the
/// connection is closed, a homing that finds no switch, and a line that ends in an alarm.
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
            Some(("home_fails", value)) => faults.home_fails = number(value)? != 0,
            // `mute=0`: nothing answers from the start, like the wrong port.
            Some(("mute", value)) => faults.mute_after_lines = Some(number(value)? as usize),
            // `alarm_on=6:2`: the sixth line is answered with ALARM:2.
            Some(("alarm_on", value)) => {
                let (line, code) = value
                    .split_once(':')
                    .ok_or_else(|| format!("bad option {option:?}"))?;
                faults.alarm_on_line = Some((number(line)? as usize, number(code)? as u8));
            }
            _ => return Err(format!("bad option {option:?}")),
        }
    }
    Ok((profile, faults))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Error, ErrorKind};

    #[test]
    fn a_port_that_cannot_be_opened_has_a_kind_that_a_client_can_explain() {
        assert_eq!(
            fault_of(&Error::from(ErrorKind::NotFound)),
            Fault::PortNotFound
        );
        assert_eq!(
            fault_of(&Error::from(ErrorKind::PermissionDenied)),
            Fault::PortDenied
        );
        // As the system says them, when the library gives only the text.
        assert_eq!(
            fault_of(&Error::other("Device or resource busy")),
            Fault::PortBusy
        );
        assert_eq!(
            fault_of(&Error::other("Permission denied")),
            Fault::PortDenied
        );
        assert_eq!(
            fault_of(&Error::other("Access is denied.")),
            Fault::PortDenied
        );
        assert_eq!(
            fault_of(&Error::other("No such file or directory")),
            Fault::PortNotFound
        );
        assert_eq!(
            fault_of(&Error::other("The system cannot find the file specified.")),
            Fault::PortNotFound
        );
        assert_eq!(
            fault_of(&Error::other("a parameter is wrong")),
            Fault::Other
        );
    }
}
