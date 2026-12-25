//! What every driver of a machine has in common: the commands that it is given, the events that
//! it tells, and its handle. A driver owns its port in a thread of its own, so a server can use it
//! from any thread. A machine that cannot do a command says [`Event::Rejected`].
//!
//! The words are those of GRBL, which was the first driver; a machine that knows less (a plotter
//! says nothing at all) simply never tells some of the events.

use crate::status::Status;
use crate::time::Limits;
use std::sync::mpsc::Sender;
use std::thread::JoinHandle;
use std::time::Duration;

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
    /// For a plotter: the speed of the head in mm/s and the time to lift or lower the tool, from the next job on.
    Pace {
        speed: f64,
        tool_time: Duration,
    },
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
    /// Move the head (`$J=`): by `x`, `y` and `z` mm if `relative`, or to that place of the work
    /// coordinates. In mm/min. Only when the machine is idle or jogs already, and nothing runs.
    /// `Z` is sent only when `z` is not 0, so an absolute jog keeps the height of the tool.
    Jog {
        x: f64,
        y: f64,
        z: f64,
        feed: f64,
        relative: bool,
    },
    /// The tip of the tool is this many mm above the work zero of Z (`G10 L20 P1 Z..`): 0 when it
    /// touches the material, as found by hand. Only when the machine is idle and nothing runs.
    SetZ(f64),
    /// Lower the tool until it touches the plate of the probe (`G38.2`), at most `travel` mm at
    /// `feed` mm/min, then make the place of the touch `plate` mm above the work zero of Z. Only
    /// when the machine is idle and nothing runs. Nothing touched ends in an alarm of the machine.
    Probe {
        travel: f64,
        feed: f64,
        plate: f64,
    },
    /// Stop the jogs (0x85), as when the button is let go. It does nothing to a job.
    JogCancel,
    /// Run the homing cycle (`$H`). Only when the machine is idle or in alarm, and nothing runs.
    /// The driver sends it whenever it is told to: whether a machine may home is decided above.
    Home,
    /// Make the feed of the job that runs more or less, by 10 or 1 % of what is programmed, or 0 to go back to it. It
    /// works at once, also on the move that is being done. The machine keeps it from 10 to 200 %. A job starts at 100 %.
    AdjustFeed(i8),
    /// The same for the power of a laser or the speed of a spindle.
    AdjustPower(i8),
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
    /// How fast the machine can move, as its settings say. Only when it could be asked.
    Limits(Limits),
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
    /// The job of a `Start` was not taken, and why.
    NotStarted {
        reason: String,
    },
    /// Another command was not carried out, and why.
    Rejected {
        reason: String,
    },
    Unlocked,
    /// The work zero is where the head stands.
    OriginSet,
    /// The work zero of Z is set, by hand or by the probe.
    ZSet,
    /// The homing cycle has ended and the machine knows where it is.
    Homed,
    /// The machine went into an alarm, with its number (`ALARM:9`).
    Alarm(u8),
    /// Where the work zero is in the coordinates of the machine, when the machine says it and it
    /// is not what it was.
    Offset((f64, f64, f64)),
    /// The feed and the power (or the speed of the spindle) in % of what is programmed, when they change.
    Adjusted {
        feed: u8,
        power: u8,
    },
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
    /// The handle of a driver that runs in `thread` and reads its commands from the other end
    /// of `commands`.
    pub(crate) fn new(commands: Sender<Command>, thread: JoinHandle<()>) -> Driver {
        Driver {
            commands,
            thread: Some(thread),
        }
    }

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
