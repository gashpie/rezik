//! Helpers shared by the tests that stream G-code to a device.
#![allow(dead_code)] // every test binary uses a different part

use std::collections::VecDeque;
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
            let done = line == "ok";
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
            if line == "ok" || line.starts_with("error") {
                return line;
            }
        }
    }
}

/// Character-counting streaming: send a line only when it fits into the
/// space left in the device buffer, and free that space on every reply.
pub fn stream_counting<P: Read + Write>(
    conn: &mut Conn<P>,
    lines: &[String],
    rx_buffer: usize,
) -> Vec<String> {
    let mut in_flight: VecDeque<usize> = VecDeque::new();
    let mut used = 0;
    let mut next = 0;
    let mut replies = Vec::new();
    while replies.len() < lines.len() {
        while next < lines.len() && used + lines[next].len() < rx_buffer {
            conn.send(&format!("{}\n", lines[next]));
            used += lines[next].len() + 1;
            in_flight.push_back(lines[next].len() + 1);
            next += 1;
        }
        let reply = conn.reply();
        used -= in_flight.pop_front().expect("reply without a sent line");
        replies.push(reply);
    }
    replies
}
