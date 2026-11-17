//! Fake GRBL device for tests that must run without a machine.
//!
//! The device runs in its own thread and is reached through [`FakePort`], which
//! behaves like a serial port (`Read + Write`). It answers like the real laser
//! and mill, keeps count of its receive buffer like GRBL does, and can fail on
//! purpose. G-code itself is not parsed.

use std::collections::VecDeque;
use std::io::{self, ErrorKind, Read, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// How a concrete machine answers. `info` and `settings` are the exact reply
/// lines of `$I` and `$$` as captured in `docs/machines/`.
#[derive(Debug, Clone)]
pub struct Profile {
    pub banner: &'static str,
    pub info: &'static str,
    pub settings: &'static str,
    /// Size of the serial receive buffer in bytes.
    pub rx_buffer: usize,
}

impl Profile {
    /// Grbl_ESP32 laser.
    // The banner was confirmed on the real laser (probe of 2026-11-17). Still an
    // assumption: the buffer size (Grbl_ESP32 does not report it, so the careful
    // classic value is used).
    pub fn laser() -> Self {
        Profile {
            banner: "Grbl 1.5C ['$' for help]",
            info: include_str!("fake/laser_info.txt"),
            settings: include_str!("fake/laser_settings.txt"),
            rx_buffer: 128,
        }
    }

    /// Two Trees TTC450 Ultra, GRBL 1.1h vendor build.
    // Assumptions, to be checked on the real machine: the banner text, and that
    // `$$` prints plain `$N=value` lines (the capture came from Universal G-code
    // Sender, which may have added the descriptions). The buffer size is the last
    // number of `[OPT:VMPH,63,511]`.
    pub fn mill() -> Self {
        Profile {
            banner: "Grbl 1.1h ['$' for help]",
            info: include_str!("fake/mill_info.txt"),
            settings: include_str!("fake/mill_settings.txt"),
            rx_buffer: 511,
        }
    }
}

/// Ways to make the device misbehave. `Default` is a healthy device.
#[derive(Debug, Clone, Default)]
pub struct Faults {
    /// Answer line number `n` (counted from 1) with `error:code`.
    pub error_on_line: Option<(usize, u8)>,
    /// Close the connection after this many replies have been sent.
    pub drop_after_lines: Option<usize>,
    /// Extra delay before each reply is sent.
    pub reply_delay: Duration,
    /// Start locked, as GRBL does after a reset when homing is enabled (`$22=1`): G-code
    /// is refused with `error:9` and the status is `Alarm` until `$X` unlocks it.
    pub alarm: bool,
    /// Start in the door state: every line is ignored without a reply, only `?` and the
    /// soft reset get through, and the reset leaves the machine idle.
    pub door: bool,
    /// Like the real laser: `$X` ends in the door state. Together with `alarm` the
    /// machine goes alarm, `$X`, door, soft reset, idle.
    pub door_on_unlock: bool,
    /// Time the planner needs per G-code line. The receive buffer drains at this pace.
    pub line_time: Duration,
}

/// What the device has seen so far.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    /// Lines received.
    pub lines: usize,
    /// Most bytes ever waiting in the receive buffer at once.
    pub peak_rx: usize,
    /// More bytes arrived than the buffer holds. A real GRBL would silently lose them.
    pub overflowed: bool,
}

#[derive(Clone)]
pub struct FakeStats(Arc<Mutex<Stats>>);

impl FakeStats {
    pub fn snapshot(&self) -> Stats {
        *self.0.lock().unwrap()
    }
}

/// The host end of the fake serial line.
///
/// Reading returns 0 (end of file) once the device has closed the connection;
/// writing then fails with `BrokenPipe`.
pub struct FakePort {
    tx: Sender<Vec<u8>>,
    rx: Receiver<Vec<u8>>,
    pending: Vec<u8>,
    pos: usize,
    timeout: Option<Duration>,
}

impl FakePort {
    /// Make reads fail with `TimedOut` instead of waiting forever.
    pub fn set_read_timeout(&mut self, timeout: Option<Duration>) {
        self.timeout = timeout;
    }
}

impl Read for FakePort {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos == self.pending.len() {
            let chunk = match self.timeout {
                Some(t) => match self.rx.recv_timeout(t) {
                    Ok(chunk) => chunk,
                    Err(RecvTimeoutError::Timeout) => return Err(ErrorKind::TimedOut.into()),
                    Err(RecvTimeoutError::Disconnected) => return Ok(0),
                },
                None => match self.rx.recv() {
                    Ok(chunk) => chunk,
                    Err(_) => return Ok(0),
                },
            };
            self.pending = chunk;
            self.pos = 0;
        }
        let n = buf.len().min(self.pending.len() - self.pos);
        buf[..n].copy_from_slice(&self.pending[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

impl Write for FakePort {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.tx
            .send(buf.to_vec())
            .map_err(|_| io::Error::from(ErrorKind::BrokenPipe))?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub struct FakeGrbl;

impl FakeGrbl {
    /// Starts a device and returns the port to talk to it. The device stops when
    /// the port is dropped.
    pub fn spawn(profile: Profile, faults: Faults) -> (FakePort, FakeStats) {
        let (host_tx, device_rx) = mpsc::channel();
        let (device_tx, host_rx) = mpsc::channel();
        let stats = Arc::new(Mutex::new(Stats::default()));
        let locked = faults.alarm;
        let door = faults.door;
        let device = Device {
            profile,
            faults,
            stats: Arc::clone(&stats),
            tx: device_tx,
            line: Vec::new(),
            line_len: 0,
            rx_used: 0,
            queue: VecDeque::new(),
            last_ready: Instant::now(),
            replies: VecDeque::new(),
            received: 0,
            answered: 0,
            locked,
            door,
        };
        thread::spawn(move || device.run(device_rx));
        let port = FakePort {
            tx: host_tx,
            rx: host_rx,
            pending: Vec::new(),
            pos: 0,
            timeout: None,
        };
        (port, FakeStats(stats))
    }
}

/// A line in the receive buffer that waits for the planner.
struct Queued {
    /// Bytes the line occupies in the receive buffer, with the newline.
    len: usize,
    /// When the planner is done with it and frees the bytes.
    ready: Instant,
    reply: Vec<u8>,
}

struct Device {
    profile: Profile,
    faults: Faults,
    stats: Arc<Mutex<Stats>>,
    tx: Sender<Vec<u8>>,
    /// The line being received.
    line: Vec<u8>,
    line_len: usize,
    /// Bytes currently in the receive buffer.
    rx_used: usize,
    queue: VecDeque<Queued>,
    last_ready: Instant,
    /// Replies waiting for their (delayed) send time.
    replies: VecDeque<(Instant, Vec<u8>)>,
    received: usize,
    answered: usize,
    /// In alarm: G-code is refused until `$X`.
    locked: bool,
    /// In the door state: lines are ignored until a soft reset.
    door: bool,
}

impl Device {
    /// Algorithm: bytes arrive and fill the receive buffer; each line is handed to
    /// the planner one after another, which frees its bytes and produces the
    /// reply after `reply_delay`. The real-time bytes `?` and soft reset (0x18) bypass all of it; feed hold comes with the driver.
    fn run(mut self, rx: Receiver<Vec<u8>>) {
        if !self.send_banner() {
            return;
        }
        loop {
            let now = Instant::now();
            self.release(now);
            if !self.flush_replies(now) {
                return;
            }
            let release = self.queue.front().map(|q| q.ready);
            let reply = self.replies.front().map(|r| r.0);
            let deadline = match (release, reply) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            let chunk = match deadline {
                Some(d) => match rx.recv_timeout(d.saturating_duration_since(Instant::now())) {
                    Ok(chunk) => chunk,
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => return,
                },
                None => match rx.recv() {
                    Ok(chunk) => chunk,
                    Err(_) => return,
                },
            };
            for byte in chunk {
                if !self.on_byte(byte) {
                    return;
                }
            }
        }
    }

    /// Returns false when the host is gone.
    fn send(&self, bytes: Vec<u8>) -> bool {
        self.tx.send(bytes).is_ok()
    }

    fn send_banner(&self) -> bool {
        self.send(format!("\r\n{}\r\n", self.profile.banner).into_bytes())
    }

    fn on_byte(&mut self, byte: u8) -> bool {
        match byte {
            b'?' => self.send(self.status().into_bytes()),
            0x18 => {
                self.line.clear();
                self.line_len = 0;
                self.rx_used = 0;
                self.queue.clear();
                self.replies.clear();
                self.door = false;
                self.locked = self.faults.alarm && !self.faults.door_on_unlock;
                self.send_banner()
            }
            _ => {
                self.on_data(byte);
                true
            }
        }
    }

    fn status(&self) -> String {
        let state = if self.door {
            "Door:0"
        } else if self.locked {
            "Alarm"
        } else if self.queue.is_empty() {
            "Idle"
        } else {
            "Run"
        };
        format!("<{state}|MPos:0.000,0.000,0.000|FS:0,0>\r\n")
    }

    /// A byte that goes into the receive buffer.
    fn on_data(&mut self, byte: u8) {
        if self.door {
            return;
        }
        self.rx_used += 1;
        self.line_len += 1;
        {
            let mut stats = self.stats.lock().unwrap();
            stats.peak_rx = stats.peak_rx.max(self.rx_used);
            if self.rx_used > self.profile.rx_buffer {
                stats.overflowed = true;
            }
        }
        if byte == b'\n' {
            self.on_line();
        } else {
            self.line.push(byte);
        }
    }

    fn on_line(&mut self) {
        self.received += 1;
        self.stats.lock().unwrap().lines = self.received;
        let text = String::from_utf8_lossy(&self.line).trim().to_string();
        let reply = match (self.faults.error_on_line, text.as_str()) {
            (Some((n, code)), _) if n == self.received => format!("error:{code}\r\n"),
            (_, "$I") => Self::with_ok(self.profile.info),
            (_, "$$") => Self::with_ok(self.profile.settings),
            (_, "$X") => {
                self.locked = false;
                self.door = self.faults.door_on_unlock;
                "[MSG:Caution: Unlocked]\r\nok\r\n".to_string()
            }
            (_, t) if self.locked && !t.is_empty() && !t.starts_with('$') => {
                "error:9\r\n".to_string()
            }
            _ => "ok\r\n".to_string(),
        };
        // System commands are answered without the planner, but still in order.
        let cost = if text.starts_with('$') {
            Duration::ZERO
        } else {
            self.faults.line_time
        };
        let ready = self.last_ready.max(Instant::now()) + cost;
        self.last_ready = ready;
        self.queue.push_back(Queued {
            len: self.line_len,
            ready,
            reply: reply.into_bytes(),
        });
        self.line.clear();
        self.line_len = 0;
    }

    fn with_ok(lines: &str) -> String {
        let mut out: String = lines.lines().map(|l| format!("{l}\r\n")).collect();
        out.push_str("ok\r\n");
        out
    }

    /// Lines the planner has finished free their bytes and schedule their reply.
    fn release(&mut self, now: Instant) {
        while self.queue.front().is_some_and(|q| q.ready <= now) {
            let done = self.queue.pop_front().unwrap();
            self.rx_used = self.rx_used.saturating_sub(done.len);
            self.replies
                .push_back((done.ready + self.faults.reply_delay, done.reply));
        }
    }

    /// Sends due replies. Returns false when the connection must close.
    fn flush_replies(&mut self, now: Instant) -> bool {
        while self.replies.front().is_some_and(|r| r.0 <= now) {
            let (_, reply) = self.replies.pop_front().unwrap();
            if !self.send(reply) {
                return false;
            }
            self.answered += 1;
            if self.faults.drop_after_lines == Some(self.answered) {
                return false;
            }
        }
        true
    }
}
