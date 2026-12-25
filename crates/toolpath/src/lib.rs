//! Common toolpath format.
//!
//! A toolpath is a list of operations in millimetres. It is produced by the
//! client, converted by the server for one concrete machine and streamed to it.

use serde::{Deserialize, Serialize};
use std::fmt;

/// First byte of every serialized toolpath. Bump it when the format changes.
const VERSION: u8 = 4;

/// A point in millimetres. Z is always present so 3D CAM needs no format change.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// One line of image engraving: power values of equal length along a straight line.
///
/// Pixel `i` covers the line from `i * step` to `(i + 1) * step` mm from `start` towards `end`,
/// so `end` is `power.len() * step` from `start`. This keeps an image from exploding into
/// millions of separate moves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RasterLine {
    pub start: Point,
    pub end: Point,
    /// The length of a pixel in mm.
    pub step: f64,
    /// In mm/min.
    pub feed: f64,
    /// Power per pixel: 0 is off, 255 is full power. The postprocessor scales it
    /// to the range of the machine.
    pub power: Vec<u8>,
}

/// One operation of a toolpath.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Op {
    /// Fast move with the tool off.
    Rapid(Point),
    /// Working move. `power` is 0 to 255, `feed` is in mm/min.
    Feed {
        to: Point,
        power: u8,
        feed: f64,
    },
    /// Switch to the tool with this number.
    Tool(u32),
    Raster(RasterLine),
    /// The speed of the spindle of a mill (`S`) from here to the next tool; `None` is the one of
    /// the tool. It comes only while the tool is above the material.
    Spindle(Option<u32>),
    /// The air at the head of a laser goes on or off.
    Air(bool),
    /// The place of the drawing that lies at the origin of a plotter, before all the moves. Without it the job lies in the
    /// corner that the plotter counts from.
    Origin(Point),
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Toolpath {
    pub ops: Vec<Op>,
}

#[derive(Debug, PartialEq)]
pub enum Error {
    /// The data was written by a different version of the format.
    Version(u8),
    /// Bytes remained after the toolpath.
    TrailingData,
    Postcard(postcard::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Version(v) => write!(f, "unsupported toolpath version {v}, expected {VERSION}"),
            Error::TrailingData => write!(f, "unexpected data after the toolpath"),
            Error::Postcard(e) => write!(f, "invalid toolpath data: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<postcard::Error> for Error {
    fn from(e: postcard::Error) -> Self {
        Error::Postcard(e)
    }
}

/// Serializes a toolpath: a version byte followed by the postcard encoding.
pub fn to_bytes(toolpath: &Toolpath) -> Result<Vec<u8>, Error> {
    let mut bytes = vec![VERSION];
    bytes.extend(postcard::to_stdvec(toolpath)?);
    Ok(bytes)
}

/// Loads a toolpath written by [`to_bytes`]. Never panics on bad input.
pub fn from_bytes(bytes: &[u8]) -> Result<Toolpath, Error> {
    let (&version, body) = bytes
        .split_first()
        .ok_or(Error::Postcard(postcard::Error::DeserializeUnexpectedEnd))?;
    if version != VERSION {
        return Err(Error::Version(version));
    }
    let (toolpath, rest) = postcard::take_from_bytes(body)?;
    if !rest.is_empty() {
        return Err(Error::TrailingData);
    }
    Ok(toolpath)
}

/// A number with three decimals (micrometres). A tiny negative number is `0.000`, not `-0.000`.
fn number(value: f64) -> String {
    let text = format!("{value:.3}");
    if text == "-0.000" {
        "0.000".to_string()
    } else {
        text
    }
}

fn point(point: &Point) -> String {
    format!(
        "{} {} {}",
        number(point.x),
        number(point.y),
        number(point.z)
    )
}

/// The toolpath as text, one operation per line, for tests that compare it with an expected
/// file and for logs. It does not depend on the saved format, so a new version of that format
/// does not change it.
pub fn to_text(toolpath: &Toolpath) -> String {
    let mut text = String::new();
    for op in &toolpath.ops {
        match op {
            Op::Tool(number) => text.push_str(&format!("tool {number}\n")),
            Op::Spindle(Some(rpm)) => text.push_str(&format!("spindle {rpm}\n")),
            Op::Spindle(None) => text.push_str("spindle of the tool\n"),
            Op::Air(on) => text.push_str(if *on { "air on\n" } else { "air off\n" }),
            Op::Origin(at) => text.push_str(&format!("origin {}\n", point(at))),
            Op::Rapid(to) => text.push_str(&format!("rapid {}\n", point(to))),
            Op::Feed { to, power, feed } => text.push_str(&format!(
                "feed {} power {power} feed {}\n",
                point(to),
                number(*feed)
            )),
            Op::Raster(line) => {
                let sum: u64 = line.power.iter().map(|&p| u64::from(p)).sum();
                text.push_str(&format!(
                    "raster {} to {} step {} feed {} pixels {} sum {sum}\n",
                    point(&line.start),
                    point(&line.end),
                    number(line.step),
                    number(line.feed),
                    line.power.len()
                ));
            }
        }
    }
    text
}
