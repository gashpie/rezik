//! G-code and HPGL postprocessors, output transform.

pub mod calibrate;
mod hpgl;
mod mill;
mod rest;

pub use hpgl::{hpgl, hpgl_outline, hpgl_shift};
pub use mill::{Spindle, mill, mill_outline};
pub use rest::{Rest, Way};

use serde::{Deserialize, Serialize};
use std::fmt;
use toolpath::{Op, Point, RasterLine, Toolpath};

/// What is particular to one machine, applied as the last step of the output.
///
/// The axes are first swapped, then inverted, then scaled, in this order:
/// `(a, b)` is `(y, x)` if `swap_xy`, else `(x, y)`; the output `x` is `±a * scale_x`
/// and the output `y` is `±b * scale_y`. A field that is missing in a file is the identity.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Profile {
    pub swap_xy: bool,
    pub invert_x: bool,
    pub invert_y: bool,
    /// Calibration of the real length of a move: 1.01 makes the machine go 1 % further.
    pub scale_x: f64,
    pub scale_y: f64,
    /// The value of `S` for the full power, for GRBL the setting `$30`.
    pub power_max: u32,
}

impl Default for Profile {
    fn default() -> Self {
        Profile {
            swap_xy: false,
            invert_x: false,
            invert_y: false,
            scale_x: 1.0,
            scale_y: 1.0,
            power_max: 1000,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Error {
    /// The toolpath has an operation that this machine does not do.
    Unsupported(&'static str),
    /// The toolpath leaves the plane, which a laser with no Z axis cannot follow. It is the
    /// number of the operation (from 0).
    NotFlat { op: usize },
    /// A raster line whose length is not its number of pixels times their size, or with a size
    /// that is not positive.
    BadRaster { op: usize },
    /// A tool change to a tool that the mill does not have.
    UnknownTool(u32),
    /// A speed that the spindle of the mill does not have, and its highest one.
    SpindleSpeed { rpm: u32, max: u32 },
    /// A move of a mill before any tool was chosen. It is the number of the operation.
    NoTool { op: usize },
    /// The job goes to the other side of the origin of the plotter, where the head cannot go.
    BeforeOrigin,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unsupported(what) => write!(f, "this machine does not do {what}"),
            Error::NotFlat { op } => write!(
                f,
                "operation {op} is not in the plane, and the laser has no Z axis"
            ),
            Error::BadRaster { op } => write!(
                f,
                "operation {op} is a raster line that does not fit its pixels"
            ),
            Error::UnknownTool(tool) => write!(f, "the mill has no tool {tool}"),
            Error::SpindleSpeed { rpm, max } => write!(
                f,
                "a layer wants the spindle at {rpm}, and this mill has speeds from 1 to {max}"
            ),
            Error::NoTool { op } => write!(f, "operation {op} moves before a tool was chosen"),
            Error::BeforeOrigin => write!(
                f,
                "a part of the job lies before the origin of the plotter: set the origin further to the corner"
            ),
        }
    }
}

impl std::error::Error for Error {}

/// A point of the toolpath in micrometres of the machine, after the profile.
fn machine(point: &Point, profile: &Profile) -> (i64, i64) {
    let (a, b) = if profile.swap_xy {
        (point.y, point.x)
    } else {
        (point.x, point.y)
    };
    let x = if profile.invert_x { -a } else { a } * profile.scale_x;
    let y = if profile.invert_y { -b } else { b } * profile.scale_y;
    ((x * 1000.0).round() as i64, (y * 1000.0).round() as i64)
}

/// Micrometres as millimetres with no needless zeros: 10000 is `10`, -2501 is `-2.501`.
fn mm(um: i64) -> String {
    let sign = if um < 0 { "-" } else { "" };
    let (whole, fraction) = (um.abs() / 1000, um.abs() % 1000);
    if fraction == 0 {
        format!("{sign}{whole}")
    } else {
        format!(
            "{sign}{whole}.{}",
            format!("{fraction:03}").trim_end_matches('0')
        )
    }
}

/// Writes the moves: where the head is, and the power and speed that GRBL remembers.
struct Writer<'a> {
    profile: &'a Profile,
    lines: Vec<String>,
    /// In micrometres of the machine, from the work zero. Not known before the first move.
    at: Option<(i64, i64)>,
    power: u32,
    speed: Option<f64>,
}

impl Writer<'_> {
    /// A move to a point of the toolpath: a cut with a power (0 to 255) and a feed, or a rapid.
    /// A move that goes nowhere is left out, and so is an axis that stays; the first move names
    /// both axes, because the head may be anywhere before it.
    fn go(&mut self, to: &Point, cut: Option<(u8, f64)>) {
        let target = machine(to, self.profile);
        let (x, y) = match self.at {
            Some(at) => (at.0 != target.0, at.1 != target.1),
            None => (true, true),
        };
        if !x && !y {
            return;
        }
        self.at = Some(target);
        let mut line = String::from(if cut.is_some() { "G1" } else { "G0" });
        if x {
            line.push_str(&format!(" X{}", mm(target.0)));
        }
        if y {
            line.push_str(&format!(" Y{}", mm(target.1)));
        }
        if let Some((cut_power, feed)) = cut {
            let s =
                (f64::from(cut_power) / 255.0 * f64::from(self.profile.power_max)).round() as u32;
            if s != self.power {
                line.push_str(&format!(" S{s}"));
                self.power = s;
            }
            if self.speed != Some(feed) {
                line.push_str(&format!(" F{feed}"));
                self.speed = Some(feed);
            }
        }
        self.lines.push(line);
    }

    /// A raster line: a rapid to its start if the head is not there, and then one cut for every
    /// run of pixels of the same power, dark ones too, so that the head keeps its speed.
    fn raster(&mut self, line: &RasterLine, op: usize) -> Result<(), Error> {
        if line.start.z.abs() > 1e-9 || line.end.z.abs() > 1e-9 {
            return Err(Error::NotFlat { op });
        }
        if line.power.is_empty() {
            return Ok(());
        }
        let (dx, dy) = (line.end.x - line.start.x, line.end.y - line.start.y);
        let length = dx.hypot(dy);
        let pixels = line.power.len() as f64;
        let bad_step = line.step.is_nan() || line.step <= 0.0;
        if bad_step || (length - pixels * line.step).abs() > 1e-6 * pixels.max(1.0) {
            return Err(Error::BadRaster { op });
        }
        self.go(&line.start, None);
        let mut from = 0;
        while from < line.power.len() {
            let power = line.power[from];
            let run = line.power[from..]
                .iter()
                .take_while(|&&p| p == power)
                .count();
            from += run;
            // From the start every time, so that no error adds up along the line.
            let along = from as f64 / pixels;
            let to = Point {
                x: line.start.x + dx * along,
                y: line.start.y + dy * along,
                z: 0.0,
            };
            self.go(&to, Some((power, line.feed)));
        }
        Ok(())
    }
}

/// What every program starts with: millimetres, absolute positions, the work coordinates G54.
const START: [&str; 3] = ["G21", "G90", "G54"];

/// G-code for a GRBL laser, one line per element, with no line ends.
///
/// Algorithm: the origin of the drawing (0, 0) is the work zero of the machine (G54), which the
/// user sets where the head stands, and every position is absolute (`G90`) and rounded to a
/// micrometre on its own, so that no error adds up. `S` and `F` are written only when they change,
/// as GRBL keeps them, but `F` always before the first cut. A move that goes nowhere is left out.
/// The laser is in dynamic mode (`M4`), where `G0` has it off and the power of a cut follows the
/// speed of the head, which is what an engraving needs at the ends of its lines.
pub fn gcode(toolpath: &Toolpath, profile: &Profile) -> Result<Vec<String>, Error> {
    let mut lines: Vec<String> = START.iter().map(|line| line.to_string()).collect();
    lines.push("M4 S0".to_string());
    let mut writer = Writer {
        profile,
        lines,
        at: None,
        power: 0,
        speed: None,
    };
    let mut air = false;
    for (index, op) in toolpath.ops.iter().enumerate() {
        let (to, cut) = match op {
            Op::Air(on) => {
                writer.lines.push(if *on { "M8" } else { "M9" }.to_string());
                air = *on;
                continue;
            }
            Op::Raster(line) => {
                writer.raster(line, index)?;
                continue;
            }
            Op::Tool(_) | Op::Spindle(_) => return Err(Error::Unsupported("tool change")),
            Op::Origin(_) => return Err(Error::Unsupported("the marks of a sheet")),
            Op::Rapid(to) => (to, None),
            Op::Feed { to, power, feed } => (to, Some((*power, *feed))),
        };
        if to.z.abs() > 1e-9 {
            return Err(Error::NotFlat { op: index });
        }
        writer.go(to, cut);
    }
    let mut lines = writer.lines;
    lines.push("M5".to_string());
    if air {
        lines.push("M9".to_string());
    }
    Ok(lines)
}

/// G-code that runs the head around everything that the toolpath burns, with the laser off
/// (`M5` and rapid moves), so that the user sees where the job will be before it starts. It ends
/// at the corner where it began. `None` when nothing burns. Dark moves, as the overscan of an
/// engraving, are not part of it.
pub fn outline(toolpath: &Toolpath, profile: &Profile) -> Result<Option<Vec<String>>, Error> {
    // The smallest and the largest x and y of what burns, in micrometres of the machine.
    let mut area: Option<[i64; 4]> = None;
    let mut add = |point: &Point| {
        let (x, y) = machine(point, profile);
        let a = area.get_or_insert([x, y, x, y]);
        *a = [a[0].min(x), a[1].min(y), a[2].max(x), a[3].max(y)];
    };
    let mut head: Option<&Point> = None;
    for op in &toolpath.ops {
        match op {
            Op::Tool(_) | Op::Spindle(_) => return Err(Error::Unsupported("tool change")),
            Op::Air(_) | Op::Origin(_) => {}
            Op::Rapid(to) => head = Some(to),
            Op::Feed { to, power, .. } => {
                if *power > 0 {
                    head.into_iter().chain([to]).for_each(&mut add);
                }
                head = Some(to);
            }
            Op::Raster(line) => {
                if line.power.iter().any(|&p| p > 0) {
                    [&line.start, &line.end].into_iter().for_each(&mut add);
                }
                head = Some(&line.end);
            }
        }
    }
    Ok(area.map(|[x0, y0, x1, y1]| {
        let mut lines: Vec<String> = START.iter().map(|line| line.to_string()).collect();
        lines.push("M5".to_string());
        lines.push(format!("G0 X{} Y{}", mm(x0), mm(y0)));
        lines.push(format!("G0 X{}", mm(x1)));
        lines.push(format!("G0 Y{}", mm(y1)));
        lines.push(format!("G0 X{}", mm(x0)));
        lines.push(format!("G0 Y{}", mm(y0)));
        lines
    }))
}

/// The point of the drawing that is at a place of the machine, both in mm: the profile the other way.
pub fn drawn(x: f64, y: f64, profile: &Profile) -> (f64, f64) {
    let a = x / profile.scale_x * if profile.invert_x { -1.0 } else { 1.0 };
    let b = y / profile.scale_y * if profile.invert_y { -1.0 } else { 1.0 };
    if profile.swap_xy { (b, a) } else { (a, b) }
}

/// A move of the head by (dx, dy) mm of the drawing, as a move of the machine: the profile turns
/// and scales it as it does the drawing, so that right in the drawing is right on the sheet.
pub fn jog(dx: f64, dy: f64, profile: &Profile) -> (f64, f64) {
    let (x, y) = machine(
        &Point {
            x: dx,
            y: dy,
            z: 0.0,
        },
        profile,
    );
    (x as f64 / 1000.0, y as f64 / 1000.0)
}
