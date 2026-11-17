use machine::fake::{FakeGrbl, FakePort, FakeStats, Faults, Profile};
use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::time::{Duration, Instant};

/// A line-oriented view of the fake port with a read timeout, so a broken
/// test fails instead of hanging CI.
struct Conn {
    port: FakePort,
}

impl Conn {
    fn new(port: FakePort) -> Self {
        let mut port = port;
        port.set_read_timeout(Some(Duration::from_secs(10)));
        Conn { port }
    }

    fn send(&mut self, text: &str) {
        self.port.write_all(text.as_bytes()).unwrap();
    }

    /// Next non-empty line, or `None` when the device closed the connection.
    fn line(&mut self) -> Option<String> {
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
    fn until_ok(&mut self) -> Vec<String> {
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
}

fn connect(profile: Profile, faults: Faults) -> (Conn, FakeStats) {
    let (port, stats) = FakeGrbl::spawn(profile, faults);
    let mut conn = Conn::new(port);
    let banner = conn.line().unwrap();
    assert!(banner.starts_with("Grbl "), "unexpected banner {banner}");
    (conn, stats)
}

fn gcode(n: usize) -> Vec<String> {
    (0..n)
        .map(|i| format!("G1 X{}.{} Y{} F1000", i % 100, i % 10, i % 77))
        .collect()
}

/// Character-counting streaming: send a line only when it fits into the
/// space left in the device buffer, and free that space on every reply.
fn stream_counting(conn: &mut Conn, lines: &[String], rx_buffer: usize) -> Vec<String> {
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
        let reply = conn.line().expect("connection closed while streaming");
        used -= in_flight.pop_front().expect("reply without a sent line");
        replies.push(reply);
    }
    replies
}

fn slow() -> Faults {
    Faults {
        line_time: Duration::from_micros(300),
        ..Faults::default()
    }
}

#[test]
fn laser_reports_its_version_and_settings() {
    let (mut conn, _) = connect(Profile::laser(), Faults::default());

    conn.send("$I\n");
    let info = conn.until_ok();
    assert!(info.contains(&"[VER:1.5C.20220217:]".to_string()));

    conn.send("$$\n");
    let settings = conn.until_ok();
    assert!(settings.contains(&"$30=1000.000".to_string()));
    assert!(settings.contains(&"$32=1".to_string()));
}

#[test]
fn mill_reports_its_version_and_buffer_size() {
    let (mut conn, _) = connect(Profile::mill(), Faults::default());

    conn.send("$I\n");
    let info = conn.until_ok();
    assert!(info.contains(&"[VER:1.1h,20250811:]".to_string()));
    assert!(info.contains(&"[OPT:VMPH,63,511]".to_string()));
    assert_eq!(Profile::mill().rx_buffer, 511);

    conn.send("$$\n");
    let settings = conn.until_ok();
    assert!(settings.contains(&"$132=100.000".to_string()));
}

#[test]
fn status_is_answered_while_the_buffer_is_busy_and_reset_prints_the_banner() {
    let faults = Faults {
        line_time: Duration::from_millis(200),
        ..Faults::default()
    };
    let (mut conn, _) = connect(Profile::laser(), faults);

    conn.send("G1 X1 F100\nG1 X2 F100\n");
    conn.send("?");
    let status = conn.line().unwrap();
    assert!(status.starts_with("<Run|"), "got {status}");

    conn.send("\u{18}");
    let banner = conn.line().unwrap();
    assert!(banner.starts_with("Grbl "), "got {banner}");
}

#[test]
fn counting_streamer_fills_the_buffer_without_overflow() {
    for profile in [Profile::laser(), Profile::mill()] {
        let rx_buffer = profile.rx_buffer;
        let (mut conn, stats) = connect(profile, slow());
        let lines = gcode(2000);

        let replies = stream_counting(&mut conn, &lines, rx_buffer);

        assert!(replies.iter().all(|r| r == "ok"));
        let stats = stats.snapshot();
        assert_eq!(stats.lines, 2000);
        assert!(!stats.overflowed);
        assert!(
            stats.peak_rx * 10 >= rx_buffer * 8,
            "peak use {} of {}",
            stats.peak_rx,
            rx_buffer
        );
    }
}

#[test]
fn streamer_that_ignores_the_buffer_overflows_it() {
    let (mut conn, stats) = connect(Profile::laser(), slow());
    let lines = gcode(500);

    for line in &lines {
        conn.send(&format!("{line}\n"));
    }
    for _ in &lines {
        assert!(conn.line().is_some());
    }

    assert!(stats.snapshot().overflowed);
}

#[test]
fn error_is_sent_on_exactly_the_chosen_line() {
    let faults = Faults {
        error_on_line: Some((3, 9)),
        ..Faults::default()
    };
    let (mut conn, _) = connect(Profile::laser(), faults);

    let mut replies = Vec::new();
    for line in gcode(4) {
        conn.send(&format!("{line}\n"));
        replies.push(conn.line().unwrap());
    }

    assert_eq!(replies, ["ok", "ok", "error:9", "ok"]);
}

#[test]
fn connection_drops_after_the_chosen_number_of_lines() {
    let faults = Faults {
        drop_after_lines: Some(2),
        ..Faults::default()
    };
    let (mut conn, _) = connect(Profile::laser(), faults);

    for line in gcode(3) {
        conn.send(&format!("{line}\n"));
    }

    assert_eq!(conn.line().unwrap(), "ok");
    assert_eq!(conn.line().unwrap(), "ok");
    assert_eq!(conn.line(), None);

    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match conn.port.write_all(b"G0 X0\n") {
            Err(e) => {
                assert_eq!(e.kind(), ErrorKind::BrokenPipe);
                break;
            }
            Ok(()) => assert!(Instant::now() < deadline, "writes never failed"),
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn replies_can_be_slowed_down() {
    let faults = Faults {
        reply_delay: Duration::from_millis(80),
        ..Faults::default()
    };
    let (mut conn, _) = connect(Profile::laser(), faults);

    let started = Instant::now();
    conn.send("G0 X1\n");
    assert_eq!(conn.line().unwrap(), "ok");

    assert!(started.elapsed() >= Duration::from_millis(80));
}
