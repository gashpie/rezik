//! Streaming of G-code lines to a GRBL device, for experiment E3.
//!
//! The streamer works over any `Read + Write`, so the same code runs against the
//! fake device, a simulator and a real serial port. The driver of milestone 2
//! builds on it.

use std::collections::VecDeque;
use std::fmt;
use std::io::{self, ErrorKind, Read, Write};
use std::time::{Duration, Instant};

/// How many lines may wait in the device at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Window {
    /// Character counting: send a line as soon as it fits into the free bytes of
    /// the device's receive buffer of this size.
    Counting(usize),
    /// Send one line and wait for its reply before the next.
    Synchronous,
}

/// What a finished run measured.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub lines: usize,
    pub oks: usize,
    pub elapsed: Duration,
    /// Most bytes waiting in the device at once.
    pub max_in_flight: usize,
    /// Bytes waiting in the device, averaged over time.
    pub mean_in_flight: f64,
}

#[derive(Debug)]
pub enum StreamError {
    /// The device answered `error:N` to this line (counted from 1).
    Device { line: usize, reply: String },
    /// Reading or writing failed, for example with `TimedOut`, after this many
    /// replies had come back and lines had been sent.
    Io {
        error: io::Error,
        replies: usize,
        sent: usize,
    },
    /// The device closed the connection.
    Closed,
    /// This line (counted from 1) does not fit into the buffer even when it is empty.
    LineTooLong {
        line: usize,
        len: usize,
        limit: usize,
    },
}

impl fmt::Display for StreamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StreamError::Device { line, reply } => write!(f, "line {line}: {reply}"),
            StreamError::Io {
                error,
                replies,
                sent,
            } => write!(
                f,
                "serial line failed after {replies} replies, {sent} lines sent: {error}"
            ),
            StreamError::Closed => write!(f, "the device closed the connection"),
            StreamError::LineTooLong { line, len, limit } => {
                write!(f, "line {line} has {len} bytes, the buffer holds {limit}")
            }
        }
    }
}

impl std::error::Error for StreamError {}

/// Is this line (already trimmed) the reply `ok`?
///
/// grbl-sim prints the `\r` and the `\n` of a reply separately, so a debug line from
/// its other thread can land between them and leave `ok\r4125, 0, 0, ...`.
pub fn is_ok(line: &str) -> bool {
    line == "ok" || line.starts_with("ok\r")
}

/// Why the machine is not ready for a job.
#[derive(Debug)]
pub enum PrepareError {
    /// The machine is in alarm and would refuse all G-code with `error:9`. This is the
    /// status line. Unlocking (`$X`) skips the machine's own lock, so it takes `unlock`.
    Alarm(String),
    /// The machine is in the door state and ignores every line. Only a soft reset gets
    /// it out of it, which takes `unlock` as well. This is the status line.
    Door(String),
    /// The machine is busy or in another state. This is the status line.
    NotIdle(String),
    /// The expected answer to this step did not come. `received` is what the machine
    /// sent instead, if anything.
    NoAnswer {
        step: &'static str,
        received: String,
        error: io::Error,
    },
    /// Writing to the port failed.
    Io(io::Error),
}

impl fmt::Display for PrepareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PrepareError::Alarm(status) => write!(
                f,
                "the machine is in alarm ({status}) and would refuse the job with error:9"
            ),
            PrepareError::Door(status) => write!(
                f,
                "the machine is in the door state ({status}) and ignores every command"
            ),
            PrepareError::NotIdle(status) => write!(f, "the machine is not idle ({status})"),
            PrepareError::NoAnswer {
                step,
                received,
                error,
            } => write!(
                f,
                "no answer to the {step} ({error}), received instead: {received:?}"
            ),
            PrepareError::Io(e) => write!(f, "the port failed: {e}"),
        }
    }
}

impl std::error::Error for PrepareError {}

impl From<io::Error> for PrepareError {
    fn from(e: io::Error) -> Self {
        PrepareError::Io(e)
    }
}

/// How long `prepare` waits for one answer in total, however many bytes arrive meanwhile.
const ANSWER_TIME: Duration = Duration::from_secs(10);

/// Reads until the text read so far contains `needle`, or gives up and says what came.
fn wait_for<P: Read>(
    port: &mut P,
    needle: &str,
    step: &'static str,
) -> Result<String, PrepareError> {
    let started = Instant::now();
    let mut seen = String::new();
    let mut byte = [0u8];
    while !seen.contains(needle) {
        let result = if started.elapsed() > ANSWER_TIME {
            Err(ErrorKind::TimedOut.into())
        } else {
            port.read_exact(&mut byte)
        };
        if let Err(error) = result {
            return Err(PrepareError::NoAnswer {
                step,
                received: seen,
                error,
            });
        }
        seen.push(byte[0] as char);
    }
    Ok(seen)
}

/// Asks for the status. `?` is answered in every state, even when lines are ignored.
fn ask_status<P: Read + Write>(port: &mut P) -> Result<String, PrepareError> {
    port.write_all(b"?")?;
    Ok(wait_for(port, ">", "status request")?.trim().to_string())
}

/// Checks that the machine is idle and returns its status line.
///
/// A machine in alarm or in the door state refuses the job, so it is left alone unless
/// `unlock` is set. Then an alarm is cleared with `$X`, and the door state, which
/// ignores every line, with a soft reset (what a Stop button sends). Both skip a lock
/// of the machine, so the caller must have been told to do so.
pub fn prepare<P: Read + Write>(port: &mut P, unlock: bool) -> Result<String, PrepareError> {
    let mut status = ask_status(port)?;
    // The laser goes alarm, door, idle. A few rounds are enough, then give up.
    for _ in 0..3 {
        let alarm = status.contains("<Alarm");
        let door = status.contains("<Door");
        if !alarm && !door {
            break;
        }
        if !unlock {
            return Err(if alarm {
                PrepareError::Alarm(status)
            } else {
                PrepareError::Door(status)
            });
        }
        if alarm {
            port.write_all(b"$X\n")?;
            wait_for(port, "ok", "unlock")?;
        } else {
            port.write_all(&[0x18])?;
            wait_for(port, "Grbl", "soft reset")?;
        }
        status = ask_status(port)?;
    }
    if status.contains("<Idle") {
        Ok(status)
    } else {
        Err(PrepareError::NotIdle(status))
    }
}

/// Accumulates how long the device had how many bytes waiting.
struct Tally {
    last: Instant,
    byte_seconds: f64,
}

impl Tally {
    /// Call before `in_flight` changes, with its value until now.
    fn tick(&mut self, in_flight: usize) {
        let now = Instant::now();
        let dt = now - self.last;
        self.byte_seconds += in_flight as f64 * dt.as_secs_f64();
        self.last = now;
    }
}

/// Feed hold, then soft reset, which also switches the laser off. Without it an
/// error would leave the rest of the job to the machine.
fn abort<P: Write>(port: &mut P, error: StreamError) -> StreamError {
    let _ = port.write_all(b"!");
    let _ = port.write_all(&[0x18]);
    let _ = port.flush();
    error
}

/// Sends all `lines` and waits for every reply.
///
/// Algorithm: send as many lines as the window allows in one write, read what the
/// device answers, and free the bytes of each line when its `ok` arrives. The first
/// `error:N`, I/O error or timeout stops the run and aborts the machine.
pub fn stream<P: Read + Write>(
    port: &mut P,
    lines: &[String],
    window: Window,
) -> Result<Report, StreamError> {
    if let Window::Counting(limit) = window
        && let Some(i) = lines.iter().position(|l| l.len() + 1 > limit)
    {
        return Err(StreamError::LineTooLong {
            line: i + 1,
            len: lines[i].len() + 1,
            limit,
        });
    }

    let started = Instant::now();
    let mut tally = Tally {
        last: started,
        byte_seconds: 0.0,
    };
    // Sizes of the lines the device has not answered yet, oldest first.
    let mut in_flight: VecDeque<usize> = VecDeque::new();
    let mut used = 0;
    let mut next = 0;
    let mut oks = 0;
    let mut max_in_flight = 0;
    let mut partial: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 256];

    while oks < lines.len() {
        tally.tick(used);
        while next < lines.len() {
            let len = lines[next].len() + 1;
            let fits = match window {
                Window::Counting(limit) => used + len <= limit,
                Window::Synchronous => in_flight.is_empty(),
            };
            if !fits {
                break;
            }
            used += len;
            in_flight.push_back(len);
            max_in_flight = max_in_flight.max(used);
            next += 1;
            // One write per line, as a terminal would send it.
            if let Err(e) = port.write_all(format!("{}\n", lines[next - 1]).as_bytes()) {
                let error = StreamError::Io {
                    error: e,
                    replies: oks,
                    sent: next,
                };
                return Err(abort(port, error));
            }
        }

        let n = match port.read(&mut chunk) {
            Ok(0) => return Err(StreamError::Closed),
            Ok(n) => n,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => {
                let error = StreamError::Io {
                    error: e,
                    replies: oks,
                    sent: next,
                };
                return Err(abort(port, error));
            }
        };
        tally.tick(used);
        partial.extend_from_slice(&chunk[..n]);
        while let Some(end) = partial.iter().position(|&b| b == b'\n') {
            let raw: Vec<u8> = partial.drain(..=end).collect();
            let text = String::from_utf8_lossy(&raw);
            let text = text.trim();
            if is_ok(text) {
                if let Some(len) = in_flight.pop_front() {
                    used -= len;
                    oks += 1;
                }
            } else if text.starts_with("error") {
                let error = StreamError::Device {
                    line: oks + 1,
                    reply: text.to_string(),
                };
                return Err(abort(port, error));
            }
            // Anything else (status reports, simulator debug output) is not a reply.
        }
    }

    tally.tick(used);
    let elapsed = started.elapsed();
    Ok(Report {
        lines: lines.len(),
        oks,
        elapsed,
        max_in_flight,
        mean_in_flight: tally.byte_seconds / elapsed.as_secs_f64().max(f64::EPSILON),
    })
}

/// Width of one scan line in mm.
const SCAN_WIDTH_MM: f64 = 20.0;
/// Distance between two scan lines in mm.
const ROW_STEP_MM: f64 = 0.1;

/// Builds a serpentine of `moves` short `G1` moves, like an engraved image.
///
/// It is relative motion (`G91`) from wherever the head stands, 20 mm wide, rows
/// 0.1 mm apart, so 20,000 moves of 0.5 mm are about 50 mm tall. `feed` is in
/// mm/min and `power` is the `S` value, 0 keeps the laser dark.
pub fn raster_job(moves: usize, segment_mm: f64, feed: u32, power: u32) -> Vec<String> {
    let per_row = ((SCAN_WIDTH_MM / segment_mm).round() as usize).max(1);
    let mut lines = vec!["G21".to_string(), "G91".to_string(), format!("M4 S{power}")];
    for i in 0..moves {
        let row = i / (per_row + 1);
        let column = i % (per_row + 1);
        if column == per_row {
            lines.push(format!("G1 Y{ROW_STEP_MM}"));
        } else {
            let x = if row.is_multiple_of(2) {
                segment_mm
            } else {
                -segment_mm
            };
            // The feed rate is modal, so it is sent once.
            if i == 0 {
                lines.push(format!("G1 X{x} F{feed}"));
            } else {
                lines.push(format!("G1 X{x}"));
            }
        }
    }
    lines.push("M5".to_string());
    lines.push("G90".to_string());
    lines
}
