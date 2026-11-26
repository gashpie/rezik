//! The messages between a client and the server.
//!
//! Control messages are JSON text frames. A toolpath is a binary frame in the format of the
//! `toolpath` crate (`toolpath::to_bytes`), and it becomes the job of the server. The first
//! message of the server is [`ServerMessage::Hello`], with the version of the protocol, and then
//! comes the current [`Snapshot`], so that a client that joins late knows everything.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const PROTOCOL_VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
pub enum ClientMessage {
    ListPorts,
    Connect {
        port: String,
    },
    Disconnect,
    /// Starts the job that was uploaded as a binary frame. Only after `SetOrigin` in this
    /// connection to the machine.
    Start,
    Pause,
    Resume,
    /// Feed hold, wait until the machine stands, soft reset.
    Stop,
    /// Clears an alarm or the door state. Never done on its own.
    Unlock,
    /// Makes the place of the head the origin of the drawing (the work zero of the machine).
    SetOrigin,
    /// Moves the head by this many mm of the drawing: x to the right, y down. The server turns it
    /// by the profile of the machine. Several are carried out one after another.
    Jog {
        dx: f64,
        dy: f64,
    },
    /// Stops the jogs at once, as when the button is let go.
    JogCancel,
    /// Runs the head around what the job burns, with the laser off. The job stays ready.
    Outline,
    /// Moves the head to the origin.
    GoToOrigin,
    /// Runs the homing cycle. Refused unless the configuration of the machine allows it.
    Home,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
pub enum ServerMessage {
    Hello {
        protocol: u32,
        server: String,
    },
    Ports {
        ports: Vec<String>,
    },
    /// The whole state, sent after `Hello` and at every change.
    State {
        snapshot: Snapshot,
    },
    /// The answer to an uploaded toolpath, to the client that sent it: the job is made and has
    /// this many lines. It comes even when the state does not change, as for the same job again.
    Uploaded {
        lines: u32,
    },
    /// A command that could not be carried out. It goes to the client that sent it.
    Error {
        message: String,
    },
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
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
pub enum Job {
    None,
    /// Uploaded and made into G-code, ready for `Start`.
    Loaded {
        lines: u32,
    },
    Running {
        acked: u32,
        total: u32,
        paused: bool,
    },
    Finished,
    Stopped,
    Failed {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Snapshot {
    pub connection: Connection,
    pub status: Option<MachineStatus>,
    pub job: Job,
    /// The origin was set in this connection to the machine, so a job may start.
    pub origin_set: bool,
    /// The number of the alarm that the machine went into (`ALARM:9`), until it leaves the alarm.
    pub alarm: Option<u8>,
    /// The configuration says that this machine may home (`homing = true`).
    pub homing_allowed: bool,
}

impl Default for Snapshot {
    fn default() -> Self {
        Snapshot {
            connection: Connection::Disconnected,
            status: None,
            job: Job::None,
            origin_set: false,
            alarm: None,
            homing_allowed: false,
        }
    }
}

/// The declarations of all the types for TypeScript, which are `ui/src/lib/protocol.ts`.
pub fn typescript() -> String {
    let cfg = ts_rs::Config::default();
    let declarations = [
        ClientMessage::decl(&cfg),
        ServerMessage::decl(&cfg),
        Connection::decl(&cfg),
        MachineStatus::decl(&cfg),
        Job::decl(&cfg),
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
