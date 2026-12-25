//! The messages between a client and the server.
//!
//! Control messages are JSON text frames. A toolpath is a binary frame in the format of the
//! `toolpath` crate (`toolpath::to_bytes`), and it becomes the job of the server. The first
//! message of the server is [`ServerMessage::Hello`], with the version of the protocol, and then
//! comes the current [`Snapshot`], so that a client that joins late knows everything.

use crate::config::{Kind, MachineConfig, Material, Shape, Tool};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const PROTOCOL_VERSION: u32 = 8;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
pub enum ClientMessage {
    ListPorts,
    Connect {
        port: String,
    },
    Disconnect,
    /// The job that this client has just uploaded was moved: this place of the drawing, in mm, lies at the origin of the
    /// machine. The server says the places of the job in the drawing by it, to every client and also after its own end.
    Laid {
        x: f64,
        y: f64,
    },
    /// Starts the job that was uploaded as a binary frame. On a machine that has an origin of the
    /// application, only after `SetOrigin` in this connection to the machine.
    Start,
    Pause,
    Resume,
    /// Feed hold, wait until the machine stands, soft reset.
    Stop,
    /// Clears an alarm or the door state. Never done on its own.
    Unlock,
    /// Makes the place of the head the origin of the drawing (the work zero of the machine).
    SetOrigin,
    /// Runs the next program of a job of a mill after its tool was changed and the zero of Z was
    /// set again.
    Continue,
    /// Makes the height of the tip of the tool the zero of Z, as found by hand on the material.
    SetZeroZ,
    /// Lowers the tool onto the plate of the probe and sets the zero of Z from where it touched,
    /// by the thickness of the plate.
    ProbeZ,
    /// Moves the head by this many mm of the drawing: x to the right, y down. The server turns it
    /// by the profile of the machine. Several are carried out one after another.
    Jog {
        dx: f64,
        dy: f64,
    },
    /// Sends the raised head of a plotter to this place, in mm of the drawing from the origin that is set on its panel: x to
    /// the right, y down. The state says then where the head is.
    Aim {
        x: f64,
        y: f64,
    },
    /// Moves the tool up (more than 0) or down by this many mm.
    JogZ {
        dz: f64,
    },
    /// Stops the jogs at once, as when the button is let go.
    JogCancel,
    /// Goes on with the job that was broken off, from the place `at` that was shown; refused when another one is chosen by now. `holds` is the word of the user that the
    /// origin, and on a mill the zero of Z, are still where they were, so they need not be set again. After another tool
    /// is needed than the one that was in, its zero of Z has to be set anyway.
    GoOn {
        at: f64,
        holds: bool,
    },
    /// Chooses the place to go on from: after so many mm of the work of the job, or with `null` where it ended.
    ChoosePlace {
        at: Option<f64>,
    },
    /// Chooses the place that is nearest to a point of the drawing, in mm from its origin.
    ChoosePlaceNear {
        x: f64,
        y: f64,
    },
    /// Does not offer that job any more.
    ForgetBroken,
    /// Makes the feed of the job that runs more or less by 10 or 1 % of what is programmed, or with 0 goes back to it.
    /// The state says what it is then, from 10 to 200 %. Every job starts at 100 %.
    AdjustFeed {
        by: i8,
    },
    /// The same for the power of a laser or the speed of a spindle.
    AdjustPower {
        by: i8,
    },
    /// Runs the head around what the job burns, with the laser off. The job stays ready.
    Outline,
    /// Moves the head to the origin.
    GoToOrigin,
    /// Runs the homing cycle. Refused unless the configuration of the machine allows it.
    Home,
    /// Changes the settings of the machine and writes them to the configuration file. Refused
    /// while a job runs. A job that was uploaded is dropped: its G-code was made for the old ones.
    SetSettings {
        settings: MachineSettings,
    },
    /// Works with another of the machines that are set up. Refused while a machine is connected.
    /// A job that was uploaded is dropped.
    SelectMachine {
        index: u32,
    },
    /// Sets up one more machine of this kind, with the usual values, and works with it. Refused
    /// while a machine is connected.
    AddMachine {
        kind: Kind,
    },
    /// Forgets a machine. Refused while a machine is connected, and for the last one.
    RemoveMachine {
        index: u32,
    },
    /// The whole library of materials of the machine that is worked with. A job stays as it is, also
    /// one that runs.
    SetMaterials {
        materials: Vec<Material>,
    },
}

/// What is particular to a machine, as one `[[machines]]` of the configuration file has it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct MachineSettings {
    /// What the user calls the machine.
    pub name: String,
    /// It cannot be changed: a machine of another kind is added as a new one.
    pub kind: Kind,
    /// The port that is offered first.
    pub port: Option<String>,
    /// The application connects to that port on its own, and unlocks a machine that is locked then.
    pub auto_connect: bool,
    pub baud: u32,
    /// The drawing is turned for the machine: the axes swapped, then inverted, then scaled.
    pub swap_xy: bool,
    pub invert_x: bool,
    pub invert_y: bool,
    /// 1.01 makes the machine go 1 % further.
    pub scale_x: f64,
    pub scale_y: f64,
    /// The value of `S` for the full power, for GRBL the setting `$30`.
    pub power_max: u32,
    /// The speed of jogging, in mm/min.
    pub jog_feed: f64,
    /// The machine has limit switches that work and may home.
    pub homing: bool,
    /// For a plotter: the speed of its head in mm/s, as it is set on its panel.
    pub speed: f64,
    /// For a plotter: it takes that speed from the program, so it is not set on its panel.
    pub speed_control: bool,
    /// For a drag knife: from the axis of the holder to the tip of the blade, in mm. A client
    /// that makes the job of a plotter compensates the way of the holder by it.
    pub knife_offset: f64,
    /// For a drag knife: how far a closed shape is cut past its start, in mm.
    pub overcut: f64,
    /// For a plotter fed from a roll: the length of a panel of a long job, in mm. 0 is no panels.
    pub panel: f64,
    /// For a plotter: the material is fed along the y axis of the machine and not along x.
    pub feed_axis_y: bool,
    /// For a plotter: how long it takes to lift or lower its tool, in ms.
    pub tool_time: f64,
    /// For a mill: the speed of its spindle follows the program, so it can be changed while a job runs.
    pub spindle_control: bool,
    /// For a mill: it has a probe for the zero of Z. Without one `ProbeZ` is refused.
    pub probe: bool,
    /// For a mill: the thickness of the plate of the probe, in mm.
    pub probe_plate: f64,
    /// For a mill: its cutters.
    pub tools: Vec<Tool>,
}

impl From<&MachineConfig> for MachineSettings {
    fn from(machine: &MachineConfig) -> Self {
        MachineSettings {
            name: machine.name.clone(),
            kind: machine.kind,
            port: machine.port.clone(),
            auto_connect: machine.auto_connect,
            baud: machine.baud,
            swap_xy: machine.profile.swap_xy,
            invert_x: machine.profile.invert_x,
            invert_y: machine.profile.invert_y,
            scale_x: machine.profile.scale_x,
            scale_y: machine.profile.scale_y,
            power_max: machine.profile.power_max,
            jog_feed: machine.jog_feed,
            homing: machine.homing,
            speed: machine.speed,
            speed_control: machine.speed_control,
            knife_offset: machine.knife_offset,
            overcut: machine.overcut,
            panel: machine.panel,
            feed_axis_y: machine.feed_axis_y,
            tool_time: machine.tool_time,
            spindle_control: machine.spindle_control,
            probe: machine.probe,
            probe_plate: machine.probe_plate,
            tools: machine.tools.clone(),
        }
    }
}

impl From<MachineSettings> for MachineConfig {
    fn from(settings: MachineSettings) -> Self {
        MachineConfig {
            name: settings.name,
            kind: settings.kind,
            port: settings.port,
            auto_connect: settings.auto_connect,
            baud: settings.baud,
            profile: post::Profile {
                swap_xy: settings.swap_xy,
                invert_x: settings.invert_x,
                invert_y: settings.invert_y,
                scale_x: settings.scale_x,
                scale_y: settings.scale_y,
                power_max: settings.power_max,
            },
            jog_feed: settings.jog_feed,
            homing: settings.homing,
            speed: settings.speed,
            speed_control: settings.speed_control,
            knife_offset: settings.knife_offset,
            overcut: settings.overcut,
            panel: settings.panel,
            feed_axis_y: settings.feed_axis_y,
            tool_time: settings.tool_time,
            spindle_control: settings.spindle_control,
            probe: settings.probe,
            probe_plate: settings.probe_plate,
            tools: settings.tools,
            // They are not among the settings; the hub keeps those that the machine has.
            materials: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
// A message is made, written as JSON and dropped, so the size of the state in it costs nothing.
#[allow(clippy::large_enum_variant)]
pub enum ServerMessage {
    Hello {
        protocol: u32,
        server: String,
        /// The configuration file has this mistake, so the server works with the defaults and
        /// does not write the file.
        problem: Option<String>,
    },
    Ports {
        ports: Vec<String>,
    },
    /// The whole state, sent after `Hello`, at every change, and once a second when nothing
    /// changes: a client that hears nothing for longer has lost the server.
    State {
        snapshot: Snapshot,
    },
    /// The answer to an uploaded toolpath, to the client that sent it: the job is made and has
    /// this many lines. It comes even when the state does not change, as for the same job again.
    Uploaded {
        lines: u32,
    },
    /// A command that could not be carried out. It goes to the client that sent it. `fault` says
    /// which kind of failure it is when a client has a text of its own for it.
    Error {
        message: String,
        fault: Fault,
    },
}

/// The failures that a user meets first and can do something about. A client shows a text of
/// its own for them, in the language of the user; the message in English stays as the detail.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum Fault {
    /// Any other failure: the message says it.
    #[default]
    Other,
    /// There is no such port: the machine is not plugged in or not switched on.
    PortNotFound,
    /// The user may not open the port. On Linux it belongs to a group (`dialout`, `uucp`).
    PortDenied,
    /// Another program holds the port.
    PortBusy,
    /// Nothing answers like GRBL on the port: the wrong port or speed, or the machine is off.
    NoAnswer,
    /// The line to the machine failed: the cable was pulled out or the machine was switched off.
    LineBroken,
    /// The client is on another computer and did not give the key of the server. It comes after
    /// `Hello` in place of the state, and the connection ends.
    WrongKey,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
pub enum Connection {
    Disconnected,
    Connected {
        port: String,
        version: Option<String>,
    },
    /// The machine is gone. Connect again.
    Lost {
        reason: String,
        /// `NoAnswer` or `LineBroken`.
        fault: Fault,
    },
}

/// What `?` said: `Idle`, `Run`, `Hold`, `Alarm`, `Door`, or the name of another state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct MachineStatus {
    pub state: String,
    /// In millimetres, as the machine reports it.
    pub position: Option<(f64, f64, f64)>,
    /// In millimetres of the machine from the origin (the work zero), once the machine has said
    /// where that is.
    pub work_position: Option<(f64, f64, f64)>,
    /// The circuit of the probe is closed: the clip on the tool touches the plate.
    pub probe: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
pub enum Job {
    None,
    /// Uploaded and made into the language of the machine, ready for `Start`.
    Loaded {
        lines: u32,
    },
    /// The progress of the program that runs: of a mill, of the program of one tool.
    Running {
        acked: u32,
        total: u32,
        paused: bool,
    },
    /// A mill has done a program and waits until its tool is changed by hand to `tool` and its
    /// zero of Z is set again; then `Continue` runs the program `next` of `parts`.
    ToolChange {
        tool: u32,
        next: u32,
        parts: u32,
    },
    Finished,
    Stopped,
    Failed {
        reason: String,
    },
}

/// The time of the job that was uploaded last, in seconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct JobTime {
    /// How long the machine should work, counted from the moves and from what the machine says of its speeds.
    pub estimate: u32,
    /// How long it still works, corrected by how fast it was so far. 0 after the job.
    pub left: u32,
    /// How long it has worked, and how long it stood in between: paused, or for a change of the tool.
    pub worked: u32,
    pub waited: u32,
}

/// A job that did not come to its end, and the place that it can go on from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct BrokenJob {
    /// The place: after so many mm of the `length` of what the job works.
    pub at: f64,
    /// Where the job ended. For a plotter only about there.
    pub ended: f64,
    pub length: f64,
    /// The place in the drawing, in mm from its origin.
    pub x: f64,
    pub y: f64,
    /// False until a place is chosen on a machine that does not say where it is. The job does not go on before.
    pub chosen: bool,
    /// The tool that a mill needs there, and whether it is the one that was in when the job ended.
    pub tool: Option<u32>,
    pub same_tool: bool,
}

/// One of the machines that are set up, for a list to choose from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct MachineSummary {
    pub name: String,
    pub kind: Kind,
}

/// What the machine that is worked with can be asked to do. A client offers only these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Abilities {
    /// The head can be moved from the application, and the machine says where it is.
    pub jog: bool,
    /// The origin is set from the application, and a job starts only after it was. Without it
    /// the origin is set on the machine itself.
    pub origin: bool,
    /// The machine has alarms that are cleared from the application.
    pub unlock: bool,
    /// The tool moves in Z, and its zero is set by hand or with the probe.
    pub z: bool,
    /// The feed of a job can be changed while it runs.
    pub feed: bool,
    /// So can the power of the laser or the speed of the spindle.
    pub power: bool,
}

impl Abilities {
    pub fn of(machine: &MachineConfig) -> Abilities {
        let kind = machine.kind;
        let grbl = kind != Kind::HpglPlotter;
        Abilities {
            jog: grbl,
            origin: grbl,
            unlock: grbl,
            z: kind == Kind::GrblMill,
            feed: grbl,
            power: kind == Kind::GrblLaser || (kind == Kind::GrblMill && machine.spindle_control),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Snapshot {
    pub connection: Connection,
    pub status: Option<MachineStatus>,
    pub job: Job,
    /// Known for as long as the job is, also after its end.
    pub time: Option<JobTime>,
    /// The last job of this machine, when it was broken off. It is kept also over the end of the server.
    pub broken: Option<BrokenJob>,
    /// The place of the drawing that lies at the origin of the machine in the job that is uploaded or runs, if it was moved.
    pub laid: Option<(f64, f64)>,
    /// The origin was set in this connection to the machine, so a job may start.
    pub origin_set: bool,
    /// The zero of Z was set in this connection to the machine, by hand or with the probe.
    pub z_set: bool,
    /// The number of the alarm that the machine went into (`ALARM:9`), until it leaves the alarm.
    pub alarm: Option<u8>,
    /// The feed, and the power of the laser or the speed of the spindle, in % of what is programmed.
    pub feed_percent: u8,
    pub power_percent: u8,
    /// The configuration says that this machine may home (`homing = true`). The same as
    /// `settings.homing`.
    pub homing_allowed: bool,
    /// The settings of the machine that is worked with.
    pub settings: MachineSettings,
    /// The library of materials of this machine.
    pub materials: Vec<Material>,
    pub abilities: Abilities,
    /// Every machine that is set up, and which of them is worked with.
    pub machines: Vec<MachineSummary>,
    pub selected: u32,
}

impl Snapshot {
    /// Shows these machines, of which the one at `selected` is worked with.
    pub fn show_machines(&mut self, machines: &[MachineConfig], selected: usize) {
        let machine = &machines[selected];
        self.homing_allowed = machine.homing;
        self.settings = MachineSettings::from(machine);
        self.materials = machine.materials.clone();
        self.abilities = Abilities::of(machine);
        self.machines = machines
            .iter()
            .map(|m| MachineSummary {
                name: m.name.clone(),
                kind: m.kind,
            })
            .collect();
        self.selected = selected as u32;
    }
}

impl Default for Snapshot {
    fn default() -> Self {
        let machine = MachineConfig::default();
        let mut snapshot = Snapshot {
            connection: Connection::Disconnected,
            status: None,
            job: Job::None,
            time: None,
            broken: None,
            laid: None,
            origin_set: false,
            z_set: false,
            alarm: None,
            feed_percent: 100,
            power_percent: 100,
            homing_allowed: false,
            settings: MachineSettings::from(&machine),
            materials: Vec::new(),
            abilities: Abilities::of(&machine),
            machines: Vec::new(),
            selected: 0,
        };
        snapshot.show_machines(&[machine], 0);
        snapshot
    }
}

/// The declarations of all the types for TypeScript, which are `ui/src/lib/protocol.ts`.
pub fn typescript() -> String {
    let cfg = ts_rs::Config::default();
    let declarations = [
        ClientMessage::decl(&cfg),
        Kind::decl(&cfg),
        MachineSettings::decl(&cfg),
        Tool::decl(&cfg),
        Material::decl(&cfg),
        Shape::decl(&cfg),
        MachineSummary::decl(&cfg),
        Abilities::decl(&cfg),
        ServerMessage::decl(&cfg),
        Fault::decl(&cfg),
        Connection::decl(&cfg),
        MachineStatus::decl(&cfg),
        Job::decl(&cfg),
        JobTime::decl(&cfg),
        BrokenJob::decl(&cfg),
        Snapshot::decl(&cfg),
    ];
    let mut text = String::from(
        "// Generated from crates/server/src/protocol.rs by `UPDATE_SNAPSHOTS=1 cargo test -p server --test protocol`.\n// Do not edit by hand.\n\n",
    );
    text.push_str(&format!(
        "export const PROTOCOL_VERSION = {PROTOCOL_VERSION};\n\n"
    ));
    for declaration in declarations {
        text.push_str("export ");
        text.push_str(&declaration);
        text.push_str("\n\n");
    }
    text.truncate(text.trim_end().len());
    text.push('\n');
    text
}
