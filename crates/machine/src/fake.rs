//! Fake GRBL device for tests that must run without a machine.
//!
//! The device runs in its own thread and is reached through [`FakePort`], which
//! behaves like a serial port (`Read + Write`). It answers like the real laser
//! and mill, keeps count of its receive buffer like GRBL does, and can fail on
//! purpose. G-code is not parsed, except for what [`Motion`] needs to know where the head is and
//! what it cuts, and a probe (`G38.2`), whose plate is [`PLATE_BELOW`] under the tool.

pub mod picture;
pub mod plotter;

use picture::{Stroke, Work};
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
    /// The number of axes in a status report: the mill reports a fourth (`$103` and on), at 0.
    pub axes: usize,
    /// Whether `WCO:` in a status report follows the work zero. The mill always says 0 there,
    /// and tells its zero only to `$#`.
    pub wco: bool,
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
            axes: 3,
            wco: true,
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
            axes: 4,
            wco: false,
        }
    }
}

/// How far under the tool the plate of the probe lies when a probe starts.
pub const PLATE_BELOW: f64 = 10.0;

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
    /// Go completely silent after this many lines (counted from 1; 0 is silent from the start): no reply to anything, not
    /// even to `?`, while the connection stays open, as a machine that hangs does.
    pub mute_after_lines: Option<usize>,
    /// Time the planner needs per G-code line. The receive buffer drains at this pace. Homing
    /// (`$H`) takes this long too.
    pub line_time: Duration,
    /// Take as long over every move as a real machine at its feed, and wait at `G4`.
    pub real_time: bool,
    /// Homing finds no switch, as on a machine that has none: `$H` ends with `ALARM:9` and the
    /// machine is locked.
    pub home_fails: bool,
    /// Answer line number `n` (counted from 1) with `ALARM:code` and lock the machine, as a limit
    /// switch that is hit does.
    pub alarm_on_line: Option<(usize, u8)>,
    /// The probe touches nothing, as when its clip is not on the tool: `G38.2` ends with
    /// `ALARM:5` and the machine is locked.
    pub probe_misses: bool,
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
    /// Soft resets (0x18), feed holds (`!`) and resumes (`~`) received.
    pub resets: usize,
    pub feed_holds: usize,
    pub resumes: usize,
    /// The air blows.
    pub air: bool,
}

#[derive(Clone)]
pub struct FakeStats {
    stats: Arc<Mutex<Stats>>,
    /// What the machine has done on its table.
    pub work: Work,
}

impl FakeStats {
    pub fn snapshot(&self) -> Stats {
        *self.stats.lock().unwrap()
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
        let muted = faults.mute_after_lines == Some(0);
        let (host_tx, device_rx) = mpsc::channel();
        let (device_tx, host_rx) = mpsc::channel();
        let stats = Arc::new(Mutex::new(Stats::default()));
        let work = Work::default();
        let locked = faults.alarm;
        let door = faults.door;
        let device = Device {
            profile,
            faults,
            stats: Arc::clone(&stats),
            work: work.clone(),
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
            alarmed: false,
            door,
            held: false,
            held_since: None,
            // After no line at all: silent from the start, like the wrong port.
            muted,
            motion: Motion::default(),
            planned: Motion::default(),
            adjusted: [100, 100],
            reports: 0,
        };
        thread::spawn(move || device.run(device_rx));
        let port = FakePort {
            tx: host_tx,
            rx: host_rx,
            pending: Vec::new(),
            pos: 0,
            timeout: None,
        };
        (port, FakeStats { stats, work })
    }
}

/// A jog: `$J=G91 G21 X10 F1000`.
fn is_jog(line: &str) -> bool {
    line.starts_with("$J=")
}

/// The speed of `G0`, in mm/min.
const RAPID: f64 = 5000.0;

/// Where the head is and what the lines so far have set.
#[derive(Clone, Default)]
struct Motion {
    /// In the coordinates of the machine.
    position: [f64; 3],
    /// Where the work zero is, in the same coordinates.
    offset: [f64; 3],
    relative: bool,
    /// `G1` and not `G0`.
    feeding: bool,
    /// The laser or the spindle is on.
    on: bool,
    power: f64,
    feed: f64,
    /// The air blows.
    air: bool,
}

impl Motion {
    /// Carries a line out and says how long that takes. `G90` and `G91` say whether the `X`, `Y`
    /// and `Z` of moves are from the work zero or from where the head is; in a jog (`$J=`) they hold for that
    /// line only, and so does its feed. `G10 L20` moves no head: it puts the work zero so that the head is at the
    /// place given.
    fn apply(&mut self, line: &str) -> Duration {
        let jog = is_jog(line);
        let words: Vec<&str> = line.trim_start_matches("$J=").split_whitespace().collect();
        let set_zero = words.contains(&"G10");
        let before = self.clone();
        let mut dwell = 0.0;
        for word in &words {
            match *word {
                "G0" => self.feeding = false,
                "G1" => self.feeding = true,
                "G90" => self.relative = false,
                "G91" => self.relative = true,
                "M3" | "M4" => self.on = true,
                "M5" => self.on = false,
                "M8" => self.air = true,
                "M9" => self.air = false,
                _ => {}
            }
        }
        for word in &words {
            let Some(value) = word.get(1..).and_then(|v| v.parse::<f64>().ok()) else {
                continue;
            };
            let axis = match word.as_bytes()[0] {
                b'X' => 0,
                b'Y' => 1,
                b'Z' => 2,
                b'S' => {
                    self.power = value;
                    continue;
                }
                b'F' => {
                    self.feed = value;
                    continue;
                }
                b'P' if words[0] == "G4" => {
                    dwell = value;
                    continue;
                }
                _ => continue,
            };
            let (position, offset) = (&mut self.position[axis], &mut self.offset[axis]);
            if set_zero {
                *offset = *position - value;
            } else if self.relative {
                *position += value;
            } else {
                *position = *offset + value;
            }
        }
        let speed = if (jog || self.feeding) && self.feed > 0.0 {
            self.feed
        } else {
            RAPID
        };
        if jog {
            self.relative = before.relative;
            self.feed = before.feed;
        }
        let way = (0..3)
            .map(|axis| (self.position[axis] - before.position[axis]).powi(2))
            .sum::<f64>()
            .sqrt();
        Duration::from_secs_f64(dwell + way / speed * 60.0)
    }

    /// Whether this line, which was just carried out, goes at the feed of the job.
    fn feeds(&self, line: &str) -> bool {
        self.feeding && !is_jog(line) && !line.starts_with("G4")
    }

    /// The power with which the last move cut: 0 in the air, which for a mill is above its zero of Z.
    fn cutting(&self) -> f64 {
        if self.feeding && self.on && self.position[2] <= self.offset[2] {
            self.power
        } else {
            0.0
        }
    }
}

/// A line in the receive buffer that waits for the planner.
struct Queued {
    /// Bytes the line occupies in the receive buffer, with the newline.
    len: usize,
    /// When the planner is done with it and frees the bytes.
    ready: Instant,
    reply: Vec<u8>,
    /// The line, to add up its move when it is carried out.
    text: String,
}

struct Device {
    profile: Profile,
    faults: Faults,
    stats: Arc<Mutex<Stats>>,
    work: Work,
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
    /// The alarm is one that the machine went into while it ran, which a reset does not clear.
    alarmed: bool,
    /// In the door state: lines are ignored until a soft reset.
    door: bool,
    /// In feed hold: the planner stands until `~`.
    held: bool,
    /// When the hold began, to keep the time that was left of every queued line.
    held_since: Option<Instant>,
    /// Silent for good, see `Faults::mute_after_lines`.
    muted: bool,
    /// After the lines that have been carried out.
    motion: Motion,
    /// After those that wait too, to know how long the next one takes.
    planned: Motion,
    /// The feed and the power in % of what is programmed.
    adjusted: [u8; 2],
    /// The reports since `Ov:` was in one: it comes in every tenth, and after a change.
    reports: usize,
}

impl Device {
    /// Algorithm: bytes arrive and fill the receive buffer; each line is handed to
    /// the planner one after another, which frees its bytes and produces the
    /// reply after `reply_delay`. The real-time bytes `?`, `!`, `~` and the soft reset (0x18) bypass all of it.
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
            let release = if self.held {
                None
            } else {
                self.queue.front().map(|q| q.ready)
            };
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
        if self.muted {
            return true;
        }
        match byte {
            // GRBL answers nothing while it homes.
            b'?' if self.queue.iter().any(|q| q.text == "$H") => true,
            b'?' => {
                let status = self.status();
                self.send(status.into_bytes())
            }
            0x90..=0x94 => self.adjust(0, byte - 0x90),
            0x99..=0x9D => self.adjust(1, byte - 0x99),
            b'!' => {
                if !self.held {
                    self.held = true;
                    self.held_since = Some(Instant::now());
                }
                self.stats.lock().unwrap().feed_holds += 1;
                true
            }
            b'~' => {
                self.resume();
                self.stats.lock().unwrap().resumes += 1;
                true
            }
            // Jog cancel: the jogs that wait are dropped, where the head is, and answered.
            0x85 => {
                let now = Instant::now();
                self.motion.position = self.head();
                let (jogs, rest): (Vec<Queued>, Vec<Queued>) =
                    self.queue.drain(..).partition(|q| is_jog(&q.text));
                for jog in jogs {
                    self.rx_used = self.rx_used.saturating_sub(jog.len);
                    self.replies.push_back((now, jog.reply));
                }
                if rest.is_empty() {
                    self.last_ready = now;
                }
                self.queue = rest.into();
                true
            }
            0x18 => {
                {
                    let mut stats = self.stats.lock().unwrap();
                    stats.resets += 1;
                    stats.air = false;
                }
                self.motion.position = self.head();
                self.held = false;
                self.held_since = None;
                self.line.clear();
                self.line_len = 0;
                self.rx_used = 0;
                self.queue.clear();
                self.replies.clear();
                self.door = false;
                self.adjusted = [100, 100];
                self.reports = 0;
                self.motion = Motion {
                    position: self.motion.position,
                    offset: self.motion.offset,
                    ..Motion::default()
                };
                // A reset does not clear an alarm that the machine went into: only `$X` or homing do.
                self.locked = self.alarmed || (self.faults.alarm && !self.faults.door_on_unlock);
                self.send_banner()
            }
            _ => {
                self.on_data(byte);
                true
            }
        }
    }

    /// Where the head is now, which in real time may be in the middle of a move.
    fn head(&self) -> [f64; 3] {
        let from = self.motion.position;
        let Some(line) = self.queue.front().filter(|_| self.faults.real_time) else {
            return from;
        };
        let mut after = self.motion.clone();
        let whole = self.cost(&mut after, &line.text).as_secs_f64();
        if whole == 0.0 {
            return from;
        }
        let now = self.held_since.unwrap_or_else(Instant::now);
        let left = line.ready.saturating_duration_since(now).as_secs_f64();
        let part = (1.0 - left / whole).clamp(0.0, 1.0);
        std::array::from_fn(|k| from[k] + (after.position[k] - from[k]) * part)
    }

    /// How long a line takes from where `motion` is, with the feed as it is adjusted now.
    fn cost(&self, motion: &mut Motion, line: &str) -> Duration {
        let programmed = motion.apply(line);
        if motion.feeds(line) {
            programmed.mul_f64(100.0 / f64::from(self.adjusted[0]))
        } else {
            programmed
        }
    }

    /// Changes the feed (0) or the power (1) as GRBL does: back to 100 %, or a step from 10 to 200 %. What the lines
    /// that wait still take changes with the feed. Always true, as for every byte that is taken.
    fn adjust(&mut self, which: usize, step: u8) -> bool {
        let before = self.adjusted[which];
        let by = [0, 10, -10, 1, -1][usize::from(step)];
        self.adjusted[which] = if by == 0 {
            100
        } else {
            before.saturating_add_signed(by).clamp(10, 200)
        };
        self.reports = 0;
        if which == 0 && self.faults.real_time {
            let now = self.held_since.unwrap_or_else(Instant::now);
            let mut motion = self.motion.clone();
            let (mut old, mut new) = (now, now);
            for line in &mut self.queue {
                let takes = line.ready.saturating_duration_since(old);
                old = old.max(line.ready);
                motion.apply(&line.text);
                new += if motion.feeds(&line.text) {
                    takes.mul_f64(f64::from(before) / f64::from(self.adjusted[0]))
                } else {
                    takes
                };
                line.ready = new;
            }
            self.last_ready = new;
        }
        true
    }

    fn status(&mut self) -> String {
        let state = if self.door {
            "Door:0"
        } else if self.locked {
            "Alarm"
        } else if self.held {
            "Hold:0"
        } else if self.queue.is_empty() {
            "Idle"
        } else if self.queue.iter().all(|q| is_jog(&q.text)) {
            "Jog"
        } else {
            "Run"
        };
        let [x, y, z] = self.head();
        let [ox, oy, oz] = if self.profile.wco {
            self.motion.offset
        } else {
            [0.0; 3]
        };
        let a = if self.profile.axes > 3 { ",0.000" } else { "" };
        let adjusted = if self.reports.is_multiple_of(10) {
            format!("|Ov:{},100,{}", self.adjusted[0], self.adjusted[1])
        } else {
            String::new()
        };
        self.reports += 1;
        format!(
            "<{state}|MPos:{x:.3},{y:.3},{z:.3}{a}|FS:0,0|WCO:{ox:.3},{oy:.3},{oz:.3}{a}{adjusted}>\r\n"
        )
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
        if self.faults.mute_after_lines == Some(self.received) {
            self.muted = true;
            self.queue.clear();
            self.replies.clear();
            return;
        }
        let text = String::from_utf8_lossy(&self.line).trim().to_string();
        let alarm = self
            .faults
            .alarm_on_line
            .filter(|(n, _)| *n == self.received)
            .map(|(_, code)| code);
        let reply = match (self.faults.error_on_line, text.as_str()) {
            (Some((n, code)), _) if n == self.received => format!("error:{code}\r\n"),
            _ if alarm.is_some() => {
                self.locked = true;
                self.alarmed = true;
                format!("ALARM:{}\r\n", alarm.unwrap_or(0))
            }
            (_, "$H") if self.faults.home_fails => "ALARM:9\r\n".to_string(),
            (_, t) if t.contains("G38.2") && !self.locked => self.probe(),
            (_, "$I") => Self::with_ok(self.profile.info),
            (_, "$$") => Self::with_ok(self.profile.settings),
            (_, "$#") => {
                let [x, y, z] = self.motion.offset;
                let a = if self.profile.axes > 3 { ",0.000" } else { "" };
                let zero = format!("0.000,0.000,0.000{a}");
                format!("[G54:{x:.3},{y:.3},{z:.3}{a}]\r\n[G92:{zero}]\r\n[TLO:0.000]\r\nok\r\n")
            }
            (_, "$X") => {
                self.locked = false;
                self.alarmed = false;
                self.door = self.faults.door_on_unlock;
                "[MSG:Caution: Unlocked]\r\nok\r\n".to_string()
            }
            (_, t) if self.locked && !t.is_empty() && (!t.starts_with('$') || is_jog(t)) => {
                "error:9\r\n".to_string()
            }
            _ => "ok\r\n".to_string(),
        };
        // System commands are answered without the planner, but still in order. A jog is a move.
        let refused = reply.starts_with("error") || alarm.is_some();
        let cost = if (text.starts_with('$') && !is_jog(&text) && text != "$H") || refused {
            Duration::ZERO
        } else if self.faults.real_time && text != "$H" {
            if self.queue.is_empty() {
                self.planned = self.motion.clone();
            }
            let mut planned = self.planned.clone();
            let cost = self.cost(&mut planned, &text);
            self.planned = planned;
            cost
        } else {
            self.faults.line_time
        };
        let ready = self.last_ready.max(Instant::now()) + cost;
        self.last_ready = ready;
        self.queue.push_back(Queued {
            len: self.line_len,
            ready,
            reply: reply.into_bytes(),
            // What was refused moves nothing, and a probe has moved already.
            text: if refused || text.contains("G38.2") {
                String::new()
            } else {
                text
            },
        });
        self.line.clear();
        self.line_len = 0;
    }

    /// A probe down to the plate: the tool stands on it, and the place of the touch is said in
    /// the coordinates of the machine. With no plate the tool goes all the way and the machine
    /// is locked. The `Z` of the line is not followed, only `F` is ignored as everywhere.
    fn probe(&mut self) -> String {
        if self.faults.probe_misses {
            self.locked = true;
            self.alarmed = true;
            return "ALARM:5\r\n".to_string();
        }
        self.motion.position[2] -= PLATE_BELOW;
        let [x, y, z] = self.motion.position;
        format!("[PRB:{x:.3},{y:.3},{z:.3}:1]\r\nok\r\n")
    }

    fn with_ok(lines: &str) -> String {
        let mut out: String = lines.lines().map(|l| format!("{l}\r\n")).collect();
        out.push_str("ok\r\n");
        out
    }

    /// Lines the planner has finished free their bytes and schedule their reply.
    fn release(&mut self, now: Instant) {
        while !self.held && self.queue.front().is_some_and(|q| q.ready <= now) {
            let done = self.queue.pop_front().unwrap();
            self.carry_out(&done.text);
            self.rx_used = self.rx_used.saturating_sub(done.len);
            self.replies
                .push_back((done.ready + self.faults.reply_delay, done.reply));
        }
    }

    fn carry_out(&mut self, line: &str) {
        if line == "$H" {
            // Homing ends at the zero of the machine and clears a lock, or finds no switch.
            self.locked = self.faults.home_fails;
            self.alarmed = self.faults.home_fails;
            if !self.faults.home_fails {
                self.motion.position = [0.0; 3];
            }
            return;
        }
        let [x, y, _] = self.motion.position;
        self.motion.apply(line);
        self.stats.lock().unwrap().air = self.motion.air;
        let [to_x, to_y, _] = self.motion.position;
        self.work.push(Stroke {
            from: (x, y),
            to: (to_x, to_y),
            power: if is_jog(line) {
                0.0
            } else {
                self.motion.cutting() * f64::from(self.adjusted[1]) / 100.0
            },
        });
    }

    /// Leaves the feed hold. What was left of the time of every queued line stays left.
    fn resume(&mut self) {
        let now = Instant::now();
        if let Some(since) = self.held_since.take() {
            for queued in &mut self.queue {
                queued.ready = now + queued.ready.saturating_duration_since(since);
            }
            self.last_ready = now + self.last_ready.saturating_duration_since(since);
        }
        self.held = false;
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
