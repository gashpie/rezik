//! G-code for a GRBL mill.

use crate::{Error, Profile, START, machine, mm};
use toolpath::{Op, Point, Toolpath};

/// How long the spindle has to get to its speed before the tool goes into the material, in s.
// ponytail: a fixed wait; a setting if a spindle needs longer.
const SPIN_UP: f64 = 3.0;

/// A tool of the mill, as far as G-code needs it: its number and the speed of the spindle (`S`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spindle {
    pub tool: u32,
    pub rpm: u32,
}

/// The G-code of a toolpath of a mill, one program per tool: a toolpath is divided at every
/// tool change, and the tool is changed by hand between two programs.
///
/// Algorithm: every program lifts the tool to its first height, then starts the spindle at the
/// speed of its tool, or of the layer when it has its own (`M3 S`), and waits until it turns at speed, so that the spindle never starts
/// with the tool on the material (where it stood for its zero of Z); it ends with the spindle off
/// (`M5`). X and Y go through the profile
/// of the machine as for the laser; Z is the height above the top of the material, as it is. A
/// rapid move goes up first and then sideways, or sideways first and then down, so that the tool
/// never crosses the material fast; the first move of a program, from wherever the tool is, goes
/// up first. Every position is absolute and rounded to a micrometre on its own.
pub fn mill(
    toolpath: &Toolpath,
    profile: &Profile,
    spindles: &[Spindle],
) -> Result<Vec<Vec<String>>, Error> {
    let mut programs: Vec<Vec<String>> = Vec::new();
    let mut writer: Option<Writer> = None;
    for (index, op) in toolpath.ops.iter().enumerate() {
        match op {
            Op::Tool(number) => {
                let spindle = spindles
                    .iter()
                    .find(|s| s.tool == *number)
                    .ok_or(Error::UnknownTool(*number))?;
                if let Some(done) = writer.take() {
                    programs.push(done.finish());
                }
                writer = Some(Writer::new(profile, spindle.rpm));
            }
            Op::Air(_) => return Err(Error::Unsupported("air")),
            Op::Origin(_) => return Err(Error::Unsupported("the marks of a sheet")),
            Op::Spindle(speed) => {
                if let Some(rpm) = speed.filter(|&rpm| rpm == 0 || rpm > profile.power_max) {
                    let max = profile.power_max;
                    return Err(Error::SpindleSpeed { rpm, max });
                }
                writer
                    .as_mut()
                    .ok_or(Error::NoTool { op: index })?
                    .turn(*speed);
            }
            Op::Raster(_) => return Err(Error::Unsupported("engraving of images")),
            Op::Rapid(to) => writer
                .as_mut()
                .ok_or(Error::NoTool { op: index })?
                .rapid(to),
            Op::Feed { to, feed, .. } => writer
                .as_mut()
                .ok_or(Error::NoTool { op: index })?
                .feed(to, *feed),
        }
    }
    programs.extend(writer.map(Writer::finish));
    Ok(programs)
}

struct Writer<'a> {
    profile: &'a Profile,
    lines: Vec<String>,
    /// The speed of the spindle with this tool when a layer has none of its own.
    rpm: u32,
    /// The speed that the spindle has to get before the next move: at the start, after the first
    /// lift, and when a layer has another one.
    start: Option<u32>,
    /// In micrometres: X and Y of the machine, Z as it is. Not known before the first move.
    at: Option<(i64, i64, i64)>,
    speed: Option<f64>,
}

impl<'a> Writer<'a> {
    fn new(profile: &'a Profile, rpm: u32) -> Self {
        Writer {
            profile,
            lines: START.iter().map(|line| line.to_string()).collect(),
            rpm,
            start: Some(rpm),
            at: None,
            speed: None,
        }
    }

    fn turn(&mut self, speed: Option<u32>) {
        self.start = Some(speed.unwrap_or(self.rpm));
    }

    fn spin(&mut self) {
        if let Some(rpm) = self.start.take() {
            self.lines.push(format!("M3 S{rpm}"));
            self.lines.push(format!("G4 P{SPIN_UP}"));
        }
    }

    fn target(&self, to: &Point) -> (i64, i64, i64) {
        let (x, y) = machine(to, self.profile);
        (x, y, (to.z * 1000.0).round() as i64)
    }

    /// A line of the axes that change, or of all of them for the first move.
    fn line(&mut self, code: &str, to: (i64, i64, i64), axes: [bool; 3], feed: Option<f64>) {
        let mut line = String::from(code);
        for (axis, (name, value)) in axes.iter().zip([("X", to.0), ("Y", to.1), ("Z", to.2)]) {
            if *axis {
                line.push_str(&format!(" {name}{}", mm(value)));
            }
        }
        if let Some(feed) = feed.filter(|&f| self.speed != Some(f)) {
            line.push_str(&format!(" F{feed}"));
            self.speed = Some(feed);
        }
        self.lines.push(line);
    }

    fn rapid(&mut self, to: &Point) {
        let target = self.target(to);
        let Some(at) = self.at else {
            // From wherever the tool is: up (or down) first, then over.
            self.line("G0", target, [false, false, true], None);
            self.spin();
            self.line("G0", target, [true, true, false], None);
            self.at = Some(target);
            return;
        };
        self.spin();
        let sideways = at.0 != target.0 || at.1 != target.1;
        let up = target.2 > at.2;
        if up {
            self.line("G0", target, [false, false, true], None);
        }
        if sideways {
            self.line(
                "G0",
                target,
                [at.0 != target.0, at.1 != target.1, false],
                None,
            );
        }
        if target.2 < at.2 {
            self.line("G0", target, [false, false, true], None);
        }
        self.at = Some(target);
    }

    fn feed(&mut self, to: &Point, feed: f64) {
        self.spin();
        let target = self.target(to);
        let axes = match self.at {
            Some(at) => [at.0 != target.0, at.1 != target.1, at.2 != target.2],
            None => [true; 3],
        };
        if axes == [false; 3] {
            return;
        }
        self.line("G1", target, axes, Some(feed));
        self.at = Some(target);
    }

    fn finish(mut self) -> Vec<String> {
        self.lines.push("M5".to_string());
        self.lines
    }
}

/// G-code that runs the tool around everything that the toolpath cuts, at the highest height of
/// the job and with the spindle off, so that the user sees where the job will be. It goes up
/// first and ends at the corner where it began. `None` when nothing is cut.
pub fn mill_outline(toolpath: &Toolpath, profile: &Profile) -> Option<Vec<String>> {
    let mut area: Option<[i64; 4]> = None;
    let mut top = f64::NEG_INFINITY;
    for op in &toolpath.ops {
        match op {
            Op::Rapid(to) => top = top.max(to.z),
            Op::Feed { to, .. } => {
                let (x, y) = machine(to, profile);
                let a = area.get_or_insert([x, y, x, y]);
                *a = [a[0].min(x), a[1].min(y), a[2].max(x), a[3].max(y)];
            }
            Op::Tool(_) | Op::Raster(_) | Op::Spindle(_) | Op::Air(_) | Op::Origin(_) => {}
        }
    }
    let [x0, y0, x1, y1] = area?;
    let top = (top.max(0.0) * 1000.0).round() as i64;
    let mut lines: Vec<String> = START.iter().map(|line| line.to_string()).collect();
    lines.push("M5".to_string());
    lines.push(format!("G0 Z{}", mm(top)));
    lines.push(format!("G0 X{} Y{}", mm(x0), mm(y0)));
    lines.push(format!("G0 X{}", mm(x1)));
    lines.push(format!("G0 Y{}", mm(y1)));
    lines.push(format!("G0 X{}", mm(x0)));
    lines.push(format!("G0 Y{}", mm(y0)));
    Some(lines)
}
