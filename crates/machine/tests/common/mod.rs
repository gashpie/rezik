//! Helpers shared by the tests that stream G-code to a device.
#![allow(dead_code)] // every test binary uses a different part

use machine::stream::is_ok;
use std::io::{Read, Write};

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
