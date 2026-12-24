//! A plotter made of software: it takes HPGL, never answers, and cuts no faster than its speed.
//!
//! Like the real one it has no flow control. What comes while its memory is full is lost, and
//! [`PlotterStats::overflowed`] says so, which a real plotter would show as a ruined cut.

use super::FakePort;
use super::picture::{Stroke, Work};
use crate::hpgl::{UNITS_PER_MM, move_time, target};
use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct PlotterProfile {
    /// How fast the head moves, in mm/s.
    pub speed: f64,
    /// How many bytes wait in the memory at most.
    pub memory: usize,
    /// Close the line after this many commands were carried out, as a pulled cable does.
    pub drop_after: Option<usize>,
}

impl Default for PlotterProfile {
    fn default() -> Self {
        PlotterProfile {
            speed: 100.0,
            memory: 256,
            drop_after: None,
        }
    }
}

/// What the plotter has done so far.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlotterSeen {
    /// The commands that were carried out, in order, each with its `;`.
    pub commands: Vec<String>,
    /// Most bytes ever waiting in the memory at once.
    pub peak: usize,
    /// Bytes came that the memory could not hold, and were lost.
    pub overflowed: bool,
}

#[derive(Clone, Default)]
pub struct PlotterStats {
    seen: Arc<Mutex<PlotterSeen>>,
    /// What the plotter has done on its material.
    pub work: Work,
}

impl PlotterStats {
    pub fn snapshot(&self) -> PlotterSeen {
        self.seen.lock().unwrap().clone()
    }
}

pub struct FakePlotter;

impl FakePlotter {
    /// Starts a plotter and returns the port to talk to it. It stops when the port is dropped.
    pub fn spawn(profile: PlotterProfile) -> (FakePort, PlotterStats) {
        let (host_tx, device_rx) = mpsc::channel();
        // The other end is kept so that reading waits; the plotter never writes to it.
        let (device_tx, host_rx) = mpsc::channel::<Vec<u8>>();
        let stats = PlotterStats::default();
        let seen = stats.clone();
        std::thread::spawn(move || {
            let _line = device_tx;
            run(profile, device_rx, seen);
        });
        let port = FakePort {
            tx: host_tx,
            rx: host_rx,
            pending: Vec::new(),
            pos: 0,
            timeout: None,
        };
        (port, stats)
    }
}

fn run(profile: PlotterProfile, incoming: Receiver<Vec<u8>>, stats: PlotterStats) {
    let mut memory: VecDeque<u8> = VecDeque::new();
    let mut at = (0i64, 0i64);
    let mut busy_until = Instant::now();
    let mut speed = profile.speed;
    loop {
        // Carry out what is in the memory, one command when the move before it has ended.
        while Instant::now() >= busy_until {
            let Some(end) = memory.iter().position(|&b| b == b';') else {
                break;
            };
            let bytes: Vec<u8> = memory.drain(..=end).collect();
            let command = String::from_utf8_lossy(&bytes).trim().to_string();
            if let Some(to) = target(&command) {
                busy_until = Instant::now() + move_time(at, to, speed);
                let mm = |(x, y): (i64, i64)| (x as f64 / UNITS_PER_MM, y as f64 / UNITS_PER_MM);
                stats.work.push(Stroke {
                    from: mm(at),
                    to: mm(to),
                    power: if command.starts_with("PD") { 1.0 } else { 0.0 },
                });
                at = to;
            } else if let Some(told) = command.strip_prefix("VS") {
                // In cm/s, until the next `IN;`.
                speed = told
                    .trim_end_matches(';')
                    .parse()
                    .map_or(speed, |cm: f64| cm * 10.0);
            } else if command == "IN;" {
                speed = profile.speed;
            }
            let mut seen = stats.seen.lock().unwrap();
            seen.commands.push(command);
            if profile.drop_after == Some(seen.commands.len()) {
                return;
            }
        }
        let wait = busy_until
            .saturating_duration_since(Instant::now())
            .max(Duration::from_millis(1));
        match incoming.recv_timeout(wait) {
            Ok(bytes) => {
                let mut seen = stats.seen.lock().unwrap();
                for byte in bytes {
                    if memory.len() < profile.memory {
                        memory.push_back(byte);
                    } else {
                        seen.overflowed = true;
                    }
                }
                seen.peak = seen.peak.max(memory.len());
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
