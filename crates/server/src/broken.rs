//! A job that did not come to its end, and going on with it.
//!
//! What was sent to the machine is kept in a file when a job starts, and how far it has come in a second, small one
//! every few seconds, so that both are there also when the application or the computer has ended. Once the job is
//! broken off, the place where it ended is found from them, and a place to go on from can be chosen.

use crate::config::{Kind, MachineConfig};
use crate::protocol::BrokenJob;
use post::{Profile, Way};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// A program with the tool that it needs, on a machine that has tools.
pub type Program = (Option<u32>, Vec<String>);

/// A job as it was sent to the machine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sent {
    pub machine: String,
    pub kind: Kind,
    pub programs: Vec<Program>,
    /// How its places are turned back into those of the drawing: the profile, and how far a plotter had to move the job.
    pub profile: Profile,
    pub shift: (f64, f64),
    /// The place of the drawing that lies at the origin of the machine, when the job was moved.
    #[serde(default)]
    pub laid: Option<(f64, f64)>,
}

/// How far the job has come, as the machine has said it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Reached {
    /// Which program runs, and from which of its places (see [`post::Way`]).
    pub program: usize,
    pub from: f64,
    /// How many of the lines that were sent are answered, and how many moves the machine keeps.
    pub answered: usize,
    pub held: usize,
    /// Where the head was seen last, in mm from the origin.
    pub head: Option<[f64; 3]>,
    /// The program waits for its tool, whose zero of Z is not known.
    pub tool_change: bool,
}

/// A job that was broken off, with the place to go on from.
#[derive(Debug)]
pub struct Broken {
    pub sent: Sent,
    ways: Vec<Way>,
    /// Where it ended, and from where it goes on, in mm of the work of the whole job.
    ended: f64,
    at: f64,
    /// The place that was offered: a little before the end.
    offered: f64,
    /// The place is known from the machine or was chosen. A plotter does not say where it is.
    chosen: bool,
    /// The program whose tool is in the machine, if its zero of Z was set.
    tool_in: Option<usize>,
}

/// How far before the place where the job ended it goes on, in mm: so that no bit is left out, and a mill goes down where
/// it has cut already.
fn back(kind: Kind) -> f64 {
    match kind {
        Kind::GrblLaser => 1.0,
        Kind::GrblMill => 5.0,
        Kind::HpglPlotter => 0.0,
    }
}

/// Less than any way, in mm: what adding up the ways of a job may be off by.
const NOTHING: f64 = 1e-6;

impl Broken {
    /// `None` for a job that has not begun, or that has nothing left.
    pub fn new(sent: Sent, reached: &Reached) -> Option<Broken> {
        let ways: Vec<Way> = sent
            .programs
            .iter()
            .map(|(_, lines)| Way::of(lines))
            .collect();
        let (way, (_, lines)) = (ways.get(reached.program)?, &sent.programs[reached.program]);
        let Reached {
            from,
            answered,
            held,
            head,
            ..
        } = *reached;
        let place = if from > 0.0 {
            // What ran was the rest of the program.
            let rest = way.rest(lines, from)?;
            from + (Way::of(&rest.lines).reached(answered, held, head) - rest.before).max(0.0)
        } else {
            way.reached(answered, held, head)
        };
        let place = place.min(way.length);
        let before: f64 = ways[..reached.program].iter().map(|w| w.length).sum();
        let all: f64 = ways.iter().map(|w| w.length).sum();
        let ended = before + place;
        // Also a job of which it is not known that anything is done may have been worked on: the user chooses then.
        if ended <= 0.0 && answered == 0 || ended >= all - NOTHING {
            return None;
        }
        let at = before + way.back(place, back(sent.kind));
        Some(Broken {
            chosen: sent.kind != Kind::HpglPlotter,
            tool_in: (!reached.tool_change).then_some(reached.program),
            sent,
            ways,
            ended,
            at,
            offered: at,
        })
    }

    pub fn is_of(&self, machine: &MachineConfig) -> bool {
        self.sent.machine == machine.name && self.sent.kind == machine.kind
    }

    fn length(&self) -> f64 {
        self.ways.iter().map(|w| w.length).sum()
    }

    /// The program of the place to go on from, and the place in it.
    pub fn place(&self) -> (usize, f64) {
        let mut at = self.at;
        for (program, way) in self.ways.iter().enumerate() {
            if at < way.length - NOTHING {
                return (program, at);
            }
            at -= way.length;
        }
        // A place is always before the end of the job. At the end of one program it is the beginning of the next.
        (0, 0.0)
    }

    pub fn chosen(&self) -> bool {
        self.chosen
    }

    /// Whether the zero of Z that was there when the job ended is that of the tool which is needed now.
    pub fn same_tool(&self) -> bool {
        self.tool_in == Some(self.place().0)
    }

    /// The zero of Z was set: for the tool that is needed at the chosen place, as the user was told.
    pub fn tool_is_in(&mut self) {
        self.tool_in = Some(self.place().0);
    }

    pub fn choose(&mut self, at: Option<f64>) {
        let at = at.unwrap_or(self.offered);
        // Not quite the end, where nothing would be left.
        self.at = at.clamp(0.0, (self.length() - 0.01).max(0.0));
        self.chosen = true;
    }

    /// Chooses the place that is nearest to a point of the drawing.
    pub fn choose_near(&mut self, x: f64, y: f64) {
        let laid = self.sent.laid.unwrap_or_default();
        let (x, y) = post::jog(x - laid.0, y - laid.1, &self.sent.profile);
        let (x, y) = (x + self.sent.shift.0, y + self.sent.shift.1);
        let mut before = 0.0;
        let mut best: Option<(f64, f64)> = None;
        for way in &self.ways {
            if let Some((far, at)) = way.place_near(x, y, self.at - before) {
                let this = (far, before + at);
                let nearer = best.is_none_or(|best| {
                    this.0 < best.0 - 0.05
                        || this.0 < best.0 + 0.05
                            && (this.1 - self.at).abs() < (best.1 - self.at).abs()
                });
                if nearer {
                    best = Some(this);
                }
            }
            before += way.length;
        }
        if let Some((_, at)) = best {
            self.choose(Some(at));
        }
    }

    /// The programs that are left, the first one from its place on.
    pub fn rest(&self) -> Option<Vec<Program>> {
        let (program, from) = self.place();
        let mut programs = self.sent.programs[program..].to_vec();
        if from > 0.0 {
            programs[0].1 = self.ways[program].rest(&programs[0].1, from)?.lines;
        }
        Some(programs)
    }

    pub fn shown(&self) -> BrokenJob {
        let (program, at) = self.place();
        let [x, y, _] = self.ways[program].point(at).unwrap_or_default();
        let (x, y) = post::drawn(
            x - self.sent.shift.0,
            y - self.sent.shift.1,
            &self.sent.profile,
        );
        let laid = self.sent.laid.unwrap_or_default();
        BrokenJob {
            at: self.at,
            ended: self.ended,
            length: self.length(),
            x: x + laid.0,
            y: y + laid.1,
            chosen: self.chosen,
            tool: self.sent.programs[program].0,
            same_tool: self.same_tool(),
        }
    }
}

/// The two files, beside the configuration. A server without a file of its configuration keeps nothing.
pub struct Files {
    job: PathBuf,
    place: PathBuf,
}

/// First beside the file and then in its place, so that a failure does not leave half a file.
fn write(path: &Path, what: &impl Serialize) -> io::Result<()> {
    let beside = path.with_extension("new");
    fs::write(&beside, serde_json::to_vec(what)?)?;
    fs::rename(&beside, path)
}

fn read<T: for<'a> Deserialize<'a>>(path: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

impl Files {
    pub fn beside(config: Option<&PathBuf>) -> Option<Files> {
        let config = config?;
        Some(Files {
            job: config.with_file_name("last-job.json"),
            place: config.with_file_name("last-job-place.json"),
        })
    }

    /// The place goes first, so that one of the job before is never taken for one of this job.
    pub fn start(&self, sent: &Sent, reached: &Reached) -> io::Result<()> {
        self.forget();
        if let Some(folder) = self.job.parent() {
            fs::create_dir_all(folder)?;
        }
        write(&self.job, sent)?;
        self.reached(reached)
    }

    pub fn reached(&self, reached: &Reached) -> io::Result<()> {
        write(&self.place, reached)
    }

    pub fn forget(&self) {
        let _ = fs::remove_file(&self.place);
        let _ = fs::remove_file(&self.job);
    }

    /// The job that was broken off when the server ended. A file that cannot be read is none.
    pub fn load(&self) -> Option<Broken> {
        let reached: Reached = read(&self.place)?;
        Broken::new(read(&self.job)?, &reached)
    }
}
