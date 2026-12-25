//! The one task that owns the machine: its driver, the job that is loaded, and the state that
//! every client sees. Clients ask it to do things through [`Request`]s and read the state from a
//! `watch` channel, so that a client that joins late has the current state at once.

use crate::broken::{Broken, Files, Program, Reached, Sent};
use crate::clock::Clock;
use crate::config::{Config, Kind, MachineConfig, Material};
use crate::protocol::{
    Abilities, Connection, Fault, Job, MachineSettings, MachineStatus, Snapshot,
};
use machine::driver::{Command, Driver, Event, Lost};
use machine::fake::picture::Work;
use machine::fake::plotter::{FakePlotter, PlotterProfile};
use machine::fake::{FakeGrbl, Faults, Profile};
use machine::status::{State, Status};
use machine::time::{self, Limits, Times};
use machine::{grbl, hpgl};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::{Duration, Instant};
use tokio::sync::{broadcast, mpsc, oneshot, watch};

/// What a client wants done.
#[derive(Debug)]
pub enum Action {
    Connect(String),
    Disconnect,
    /// The bytes of a toolpath.
    Upload(Vec<u8>),
    /// The place of the drawing at the origin of the machine in the job that was uploaded.
    Laid(f64, f64),
    Start,
    /// Goes on with a job that was broken off; whether the origin and the zero of Z still hold.
    GoOn(f64, bool),
    ChoosePlace(Option<f64>),
    ChoosePlaceNear(f64, f64),
    ForgetBroken,
    Pause,
    Resume,
    Stop,
    Unlock,
    SetOrigin,
    /// The next program of a mill, after its tool was changed.
    Continue,
    SetZeroZ,
    ProbeZ,
    /// By this many mm of the drawing.
    Jog(f64, f64),
    /// Sends the raised head of a plotter to a place, in mm of the drawing from its origin.
    Aim(f64, f64),
    /// Up by this many mm.
    JogZ(f64),
    JogCancel,
    /// By this many % of what is programmed, or 0 to go back to it.
    AdjustFeed(i8),
    AdjustPower(i8),
    Outline,
    GoToOrigin,
    Home,
    SetSettings(MachineSettings),
    SelectMachine(usize),
    AddMachine(Kind),
    RemoveMachine(usize),
    SetMaterials(Vec<Material>),
}

pub struct Request {
    pub action: Action,
    /// Which connection asks.
    pub client: u64,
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
    let mut snapshot = Snapshot::default();
    snapshot.show_machines(&config.machines, config.selected);
    // The first state already has what the configuration says, for a client that comes before
    // anything happens.
    let (state_tx, state_rx) = watch::channel(snapshot.clone());
    let (errors, _) = broadcast::channel(16);
    let handle = Handle {
        requests: requests_tx,
        state: state_rx,
        errors: errors.clone(),
    };
    let files = Files::beside(config.file.as_ref());
    let mut hub = Hub {
        broken: files.as_ref().and_then(Files::load),
        files,
        shift: (0.0, 0.0),
        runs: None,
        starting: None,
        unkept: false,
        kept: Instant::now(),
        machines: config.machines.clone(),
        selected: config.selected,
        config,
        state: state_tx,
        errors,
        snapshot,
        driver: None,
        generation: 0,
        port: String::new(),
        work: None,
        lines: None,
        first_tool: None,
        later: Vec::new(),
        queue: Vec::new(),
        outline: None,
        uploaded_by: 0,
        outlining: false,
        position: None,
        offset: None,
        limits: Limits::default(),
        clock: None,
        counted_from: [0.0; 3],
        fault: Fault::Other,
    };
    hub.show_broken();
    (handle, hub.run(requests_rx))
}

struct Hub {
    /// As the server was started; the settings of the machine may have changed since.
    config: Arc<Config>,
    /// The machines of now, and which of them is worked with.
    machines: Vec<MachineConfig>,
    selected: usize,
    state: watch::Sender<Snapshot>,
    errors: broadcast::Sender<String>,
    snapshot: Snapshot,
    driver: Option<Driver>,
    /// Which driver the events belong to, so that those of an old one are ignored.
    generation: u64,
    port: String,
    /// What a fake machine has done, to be drawn after a job.
    work: Option<Work>,
    /// The G-code of the uploaded job: of a mill its first program.
    lines: Option<Vec<String>>,
    /// The tool of that first program.
    first_tool: Option<u32>,
    /// The other programs of a job of a mill, each with its tool, which is changed by hand before it.
    later: Vec<(u32, Vec<String>)>,
    /// What is left of them in the job that runs.
    queue: Vec<(u32, Vec<String>)>,
    /// The G-code that runs around what the job burns, if it burns anything.
    outline: Option<Vec<String>>,
    /// The connection that uploaded the job. Only it may start the job: another client would
    /// start something that it has never seen.
    uploaded_by: u64,
    /// How far the job of a plotter was moved, in mm.
    shift: (f64, f64),
    /// The job that runs, as it was sent and how far it has come, and when that was written to its files.
    runs: Option<(Sent, Reached)>,
    /// What was sent and what the machine has not taken yet. Until then nothing else is started.
    starting: Option<Begin>,
    kept: Instant,
    files: Option<Files>,
    /// The place of this job could not be written, and is not tried again.
    unkept: bool,
    /// The last job, when it did not come to its end.
    broken: Option<Broken>,
    /// What runs is the outline, after which the job is ready again.
    outlining: bool,
    /// What the machine said last: its state and position, and where the work zero is.
    position: Option<Status>,
    offset: Option<(f64, f64, f64)>,
    /// How fast the machine can move, as far as it said.
    limits: Limits,
    /// The time of the uploaded job.
    clock: Option<Clock>,
    /// Where the head was when it was counted.
    counted_from: [f64; 3],
    /// The kind of the failure of the action that is carried out, when it has one.
    fault: Fault,
}

/// What begins when the machine takes the program that was sent.
enum Begin {
    /// A job, from this place of this program on.
    Job(Sent, usize, f64),
    Outline,
    /// The program of the tool that was put in.
    NextTool,
}

/// No jog is longer than this, in mm: a machine with no limit switches does not stop at its end.
const LONGEST_JOG: f64 = 1000.0;
/// No sheet of a plotter is longer, in mm.
const LONGEST_AIM: f64 = 50_000.0;
/// How far down a probe goes at most before it gives up, and how fast, in mm and mm/min. Slow,
/// so that the touch stops the tool before it bends the plate or breaks.
const PROBE_TRAVEL: f64 = 25.0;
const PROBE_FEED: f64 = 60.0;

/// How often it is written how far the job has come.
const KEEP_EVERY: Duration = Duration::from_secs(2);
/// The moves that a machine may have besides those in its planner: the one that it carries out, and one to be sure.
const HELD_MORE: usize = 2;
/// How many commands a plotter may be behind what was sent. It is only a first guess: the place is chosen by hand.
const HELD_BY_PLOTTER: usize = 100;

/// Events of a driver, with the number of the driver.
type Tagged = (u64, Event);

impl Hub {
    async fn run(mut self, mut requests: mpsc::Receiver<Request>) {
        let (events_tx, mut events) = mpsc::channel::<Tagged>(256);
        // The time goes on also when the machine says nothing new.
        let mut tick = tokio::time::interval(Duration::from_millis(250));
        loop {
            tokio::select! {
                request = requests.recv() => {
                    let Some(request) = request else { return };
                    self.fault = Fault::Other;
                    let result = self.act(request.action, request.client, &events_tx);
                    let fault = self.fault;
                    let _ = request.reply.send(result.map_err(|message| (message, fault)));
                }
                Some((generation, event)) = events.recv() => {
                    if generation == self.generation {
                        self.on_event(event);
                    }
                }
                // Not at every step of the speed: it takes a while for a long job.
                _ = tick.tick() => self.recount(),
            }
            let now = Instant::now();
            if now - self.kept >= KEEP_EVERY {
                self.keep_place();
            }
            // What runs in an outline is not the job.
            let clock = self.clock.as_ref().filter(|_| !self.outlining);
            self.snapshot.time = clock.map(|clock| clock.time(now));
            let snapshot = self.snapshot.clone();
            self.state.send_if_modified(|current| {
                let changed = *current != snapshot;
                *current = snapshot;
                changed
            });
        }
    }

    fn machine(&self) -> &MachineConfig {
        &self.machines[self.selected]
    }

    /// Writes these machines to the configuration file and, when that worked, uses them.
    fn write(&mut self, machines: Vec<MachineConfig>, selected: usize) -> Result<(), String> {
        let mut file = (*self.config).clone();
        file.machines = machines;
        file.selected = selected;
        // Written first: settings that could not be kept are not used either.
        file.save()
            .map_err(|e| format!("cannot write the configuration: {e}"))?;
        self.machines = file.machines;
        self.selected = selected;
        self.snapshot.show_machines(&self.machines, selected);
        self.show_broken();
        Ok(())
    }

    /// Like [`Self::write`], and drops a job that was uploaded: it was made for the machine and
    /// the settings of before.
    fn keep(&mut self, machines: Vec<MachineConfig>, selected: usize) -> Result<(), String> {
        self.write(machines, selected)?;
        self.lines = None;
        self.later.clear();
        self.outline = None;
        if !self.running() {
            self.snapshot.job = Job::None;
            self.clock = None;
        }
        Ok(())
    }

    /// The list of machines changes only while none is connected: the driver, the origin and
    /// the job belong to the one that is.
    fn while_disconnected(&self) -> Result<(), String> {
        if self.driver.is_some() {
            Err("disconnect the machine first".to_string())
        } else {
            Ok(())
        }
    }

    /// A job runs, or was sent to the machine and is about to.
    fn running(&self) -> bool {
        self.starting.is_some() || matches!(self.snapshot.job, Job::Running { .. })
    }

    /// The job that waits for its tool would be lost.
    fn without_tool_change(&self) -> Result<(), String> {
        if matches!(self.snapshot.job, Job::ToolChange { .. }) {
            Err("the job waits for a tool change: continue it or stop it".to_string())
        } else {
            Ok(())
        }
    }

    fn driver(&self) -> Result<&Driver, String> {
        self.driver
            .as_ref()
            .ok_or_else(|| "not connected".to_string())
    }

    fn act(
        &mut self,
        action: Action,
        client: u64,
        events: &mpsc::Sender<Tagged>,
    ) -> Result<Option<u32>, String> {
        match action {
            Action::Connect(port) => self.connect(&port, events),
            Action::Disconnect => {
                if self.running() {
                    return Err("a job is running, stop it first".to_string());
                }
                self.driver()?.send(Command::Disconnect);
                self.leave_tool_change();
                self.break_off();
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
                self.without_tool_change()?;
                let toolpath =
                    toolpath::from_bytes(&bytes).map_err(|e| format!("not a toolpath: {e}"))?;
                let profile = &self.machine().profile;
                let made = match self.machine().kind {
                    Kind::GrblLaser => post::gcode(&toolpath, profile)
                        .and_then(|lines| Ok((lines, post::outline(&toolpath, profile)?)))
                        .map_err(|e| format!("cannot make G-code of the toolpath: {e}")),
                    Kind::HpglPlotter => post::hpgl(&toolpath, profile)
                        .and_then(|lines| Ok((lines, post::hpgl_outline(&toolpath, profile)?)))
                        .map(|(mut lines, mut outline)| {
                            self.tell_speed(&mut lines);
                            if let Some(outline) = &mut outline {
                                self.tell_speed(outline);
                            }
                            (lines, outline)
                        })
                        .map_err(|e| format!("cannot make HPGL of the toolpath: {e}")),
                    Kind::GrblMill => {
                        let spindles: Vec<post::Spindle> = self
                            .machine()
                            .tools
                            .iter()
                            .map(|tool| post::Spindle {
                                tool: tool.number,
                                rpm: tool.rpm,
                            })
                            .collect();
                        post::mill(&toolpath, profile, &spindles)
                            .map(|programs| (programs, post::mill_outline(&toolpath, profile)))
                            .map_err(|e| format!("cannot make G-code of the toolpath: {e}"))
                            .and_then(|(programs, outline)| {
                                // The tool of every program, in the order of the toolpath.
                                let tools = toolpath.ops.iter().filter_map(|op| match op {
                                    toolpath::Op::Tool(n) => Some(*n),
                                    _ => None,
                                });
                                let mut programs = tools.zip(programs);
                                let (tool, first) =
                                    programs.next().ok_or("the job cuts nothing".to_string())?;
                                self.first_tool = Some(tool);
                                self.later = programs.collect();
                                Ok((first, outline))
                            })
                    }
                };
                if self.machine().kind != Kind::GrblMill {
                    self.later.clear();
                    self.first_tool = None;
                }
                let (lines, outline) = made?;
                let count =
                    (lines.len() + self.later.iter().map(|(_, l)| l.len()).sum::<usize>()) as u32;
                self.snapshot.job = Job::Loaded { lines: count };
                self.queue.clear();
                self.clock = Some(self.count(&lines));
                self.shift = if self.machine().kind == Kind::HpglPlotter {
                    post::hpgl_shift(&toolpath, &self.machine().profile).unwrap_or_default()
                } else {
                    (0.0, 0.0)
                };
                self.lines = Some(lines);
                self.outline = outline;
                self.uploaded_by = client;
                self.snapshot.laid = None;
                Ok(Some(count))
            }
            Action::Laid(x, y) => {
                if self.running() || self.lines.is_none() || self.uploaded_by != client {
                    return Err(
                        "this job was not prepared here: prepare your job again".to_string()
                    );
                }
                if !x.is_finite() || !y.is_finite() {
                    return Err("this is not a place of the drawing".to_string());
                }
                self.snapshot.laid = Some((x, y));
                Ok(None)
            }
            Action::Start | Action::Outline => {
                if self.running() {
                    return Err("a job is running".to_string());
                }
                self.without_tool_change()?;
                let lines = self.lines.clone().ok_or("no job is uploaded")?;
                if self.uploaded_by != client {
                    return Err(
                        "this job was not prepared here: prepare your job again".to_string()
                    );
                }
                let outlining = matches!(action, Action::Outline);
                let lines = if outlining {
                    self.outline.clone().ok_or("the job cuts nothing")?
                } else {
                    lines
                };
                self.driver()?;
                self.with_origin()?;
                // The outline too: it goes to a height from the zero of Z, which an old zero would make wrong.
                self.with_zero_z()?;
                if let Some(work) = &self.work {
                    work.clear();
                }
                self.send(Command::Start(lines.clone()))?;
                self.starting = Some(if outlining {
                    Begin::Outline
                } else {
                    Begin::Job(self.whole_job(lines), 0, 0.0)
                });
                Ok(None)
            }
            Action::Continue => {
                if !matches!(self.snapshot.job, Job::ToolChange { .. }) {
                    return Err("no tool is being changed".to_string());
                }
                if self.running() {
                    return Err("a job is running".to_string());
                }
                self.driver()?;
                if !self.snapshot.z_set {
                    return Err("set the zero of Z of the new tool first".to_string());
                }
                self.send(Command::Start(self.queue[0].1.clone()))?;
                self.starting = Some(Begin::NextTool);
                Ok(None)
            }
            Action::GoOn(at, holds) => self.go_on(at, holds),
            Action::ChoosePlace(at) => {
                if at.is_some_and(|at| !at.is_finite()) {
                    return Err("this is not a place of the job".to_string());
                }
                self.broken_here()?.choose(at);
                self.show_broken();
                Ok(None)
            }
            Action::ChoosePlaceNear(x, y) => {
                if !x.is_finite() || !y.is_finite() {
                    return Err("this is not a place of the job".to_string());
                }
                self.broken_here()?.choose_near(x, y);
                self.show_broken();
                Ok(None)
            }
            Action::ForgetBroken => {
                self.broken_here()?;
                self.forget_job();
                Ok(None)
            }
            Action::SetOrigin => {
                if self.running() {
                    return Err("a job is running".to_string());
                }
                self.able(|a| a.origin, "its origin is set")?;
                self.send(Command::SetOrigin).map(|()| None)
            }
            Action::SetZeroZ | Action::ProbeZ => {
                if self.running() {
                    return Err("a job is running".to_string());
                }
                self.with_z()?;
                let command = if matches!(action, Action::SetZeroZ) {
                    Command::SetZ(0.0)
                } else {
                    if !self.machine().probe {
                        return Err("the settings say that this mill has no probe".to_string());
                    }
                    // ponytail: a fixed way and speed of the probe; settings if a plate needs others.
                    Command::Probe {
                        travel: PROBE_TRAVEL,
                        feed: PROBE_FEED,
                        plate: self.machine().probe_plate,
                    }
                };
                self.send(command).map(|()| None)
            }
            Action::JogZ(dz) => {
                if self.running() {
                    return Err("a job is running".to_string());
                }
                if !dz.is_finite() || dz == 0.0 || dz.abs() > LONGEST_JOG {
                    return Err(format!(
                        "a jog must be more than 0 and at most {LONGEST_JOG} mm"
                    ));
                }
                self.with_z()?;
                let feed = self.machine().jog_feed;
                self.send(Command::Jog {
                    x: 0.0,
                    y: 0.0,
                    z: dz,
                    feed,
                    relative: true,
                })
                .map(|()| None)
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
                self.able(|a| a.jog, "its head is moved")?;
                let (x, y) = post::jog(dx, dy, &self.machine().profile);
                self.jog(x, y, true)
            }
            Action::Aim(x, y) => {
                if self.running() {
                    return Err("a job is running".to_string());
                }
                if self.machine().kind != Kind::HpglPlotter {
                    return Err(
                        "only the head of a plotter is sent to a place this way".to_string()
                    );
                }
                let (x, y) = post::jog(x, y, &self.machine().profile);
                if !x.is_finite() || !y.is_finite() || x.max(y) > LONGEST_AIM {
                    return Err("this is not a place on the sheet".to_string());
                }
                if x < 0.0 || y < 0.0 {
                    return Err("the head cannot go before the origin of the plotter: set the origin on the panel a few mm before the first mark, or turn the sheet".to_string());
                }
                self.jog(x, y, false)
            }
            Action::GoToOrigin => {
                if self.running() {
                    return Err("a job is running".to_string());
                }
                self.able(|a| a.jog, "its head is moved")?;
                self.driver()?;
                self.with_origin()?;
                self.jog(0.0, 0.0, false)
            }
            Action::AdjustFeed(by) => {
                self.able(|a| a.feed, "its speed is set")?;
                self.send(Command::AdjustFeed(by)).map(|()| None)
            }
            Action::AdjustPower(by) => {
                self.able(|a| a.power, "the speed of its tool is set")?;
                self.send(Command::AdjustPower(by)).map(|()| None)
            }
            Action::JogCancel => self.send(Command::JogCancel).map(|()| None),
            Action::Home => {
                if self.running() {
                    return Err("a job is running".to_string());
                }
                self.able(|a| a.unlock, "it is homed")?;
                self.driver()?;
                if !self.machine().homing {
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
                self.without_tool_change()?;
                let machine = MachineConfig {
                    materials: self.machine().materials.clone(),
                    ..MachineConfig::from(settings)
                };
                machine.check().map_err(|e| e.to_string())?;
                if machine.kind != self.machine().kind {
                    return Err(
                        "the kind of a machine cannot be changed, add a new machine".to_string()
                    );
                }
                let mut machines = self.machines.clone();
                machines[self.selected] = machine;
                self.keep(machines, self.selected)?;
                // The driver of a plotter that is connected would send at the speed that it was connected with.
                if let (Kind::HpglPlotter, Some(driver)) = (self.machine().kind, &self.driver) {
                    let hpgl::Config {
                        speed, tool_time, ..
                    } = self.plotter_config();
                    driver.send(Command::Pace { speed, tool_time });
                }
                Ok(None)
            }
            Action::SelectMachine(index) => {
                self.while_disconnected()?;
                if index >= self.machines.len() {
                    return Err(format!("there is no machine {index}"));
                }
                self.keep(self.machines.clone(), index).map(|()| None)
            }
            Action::AddMachine(kind) => {
                self.while_disconnected()?;
                let mut machines = self.machines.clone();
                machines.push(MachineConfig::new(kind));
                let last = machines.len() - 1;
                self.keep(machines, last).map(|()| None)
            }
            Action::RemoveMachine(index) => {
                self.while_disconnected()?;
                if index >= self.machines.len() {
                    return Err(format!("there is no machine {index}"));
                }
                if self.machines.len() == 1 {
                    return Err("the last machine cannot be removed".to_string());
                }
                let mut machines = self.machines.clone();
                machines.remove(index);
                // The machine that is worked with stays the same one, unless it was removed.
                let selected = match self.selected {
                    s if s > index => s - 1,
                    s => s.min(machines.len() - 1),
                };
                self.keep(machines, selected).map(|()| None)
            }
            Action::SetMaterials(materials) => {
                let mut machines = self.machines.clone();
                machines[self.selected].set_materials(materials)?;
                self.write(machines, self.selected).map(|()| None)
            }
            Action::Pause => self.send(Command::Pause).map(|()| None),
            Action::Resume => self.send(Command::Resume).map(|()| None),
            Action::Stop => {
                // A job that waits for a tool change runs no program: it ends here.
                if matches!(self.snapshot.job, Job::ToolChange { .. }) {
                    self.snapshot.job = Job::Stopped;
                    self.tell_clock(Clock::end);
                    self.break_off();
                    self.draw_work();
                }
                self.queue.clear();
                self.send(Command::Stop).map(|()| None)
            }
            Action::Unlock => {
                if self.running() {
                    return Err("a job is running".to_string());
                }
                self.able(|a| a.unlock, "it is unlocked")?;
                self.send(Command::Unlock).map(|()| None)
            }
        }
    }

    /// What only some machines can be asked to do is refused for the others, with where it is
    /// done instead.
    fn able(&self, ability: fn(&Abilities) -> bool, what: &str) -> Result<(), String> {
        if ability(&self.snapshot.abilities) {
            Ok(())
        } else {
            Err(format!(
                "{} cannot do this from the application: {what} on its panel",
                self.machine().name
            ))
        }
    }

    fn with_z(&self) -> Result<(), String> {
        if self.snapshot.abilities.z {
            Ok(())
        } else {
            Err(format!("{} has no Z axis", self.machine().name))
        }
    }

    /// A machine with Z has its zero set in this connection, as the origin. Only checked where Z
    /// exists.
    fn with_zero_z(&self) -> Result<(), String> {
        if self.snapshot.z_set || !self.snapshot.abilities.z {
            Ok(())
        } else {
            Err("set the zero of Z first: lower the tool onto the material and set it".to_string())
        }
    }

    /// The origin was set in this connection. GRBL keeps its work zero when it is switched off,
    /// so without this a job could run from the zero of another day. A machine whose origin is
    /// set on its panel is not asked.
    fn with_origin(&self) -> Result<(), String> {
        if self.snapshot.origin_set || !self.snapshot.abilities.origin {
            Ok(())
        } else {
            Err(
                "set the origin first: move the head to the corner of the sheet and set it"
                    .to_string(),
            )
        }
    }

    fn jog(&self, x: f64, y: f64, relative: bool) -> Result<Option<u32>, String> {
        let feed = self.machine().jog_feed;
        self.send(Command::Jog {
            x,
            y,
            z: 0.0,
            feed,
            relative,
        })
        .map(|()| None)
    }

    /// The port on which a machine answered is the one that is offered first the next time. A
    /// fake machine with options of a test is not remembered.
    fn remember_port(&mut self) {
        let test = self.port.starts_with("fake:") && self.port.contains('?');
        if test || self.machine().port.as_deref() == Some(&self.port) {
            return;
        }
        let mut file = (*self.config).clone();
        file.machines = self.machines.clone();
        file.selected = self.selected;
        file.machines[self.selected].port = Some(self.port.clone());
        // The machine works also when the file cannot be written; the user is told.
        if let Err(e) = file.save() {
            let _ = self
                .errors
                .send(format!("cannot write the configuration: {e}"));
            return;
        }
        self.machines = file.machines;
        self.snapshot.settings = MachineSettings::from(self.machine());
    }

    /// The job that was broken off, if it is one of this machine.
    fn broken_here(&mut self) -> Result<&mut Broken, String> {
        if self.running() || matches!(self.snapshot.job, Job::ToolChange { .. }) {
            return Err("a job is running".to_string());
        }
        let machine = &self.machines[self.selected];
        self.broken
            .as_mut()
            .filter(|broken| broken.is_of(machine))
            .ok_or_else(|| "no job was broken off".to_string())
    }

    fn show_broken(&mut self) {
        let machine = &self.machines[self.selected];
        let broken = self.broken.as_ref().filter(|b| b.is_of(machine));
        self.snapshot.broken = broken.map(Broken::shown);
    }

    /// Runs what is left of the job that was broken off, as [`Action::Start`] runs a whole one.
    /// `at` is the place that the user has seen: another client may have chosen another one since.
    fn go_on(&mut self, at: f64, holds: bool) -> Result<Option<u32>, String> {
        let broken = self.broken_here()?;
        if !broken.chosen() {
            return Err("choose the place where the job goes on first".to_string());
        }
        if (broken.shown().at - at).abs() > 1e-6 {
            return Err("another place was chosen meanwhile: look at it first".to_string());
        }
        let same_tool = broken.same_tool();
        let (program, from) = broken.place();
        let mut programs = broken.rest().ok_or("nothing is left of the job")?;
        let sent = broken.sent.clone();
        self.driver()?;
        if !holds {
            self.with_origin()?;
        }
        if self.snapshot.abilities.z {
            if !same_tool {
                return Err("set the zero of Z of the tool that is needed there first".to_string());
            }
            if !holds {
                self.with_zero_z()?;
            }
        }
        // From now on it is a job like any other, but not the one that a client has prepared.
        let (_, mut lines) = programs.remove(0);
        if self.machine().kind == Kind::HpglPlotter {
            // The commands are sent at the pace of the present settings.
            lines.retain(|line| !line.starts_with("VS"));
            self.tell_speed(&mut lines);
        }
        self.later = programs
            .into_iter()
            .filter_map(|(tool, lines)| Some((tool?, lines)))
            .collect();
        self.outline = None;
        self.uploaded_by = 0;
        self.clock = Some(self.count(&lines));
        self.lines = Some(lines.clone());
        if let Some(work) = &self.work {
            work.clear();
        }
        self.send(Command::Start(lines))?;
        self.snapshot.origin_set |= self.snapshot.abilities.origin;
        self.snapshot.z_set |= self.snapshot.abilities.z;
        self.snapshot.laid = sent.laid;
        self.starting = Some(Begin::Job(sent, program, from));
        Ok(None)
    }

    /// The whole job that starts now, for the case that it is broken off.
    fn whole_job(&self, first: Vec<String>) -> Sent {
        let tool = self.first_tool;
        let later = self
            .later
            .iter()
            .map(|(tool, lines)| (Some(*tool), lines.clone()));
        let programs: Vec<Program> = std::iter::once((tool, first)).chain(later).collect();
        Sent {
            machine: self.machine().name.clone(),
            kind: self.machine().kind,
            programs,
            profile: self.machine().profile.clone(),
            shift: self.shift,
            laid: self.snapshot.laid,
        }
    }

    /// The machine has taken the job: it is kept until its end.
    fn follow(&mut self, sent: Sent, program: usize, from: f64) {
        let held = match sent.kind {
            Kind::HpglPlotter => HELD_BY_PLOTTER,
            _ => self.limits.blocks + HELD_MORE,
        };
        let reached = Reached {
            program,
            from,
            held,
            ..Reached::default()
        };
        self.unkept = false;
        let written = self
            .files
            .as_ref()
            .map_or(Ok(()), |files| files.start(&sent, &reached));
        self.runs = Some((sent, reached));
        self.broken = None;
        self.show_broken();
        self.tell_unkept(written);
    }

    /// Writes how far the job has come.
    fn keep_place(&mut self) {
        self.kept = Instant::now();
        if self.outlining || self.unkept {
            return;
        }
        let (Some(files), Some((_, reached))) = (&self.files, &self.runs) else {
            return;
        };
        let written = files.reached(reached);
        self.tell_unkept(written);
    }

    /// The job runs also when its place cannot be written; the user is told.
    fn tell_unkept(&mut self, written: std::io::Result<()>) {
        if let Err(e) = written {
            self.unkept = true;
            let _ = self.errors.send(format!(
                "the place of the job cannot be kept, so it could not go on after the application ends: {e}"
            ));
        }
    }

    /// The job has ended before its end.
    fn break_off(&mut self) {
        self.starting = None;
        self.keep_place();
        let Some((sent, reached)) = self.runs.take() else {
            return;
        };
        self.broken = Broken::new(sent, &reached);
        if self.broken.is_none() {
            self.forget_job();
        }
        self.show_broken();
    }

    /// A machine that is gone does not wait for its next tool any more.
    fn leave_tool_change(&mut self) {
        if matches!(self.snapshot.job, Job::ToolChange { .. }) {
            self.queue.clear();
            self.snapshot.job = Job::Stopped;
        }
    }

    fn forget_job(&mut self) {
        self.runs = None;
        self.broken = None;
        if let Some(files) = &self.files {
            files.forget();
        }
        self.show_broken();
    }

    /// Nothing is known of a machine that is not connected.
    fn forget_machine(&mut self) {
        self.snapshot.status = None;
        self.snapshot.origin_set = false;
        self.snapshot.z_set = false;
        self.snapshot.alarm = None;
        self.snapshot.feed_percent = 100;
        self.snapshot.power_percent = 100;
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
        let place = self.snapshot.status.as_ref().and_then(|status| {
            // A plotter has no origin of its own: it counts from the corner that the job counts from.
            if self.snapshot.abilities.origin {
                status.work_position
            } else {
                status.position
            }
        });
        if let (false, Some((_, reached)), Some((x, y, z))) =
            (self.outlining, &mut self.runs, place)
        {
            reached.head = Some([x, y, z]);
        }
    }

    fn send(&self, command: Command) -> Result<(), String> {
        if self.driver()?.send(command) {
            Ok(())
        } else {
            Err("the driver has ended".to_string())
        }
    }

    /// A plotter that takes its speed from the program is told it after `IN;`, which puts back that of the panel.
    fn tell_speed(&self, lines: &mut Vec<String>) {
        if let Some(speed) = self.machine().told_speed() {
            lines.insert(1, format!("VS{speed};"));
        }
    }

    fn plotter_config(&self) -> hpgl::Config {
        let speed = self.machine().speed;
        let told = self.machine().told_speed();
        hpgl::Config {
            // Never faster than what the plotter was told, which is rounded down.
            speed: told.map_or(speed, |told| speed.min(told * 10.0)),
            tool_time: Duration::from_secs_f64(self.machine().tool_time / 1000.0),
            ..hpgl::Config::default()
        }
    }

    /// Counts how long the job of these lines takes, with the other programs of a mill after them.
    fn count(&mut self, lines: &[String]) -> Clock {
        if self.machine().kind == Kind::HpglPlotter {
            return Clock::new(vec![time::plotter(lines, &self.plotter_config())]);
        }
        let head = self.snapshot.status.as_ref().and_then(|s| s.work_position);
        self.counted_from = head.map_or([0.0; 3], |(x, y, z)| [x, y, z]);
        Clock::new(self.times(lines, 100))
    }

    /// Counts the programs of a job of GRBL with the feed at so many % of what is programmed.
    fn times(&self, lines: &[String], percent: u8) -> Vec<Times> {
        let mut from = self.counted_from;
        let baud = self.machine().baud;
        let programs = std::iter::once(lines).chain(self.later.iter().map(|(_, l)| l.as_slice()));
        programs
            .map(|lines| {
                let times = time::grbl(lines, &self.limits, from, baud, percent);
                from = times.end;
                times
            })
            .collect()
    }

    /// Counts the job anew when the feed is not the one that it was counted with. The outline is not the job.
    fn recount(&mut self) {
        let percent = self.snapshot.feed_percent;
        if matches!(self.snapshot.job, Job::Running { .. })
            && !self.outlining
            && self.clock.as_ref().is_some_and(|c| c.percent != percent)
            && let Some(lines) = &self.lines
        {
            let programs = self.times(lines, percent);
            self.tell_clock(|clock, now| clock.recount(programs, percent, now));
        }
    }

    /// Tells the clock of the job what has happened now. The outline is not the job.
    fn tell_clock(&mut self, happened: impl FnOnce(&mut Clock, Instant)) {
        if !self.outlining
            && let Some(clock) = &mut self.clock
        {
            happened(clock, Instant::now());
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
        let kind = self.machine().kind;
        let hpgl_config = self.plotter_config();
        let mut work = None;
        let (driver, receiver) = if let Some(fake) = port.strip_prefix("fake:") {
            if !self.config.fake {
                return Err(
                    "fake machines are not allowed, set fake = true in the configuration"
                        .to_string(),
                );
            }
            match (kind, parse_fake(fake)?) {
                (Kind::GrblLaser | Kind::GrblMill, Fake::Grbl(profile, mut faults)) => {
                    // As real as it can be: a mill is locked after it is switched on and after a reset.
                    let real = self.config.pictures.is_some();
                    faults.real_time |= real;
                    faults.alarm |= real && kind == Kind::GrblMill;
                    let (device, seen) = FakeGrbl::spawn(profile, faults);
                    work = Some(seen.work);
                    grbl::connect(device, grbl::Config::default())
                }
                (Kind::HpglPlotter, Fake::Plotter(mut profile)) => {
                    // A fake plotter is as fast as the setting says, unless a test says otherwise.
                    if profile.speed == 0.0 {
                        profile.speed = hpgl_config.speed;
                    }
                    let (device, seen) = FakePlotter::spawn(profile);
                    work = Some(seen.work);
                    hpgl::connect(device, hpgl_config)
                }
                _ => {
                    return Err(format!(
                        "{port} is not a machine of the kind of {}",
                        self.machine().name
                    ));
                }
            }
        } else if self.config.fake {
            return Err("this server has only fake machines (fake = true)".to_string());
        } else {
            let device = machine::serial::open(port, self.machine().baud).map_err(|e| {
                self.fault = fault_of(&e);
                format!("cannot open {port}: {e}")
            })?;
            match kind {
                Kind::GrblLaser | Kind::GrblMill => grbl::connect(device, grbl::Config::default()),
                Kind::HpglPlotter => hpgl::connect(device, hpgl_config),
            }
        };
        self.generation += 1;
        self.forget_machine();
        self.limits = Limits::default();
        self.driver = Some(driver);
        self.port = port.to_string();
        self.work = work;
        forward(receiver, self.generation, events.clone());
        Ok(None)
    }

    /// Draws what a fake machine did in the job that has ended, when the configuration asks for it.
    fn draw_work(&self) {
        let (Some(folder), Some(work)) = (&self.config.pictures, &self.work) else {
            return;
        };
        let file = folder.join(match self.machine().kind {
            Kind::GrblLaser => "laser.svg",
            Kind::GrblMill => "mill.svg",
            Kind::HpglPlotter => "plotter.svg",
        });
        match std::fs::write(&file, work.svg()) {
            Ok(()) => println!("what the machine did: {}", file.display()),
            Err(e) => {
                let _ = self.errors.send(format!("{}: {e}", file.display()));
            }
        }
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
            Event::Limits(limits) => self.limits = limits,
            Event::Alarm(code) => self.snapshot.alarm = Some(code),
            // The zero of the machine has moved, and the origin with it.
            Event::Homed => {
                self.snapshot.origin_set = false;
                self.snapshot.z_set = false;
            }
            Event::Offset(offset) => {
                self.offset = Some(offset);
                self.show_status();
            }
            Event::OriginSet => self.snapshot.origin_set = true,
            Event::ZSet => {
                self.snapshot.z_set = true;
                let machine = &self.machines[self.selected];
                if let Some(broken) = self.broken.as_mut().filter(|b| b.is_of(machine)) {
                    broken.tool_is_in();
                    self.show_broken();
                }
            }
            Event::Adjusted { feed, power } => {
                self.snapshot.feed_percent = feed;
                self.snapshot.power_percent = power;
            }
            Event::JobStarted { lines } => {
                match self.starting.take() {
                    Some(Begin::Job(sent, program, from)) => {
                        self.outlining = false;
                        self.queue = self.later.clone();
                        self.follow(sent, program, from);
                    }
                    Some(Begin::Outline) => self.outlining = true,
                    Some(Begin::NextTool) => {
                        self.queue.remove(0);
                        if let Some((_, reached)) = &mut self.runs {
                            reached.tool_change = false;
                        }
                    }
                    // It was stopped before the machine took it: the driver stops it next.
                    None => {}
                }
                self.snapshot.job = Job::Running {
                    acked: 0,
                    total: lines as u32,
                    paused: false,
                };
                self.recount();
                self.tell_clock(Clock::start);
            }
            Event::Progress { acked, total } => {
                self.tell_clock(|clock, now| clock.answered(acked, now));
                if let (false, Some((_, reached))) = (self.outlining, &mut self.runs) {
                    reached.answered = acked;
                }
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
                    self.tell_clock(if paused { Clock::pause } else { Clock::resume });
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
            // A mill with programs left waits for the next tool, whose zero of Z is not known.
            Event::Finished if !self.queue.is_empty() => {
                self.tell_clock(Clock::change);
                let parts = self.later.len() as u32 + 1;
                self.snapshot.job = Job::ToolChange {
                    tool: self.queue[0].0,
                    next: parts - self.queue.len() as u32 + 1,
                    parts,
                };
                self.snapshot.z_set = false;
                if let Some((_, reached)) = &mut self.runs {
                    *reached = Reached {
                        program: reached.program + 1,
                        held: reached.held,
                        tool_change: true,
                        ..Reached::default()
                    };
                }
                self.keep_place();
            }
            Event::Finished => {
                self.tell_clock(Clock::end);
                self.forget_job();
                self.snapshot.job = Job::Finished;
                self.draw_work();
            }
            Event::Stopped => {
                self.tell_clock(Clock::end);
                self.queue.clear();
                self.break_off();
                self.snapshot.job = Job::Stopped;
                self.draw_work();
            }
            Event::Failed { reason } => {
                self.tell_clock(Clock::end);
                self.queue.clear();
                self.break_off();
                // An outline that failed is over too: what comes next is a job.
                self.outlining = false;
                self.snapshot.job = Job::Failed { reason };
                self.draw_work();
            }
            Event::NotStarted { reason } => {
                self.starting = None;
                let _ = self.errors.send(reason);
            }
            Event::Rejected { reason } | Event::UnlockFailed { reason } => {
                let _ = self.errors.send(reason);
            }
            Event::Unlocked => {}
            Event::Lost { reason, why } => {
                let fault = match why {
                    Lost::Silent => Fault::NoAnswer,
                    Lost::Broken => Fault::LineBroken,
                };
                self.tell_clock(Clock::end);
                self.leave_tool_change();
                self.break_off();
                self.draw_work();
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
        probe: status.probe,
    }
}

/// A machine made of software, as its name and its options say.
enum Fake {
    Grbl(Profile, Faults),
    Plotter(PlotterProfile),
}

/// `laser`, `mill` or `plotter`, and after a `?` the faults of a machine made for a test, as in
/// `laser?line_ms=100&drop=3`: the time of the planner per line, the replies (for the plotter,
/// the commands) after which the connection is closed, a homing that finds no switch, and a line
/// that ends in an alarm. A plotter has `speed` in mm/s and `memory` in bytes.
fn parse_fake(text: &str) -> Result<Fake, String> {
    let (name, options) = text.split_once('?').unwrap_or((text, ""));
    let options: Vec<(&str, &str)> = options
        .split('&')
        .filter(|o| !o.is_empty())
        .map(|option| {
            option
                .split_once('=')
                .ok_or_else(|| format!("bad option {option:?}"))
        })
        .collect::<Result<_, _>>()?;
    let number = |value: &str| {
        value
            .parse::<u64>()
            .map_err(|_| format!("bad option value {value:?}"))
    };
    if name == "plotter" {
        // A speed of 0 stands for "as the settings of the machine say".
        let mut profile = PlotterProfile {
            speed: 0.0,
            ..PlotterProfile::default()
        };
        for (key, value) in options {
            match key {
                "speed" => profile.speed = number(value)? as f64,
                "memory" => profile.memory = number(value)? as usize,
                "drop" => profile.drop_after = Some(number(value)? as usize),
                _ => return Err(format!("bad option {key:?}")),
            }
        }
        return Ok(Fake::Plotter(profile));
    }
    let profile = match name {
        "laser" => Profile::laser(),
        "mill" => Profile::mill(),
        other => return Err(format!("there is no fake machine {other:?}")),
    };
    let mut faults = Faults::default();
    for (key, value) in options {
        match key {
            "line_ms" => faults.line_time = Duration::from_millis(number(value)?),
            "drop" => faults.drop_after_lines = Some(number(value)? as usize),
            "home_fails" => faults.home_fails = number(value)? != 0,
            "probe_misses" => faults.probe_misses = number(value)? != 0,
            // `mute=0`: nothing answers from the start, like the wrong port.
            "mute" => faults.mute_after_lines = Some(number(value)? as usize),
            // `alarm_on=6:2`: the sixth line is answered with ALARM:2.
            "alarm_on" => {
                let (line, code) = value
                    .split_once(':')
                    .ok_or_else(|| format!("bad option value {value:?}"))?;
                faults.alarm_on_line = Some((number(line)? as usize, number(code)? as u8));
            }
            _ => return Err(format!("bad option {key:?}")),
        }
    }
    Ok(Fake::Grbl(profile, faults))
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
