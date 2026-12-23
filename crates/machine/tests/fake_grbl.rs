mod common;

use common::Conn;
use machine::fake::{FakeGrbl, FakePort, FakeStats, Faults, Profile};
use machine::stream::{Window, stream};
use std::io::{ErrorKind, Write};
use std::time::{Duration, Instant};

const SAMPLE_JOB: &str = include_str!("data/sample.gcode");

fn connect(profile: Profile, faults: Faults) -> (Conn<FakePort>, FakeStats) {
    let (mut port, stats) = FakeGrbl::spawn(profile, faults);
    // A broken test must fail instead of hanging CI.
    port.set_read_timeout(Some(Duration::from_secs(10)));
    let mut conn = Conn { port };
    let banner = conn.line().unwrap();
    assert!(banner.starts_with("Grbl "), "unexpected banner {banner}");
    (conn, stats)
}

fn gcode(n: usize) -> Vec<String> {
    (0..n)
        .map(|i| format!("G1 X{}.{} Y{} F1000", i % 100, i % 10, i % 77))
        .collect()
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

        let report = stream(&mut conn.port, &lines, Window::Counting(rx_buffer)).unwrap();

        assert_eq!(report.oks, 2000);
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

    // All three lines in one write: the device closes the line after its second reply, and a
    // write of the third line after that would fail, which made this test fail now and then.
    let text: String = gcode(3).iter().map(|line| format!("{line}\n")).collect();
    conn.send(&text);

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

#[test]
fn sample_job_runs_on_both_profiles() {
    let lines: Vec<String> = SAMPLE_JOB.lines().map(String::from).collect();
    for profile in [Profile::laser(), Profile::mill()] {
        let rx_buffer = profile.rx_buffer;
        let (mut conn, stats) = connect(profile, slow());

        let report = stream(&mut conn.port, &lines, Window::Counting(rx_buffer)).unwrap();

        assert_eq!(report.oks, lines.len());
        let stats = stats.snapshot();
        assert_eq!(stats.lines, lines.len());
        assert!(!stats.overflowed);
    }
}

#[test]
fn the_gcode_of_every_sample_of_cam_streams_to_both_profiles() {
    for sample in common::samples() {
        let (lines, _) = common::job_of(&sample, &post::Profile::default(), None);
        for profile in [Profile::laser(), Profile::mill()] {
            let rx_buffer = profile.rx_buffer;
            let (mut conn, stats) = connect(profile, slow());

            let report = stream(&mut conn.port, &lines, Window::Counting(rx_buffer)).unwrap();

            assert_eq!(report.oks, lines.len(), "{}", sample.display());
            assert!(!stats.snapshot().overflowed, "{}", sample.display());
        }
    }
}

/// The answer of the device to `?`.
fn report(conn: &mut Conn<FakePort>) -> String {
    conn.send("?");
    loop {
        let line = conn.line().unwrap();
        if line.starts_with('<') {
            return line;
        }
    }
}

#[test]
fn the_work_zero_is_set_where_the_head_stands_and_absolute_moves_start_from_it() {
    let (mut conn, _) = connect(Profile::laser(), Faults::default());
    for line in ["G91", "G0 X10 Y5"] {
        conn.send(&format!("{line}\n"));
        assert_eq!(conn.reply(), "ok");
    }
    assert!(report(&mut conn).contains("MPos:10.000,5.000,0.000|FS:0,0|WCO:0.000,0.000,0.000"));

    conn.send("G10 L20 P1 X0 Y0\n");
    assert_eq!(conn.reply(), "ok");

    let after = report(&mut conn);
    assert!(
        after.contains("MPos:10.000,5.000,0.000"),
        "the head did not move: {after}"
    );
    assert!(after.contains("WCO:10.000,5.000,0.000"), "{after}");

    for line in ["G90", "G54", "G0 X1 Y2"] {
        conn.send(&format!("{line}\n"));
        assert_eq!(conn.reply(), "ok");
    }
    assert!(report(&mut conn).contains("MPos:11.000,7.000,0.000"));
}

#[test]
fn a_jog_moves_the_head_and_leaves_the_mode_of_the_moves_as_it_was() {
    let (mut conn, _) = connect(Profile::laser(), Faults::default());

    conn.send("$J=G91 G21 X3 Y-4 F1000\n");
    assert_eq!(conn.reply(), "ok");
    conn.send("$J=G91 G21 X0.5 F1000\n");
    assert_eq!(conn.reply(), "ok");

    assert!(report(&mut conn).contains("<Idle|MPos:3.500,-4.000,0.000"));
    // The moves of a program are still absolute.
    conn.send("G0 X1\n");
    assert_eq!(conn.reply(), "ok");
    assert!(report(&mut conn).contains("MPos:1.000,-4.000,0.000"));
}

#[test]
fn a_jog_is_cancelled_and_a_program_is_not() {
    let faults = Faults {
        line_time: Duration::from_millis(200),
        ..Faults::default()
    };
    let (mut conn, _) = connect(Profile::laser(), faults);
    for _ in 0..3 {
        conn.send("$J=G91 G21 X10 F1000\n");
    }
    assert!(report(&mut conn).starts_with("<Jog|"));

    conn.port.write_all(&[0x85]).unwrap();

    for _ in 0..3 {
        assert_eq!(conn.reply(), "ok", "every jog is answered");
    }
    let after = report(&mut conn);
    assert!(after.starts_with("<Idle|"), "{after}");
    assert!(
        !after.contains("MPos:30.000"),
        "the head stopped before the end: {after}"
    );

    // A move of a program goes on through a jog cancel.
    conn.send("G91\nG0 X7\n");
    conn.port.write_all(&[0x85]).unwrap();
    assert_eq!(conn.reply(), "ok");
    assert_eq!(conn.reply(), "ok");
    let x: f64 = after
        .split("MPos:")
        .nth(1)
        .unwrap()
        .split(',')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(report(&mut conn).contains(&format!("MPos:{:.3}", x + 7.0)));
}

#[test]
fn a_locked_machine_refuses_a_jog() {
    let faults = Faults {
        alarm: true,
        ..Faults::default()
    };
    let (mut conn, _) = connect(Profile::laser(), faults);

    conn.send("$J=G91 G21 X3 F1000\n");

    assert_eq!(conn.reply(), "error:9");
    assert!(report(&mut conn).contains("MPos:0.000,0.000"));
}

#[test]
fn homing_zeroes_the_position_and_answers_nothing_until_it_is_done() {
    let faults = Faults {
        line_time: Duration::from_millis(300),
        ..Faults::default()
    };
    let (mut conn, _) = connect(Profile::mill(), faults);
    conn.send("$J=G91 G21 X8 Y3 F1000\n");
    assert_eq!(conn.reply(), "ok");

    let started = Instant::now();
    conn.send("$H\n");
    conn.send("?");

    // The first thing that comes is the `ok` of the homing, and the `?` is lost.
    assert_eq!(conn.line().unwrap(), "ok");
    assert!(started.elapsed() >= Duration::from_millis(300));
    assert!(report(&mut conn).starts_with("<Idle|MPos:0.000,0.000,0.000"));
}

#[test]
fn homing_with_no_switches_is_alarm_9() {
    let faults = Faults {
        home_fails: true,
        ..Faults::default()
    };
    let (mut conn, _) = connect(Profile::laser(), faults);

    conn.send("$H\n");

    assert_eq!(conn.line().unwrap(), "ALARM:9");
    assert!(report(&mut conn).starts_with("<Alarm|"));
    conn.send("G0 X1\n");
    assert_eq!(conn.reply(), "error:9");
}

#[test]
fn what_the_machine_cut_is_kept_apart_from_its_ways_in_the_air() {
    let (mut conn, stats) = connect(Profile::mill(), Faults::default());
    for line in [
        "$J=G91 G21 X5 F1000",
        "G10 L20 P1 X0 Y0 Z0",
        "G90",
        "G0 Z5",
        "M3 S800",
        "G0 X10 Y0",
        "G1 Z-1 F200",
        "G1 X30 F600",
        "G0 Z5",
        "M5",
        "G1 X40",
    ] {
        conn.send(&format!("{line}\n"));
        conn.until_ok();
    }
    let cuts: Vec<_> = stats
        .work
        .strokes()
        .into_iter()
        .filter(|s| s.power > 0.0)
        .collect();
    // In the coordinates of the machine, so 5 mm further than in those of the job.
    assert_eq!(cuts.len(), 1);
    assert_eq!(
        (cuts[0].from, cuts[0].to, cuts[0].power),
        ((15.0, 0.0), (35.0, 0.0), 800.0)
    );
}

#[test]
fn in_real_time_a_move_takes_as_long_as_its_feed_says() {
    let faults = Faults {
        real_time: true,
        ..Faults::default()
    };
    let (mut conn, _) = connect(Profile::laser(), faults);
    let start = Instant::now();
    // 3 mm at 10 mm/s, and as much back.
    for line in ["G1 X3 F600", "X0"] {
        conn.send(&format!("{line}\n"));
        conn.until_ok();
    }
    let taken = start.elapsed();
    assert!(taken >= Duration::from_millis(600), "{taken:?}");
    assert!(taken < Duration::from_secs(3), "{taken:?}");
}

#[test]
fn in_real_time_the_head_is_on_its_way_in_the_middle_of_a_move() {
    let faults = Faults {
        real_time: true,
        ..Faults::default()
    };
    let (mut conn, _) = connect(Profile::laser(), faults);
    // 100 mm at 10 mm/s.
    conn.send("G1 X100 F600\n");
    std::thread::sleep(Duration::from_millis(300));
    let mut x = || -> f64 {
        conn.send("?");
        let status = conn.line().unwrap();
        let at = status.split("MPos:").nth(1).unwrap();
        at.split(',').next().unwrap().parse().unwrap()
    };
    let first = x();
    assert!(first > 1.0 && first < 60.0, "{first}");
    std::thread::sleep(Duration::from_millis(100));
    assert!(x() > first);
}
