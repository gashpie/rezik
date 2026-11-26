//! G-code and HPGL postprocessors, output transform. For now: G-code for a GRBL laser.

use serde::Deserialize;
use std::fmt;
use toolpath::{Op, Point, RasterLine, Toolpath};

/// What is particular to one machine, applied as the last step of the output.
///
/// The axes are first swapped, then inverted, then scaled, in this order:
/// `(a, b)` is `(y, x)` if `swap_xy`, else `(x, y)`; the output `x` is `±a * scale_x`
/// and the output `y` is `±b * scale_y`. A field that is missing in a file is the identity.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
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
    /// In micrometres of the machine.
    at: (i64, i64),
    power: u32,
    speed: Option<f64>,
}

impl Writer<'_> {
    /// A move to a point of the toolpath: a cut with a power (0 to 255) and a feed, or a rapid.
    /// A move that goes nowhere is left out.
    fn go(&mut self, to: &Point, cut: Option<(u8, f64)>) {
        let target = machine(to, self.profile);
        let (dx, dy) = (target.0 - self.at.0, target.1 - self.at.1);
        if dx == 0 && dy == 0 {
            return;
        }
        self.at = target;
        let mut line = String::from(if cut.is_some() { "G1" } else { "G0" });
        if dx != 0 {
            line.push_str(&format!(" X{}", mm(dx)));
        }
        if dy != 0 {
            line.push_str(&format!(" Y{}", mm(dy)));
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

/// G-code for a GRBL laser, one line per element, with no line ends.
///
/// Algorithm: the head is taken to stand at the origin of the drawing (0, 0), and every move is
/// relative to the one before (`G91`). Positions are rounded to micrometres first and the move is
/// the difference of two rounded positions, so that the error of rounding never adds up: the
/// moves always add up to the last position. `S` and `F` are written only when they change, as
/// GRBL keeps them, but `F` always before the first cut. A move that goes nowhere is left out.
/// The laser is in dynamic mode (`M4`), where `G0` has it off and the power of a cut follows the
/// speed of the head, which is what an engraving needs at the ends of its lines.
pub fn gcode(toolpath: &Toolpath, profile: &Profile) -> Result<Vec<String>, Error> {
    let mut writer = Writer {
        profile,
        lines: vec!["G21".to_string(), "G91".to_string(), "M4 S0".to_string()],
        at: (0, 0),
        power: 0,
        speed: None,
    };
    for (index, op) in toolpath.ops.iter().enumerate() {
        let (to, cut) = match op {
            Op::Raster(line) => {
                writer.raster(line, index)?;
                continue;
            }
            Op::Tool(_) => return Err(Error::Unsupported("tool change")),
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
    lines.push("G90".to_string());
    Ok(lines)
}
