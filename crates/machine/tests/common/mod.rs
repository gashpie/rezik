//! Helpers shared by the tests that stream G-code to a device.
#![allow(dead_code)] // every test binary uses a different part

use machine::stream::is_ok;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use toolpath::Op;

/// A line-oriented view of a serial line, real or fake.
pub struct Conn<P> {
    pub port: P,
}

impl<P: Read + Write> Conn<P> {
    pub fn send(&mut self, text: &str) {
        self.port.write_all(text.as_bytes()).unwrap();
    }

    /// Next non-empty line, or `None` when the device closed the connection.
    pub fn line(&mut self) -> Option<String> {
        loop {
            let mut line = Vec::new();
            let mut byte = [0u8];
            loop {
                if self.port.read(&mut byte).unwrap() == 0 {
                    return None;
                }
                if byte[0] == b'\n' {
                    break;
                }
                line.push(byte[0]);
            }
            let line = String::from_utf8(line).unwrap().trim().to_string();
            if !line.is_empty() {
                return Some(line);
            }
        }
    }

    /// Lines up to and including the final `ok`.
    pub fn until_ok(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        loop {
            let line = self.line().expect("connection closed before ok");
            let done = is_ok(&line);
            lines.push(line);
            if done {
                return lines;
            }
        }
    }

    /// The next `ok` or `error:N`. Other lines, such as status reports or the
    /// debug output of a simulator, are skipped.
    pub fn reply(&mut self) -> String {
        loop {
            let line = self.line().expect("connection closed before a reply");
            if is_ok(&line) || line.starts_with("error") {
                return line;
            }
        }
    }
}

/// The samples of `cam`: a drawing and its operations.
pub fn samples() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../cam/tests/samples");
    let mut samples: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("the samples of cam")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .collect();
    samples.sort();
    samples
}

/// What the whole chain makes of a sample: its G-code, and the last point of its toolpath in
/// millimetres, which is where the head has to end up. `feed` replaces the feed rate of the
/// samples (in mm/min) when a test must not wait for a slow cut: the reply to `M5` at the end
/// of a job only comes when all the planned motion is done.
pub fn job_of(
    sample: &Path,
    profile: &post::Profile,
    feed: Option<f64>,
) -> (Vec<String>, (f64, f64)) {
    let svg = std::fs::read_to_string(sample.join("input.svg")).expect("input.svg");
    let operations =
        std::fs::read_to_string(sample.join("operations.json")).expect("operations.json");
    let mut operations: Vec<cam::Operation> =
        serde_json::from_str(&operations).expect("operations.json");
    for operation in &mut operations {
        let cam::Kind::Cut { feed: own, .. } = &mut operation.kind;
        if let Some(feed) = feed {
            *own = feed;
        }
    }
    let toolpath = cam::plan(&geom::svg::import(&svg).unwrap(), &operations).unwrap();
    let last = toolpath
        .ops
        .iter()
        .rev()
        .find_map(|op| match op {
            Op::Rapid(to) | Op::Feed { to, .. } => Some((to.x, to.y)),
            _ => None,
        })
        .expect("a toolpath that goes somewhere");
    (post::gcode(&toolpath, profile).unwrap(), last)
}
