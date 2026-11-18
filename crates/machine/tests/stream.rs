use machine::fake::{FakeGrbl, FakePort, FakeStats, Faults, Profile};
use machine::stream::{PrepareError, StreamError, Window, prepare, raster_job, stream};
use std::io::{Cursor, ErrorKind, Read, Write};
use std::time::Duration;

fn spawn(profile: Profile, faults: Faults) -> (FakePort, FakeStats) {
    let (mut port, stats) = FakeGrbl::spawn(profile, faults);
    // A broken test must fail instead of hanging CI.
    port.set_read_timeout(Some(Duration::from_secs(10)));
    (port, stats)
}

fn busy_laser() -> Faults {
    Faults {
        line_time: Duration::from_micros(150),
        ..Faults::default()
    }
}

#[test]
fn counting_keeps_the_buffer_full_without_overflow() {
    let job = raster_job(5000, 0.5, 3000, 0);
    let (mut port, stats) = spawn(Profile::laser(), busy_laser());

    let report = stream(&mut port, &job, Window::Counting(128)).unwrap();

    assert_eq!(report.oks, job.len());
    assert!(report.max_in_flight <= 128);
    assert!(
        report.mean_in_flight >= 0.8 * 128.0,
        "mean in flight {}",
        report.mean_in_flight
    );
    let stats = stats.snapshot();
    assert!(!stats.overflowed);
    assert_eq!(stats.lines, job.len());
}

#[test]
fn synchronous_keeps_one_line_in_flight() {
    let job = raster_job(300, 0.5, 3000, 0);
    let (mut port, _) = spawn(Profile::laser(), Faults::default());

    let report = stream(&mut port, &job, Window::Synchronous).unwrap();

    assert_eq!(report.oks, job.len());
    let longest = job.iter().map(|l| l.len() + 1).max().unwrap();
    assert!(report.max_in_flight <= longest);
}

#[test]
fn counting_hides_a_slow_reply_that_synchronous_waits_for() {
    let job = raster_job(300, 0.5, 3000, 0);
    let faults = Faults {
        reply_delay: Duration::from_millis(2),
        ..Faults::default()
    };

    let (mut port, _) = spawn(Profile::laser(), faults.clone());
    let counting = stream(&mut port, &job, Window::Counting(128)).unwrap();
    let (mut port, _) = spawn(Profile::laser(), faults);
    let synchronous = stream(&mut port, &job, Window::Synchronous).unwrap();

    assert!(
        counting.elapsed < synchronous.elapsed / 2,
        "counting {:?}, synchronous {:?}",
        counting.elapsed,
        synchronous.elapsed
    );
}

#[test]
fn error_stops_the_job_and_resets_the_device() {
    let job = raster_job(200, 0.5, 3000, 0);
    let faults = Faults {
        error_on_line: Some((50, 9)),
        ..Faults::default()
    };
    let (mut port, _) = spawn(Profile::laser(), faults);

    let result = stream(&mut port, &job, Window::Counting(128));

    match result {
        Err(StreamError::Device { line, reply }) => {
            assert_eq!(line, 50);
            assert_eq!(reply, "error:9");
        }
        other => panic!("unexpected {other:?}"),
    }
    // The soft reset makes the device print its banner again.
    let mut seen = String::new();
    let mut byte = [0u8];
    while !seen.contains("Grbl 1.5C") {
        assert_eq!(
            port.read(&mut byte).unwrap(),
            1,
            "no banner after the abort"
        );
        seen.push(byte[0] as char);
    }
}

#[test]
fn dropped_connection_is_an_error() {
    let job = raster_job(200, 0.5, 3000, 0);
    let faults = Faults {
        drop_after_lines: Some(10),
        ..Faults::default()
    };
    let (mut port, _) = spawn(Profile::laser(), faults);

    assert!(stream(&mut port, &job, Window::Counting(128)).is_err());
}

#[test]
fn silent_device_times_out_instead_of_hanging() {
    let job = raster_job(50, 0.5, 3000, 0);
    let faults = Faults {
        line_time: Duration::from_secs(5),
        ..Faults::default()
    };
    let (mut port, _) = spawn(Profile::laser(), faults);
    port.set_read_timeout(Some(Duration::from_millis(200)));

    match stream(&mut port, &job, Window::Counting(128)) {
        Err(StreamError::Io { error, replies, .. }) => {
            assert_eq!(error.kind(), ErrorKind::TimedOut);
            assert_eq!(replies, 0);
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn a_line_longer_than_the_buffer_is_refused_before_anything_is_sent() {
    let (mut port, stats) = spawn(Profile::laser(), Faults::default());
    let lines = vec!["G1 X1".to_string(), "G".repeat(200)];

    let result = stream(&mut port, &lines, Window::Counting(128));

    assert!(matches!(result, Err(StreamError::LineTooLong { .. })));
    assert_eq!(stats.snapshot().lines, 0);
}

#[test]
fn raster_job_is_relative_motion_with_the_laser_off() {
    let job = raster_job(100, 0.5, 3000, 0);

    assert_eq!(job[..3], ["G21", "G91", "M4 S0"]);
    assert_eq!(job[job.len() - 2..], ["M5", "G90"]);
}

/// A port that answers with fixed bytes and swallows what is written.
struct Scripted(Cursor<Vec<u8>>);

impl Read for Scripted {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(buf)
    }
}

impl Write for Scripted {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn reply_with_debug_output_glued_to_it_still_counts() {
    // What grbl-sim does when its two threads print at the same time.
    let mut port = Scripted(Cursor::new(
        b"ok\r4125, 0, 0, 3600000.000000\n250, 0\nok\r\n".to_vec(),
    ));
    let lines = vec!["G1 X1".to_string(), "G1 X2".to_string()];

    let report = stream(&mut port, &lines, Window::Counting(128)).unwrap();

    assert_eq!(report.oks, 2);
}

fn locked() -> Faults {
    Faults {
        alarm: true,
        ..Faults::default()
    }
}

#[test]
fn locked_machine_refuses_the_job_with_error_9() {
    let job = raster_job(50, 0.5, 3000, 0);
    let (mut port, _) = spawn(Profile::laser(), locked());

    match stream(&mut port, &job, Window::Counting(128)) {
        Err(StreamError::Device { line, reply }) => {
            assert_eq!(line, 1);
            assert_eq!(reply, "error:9");
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn prepare_stops_at_an_alarm_unless_told_to_unlock() {
    let (mut port, _) = spawn(Profile::laser(), locked());

    match prepare(&mut port, false) {
        Err(PrepareError::Alarm(status)) => assert!(status.contains("<Alarm")),
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn prepare_can_unlock_and_the_job_then_runs() {
    let job = raster_job(50, 0.5, 3000, 0);
    let (mut port, stats) = spawn(Profile::laser(), locked());

    let status = prepare(&mut port, true).unwrap();
    let report = stream(&mut port, &job, Window::Counting(128)).unwrap();

    assert!(status.contains("<Idle"), "{status}");
    assert_eq!(report.oks, job.len());
    assert!(!stats.snapshot().overflowed);
}

#[test]
fn prepare_leaves_a_healthy_machine_alone() {
    let (mut port, _) = spawn(Profile::laser(), Faults::default());

    let status = prepare(&mut port, false).unwrap();

    assert!(status.contains("<Idle"), "{status}");
}

#[test]
fn prepare_reports_what_a_machine_sent_instead_of_ok() {
    // A device that only babbles, then goes silent.
    let mut port = Scripted(Cursor::new(b"YYYY\r\nYYYY\r\n".to_vec()));

    match prepare(&mut port, false) {
        Err(PrepareError::NoAnswer { step, received, .. }) => {
            assert_eq!(step, "status request");
            assert!(received.contains("YYYY"), "{received:?}");
        }
        other => panic!("unexpected {other:?}"),
    }
}

/// Like the real laser: it starts in alarm, `$X` ends in the door state, which ignores
/// every line until a soft reset, and the reset leaves it idle.
fn laser_like() -> Faults {
    Faults {
        alarm: true,
        door_on_unlock: true,
        ..Faults::default()
    }
}

#[test]
fn prepare_stops_in_the_door_state_unless_told_to_reset() {
    let faults = Faults {
        door: true,
        ..Faults::default()
    };
    let (mut port, _) = spawn(Profile::laser(), faults);

    match prepare(&mut port, false) {
        Err(PrepareError::Door(status)) => assert!(status.contains("<Door"), "{status}"),
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn prepare_resets_a_machine_stuck_in_the_door_state() {
    let job = raster_job(50, 0.5, 3000, 0);
    let faults = Faults {
        door: true,
        ..Faults::default()
    };
    let (mut port, _) = spawn(Profile::laser(), faults);

    let status = prepare(&mut port, true).unwrap();
    let report = stream(&mut port, &job, Window::Counting(128)).unwrap();

    assert!(status.contains("<Idle"), "{status}");
    assert_eq!(report.oks, job.len());
}

#[test]
fn prepare_goes_from_alarm_through_the_door_state_to_idle() {
    let job = raster_job(50, 0.5, 3000, 0);
    let (mut port, _) = spawn(Profile::laser(), laser_like());

    let status = prepare(&mut port, true).unwrap();
    let report = stream(&mut port, &job, Window::Counting(128)).unwrap();

    assert!(status.contains("<Idle"), "{status}");
    assert_eq!(report.oks, job.len());
}

#[test]
fn prepare_does_not_touch_the_laser_like_machine_without_permission() {
    let (mut port, stats) = spawn(Profile::laser(), laser_like());

    assert!(matches!(
        prepare(&mut port, false),
        Err(PrepareError::Alarm(_))
    ));
    assert_eq!(stats.snapshot().lines, 0);
}

#[test]
fn prepare_waits_through_short_read_timeouts() {
    // The driver reads with a short timeout to look at its commands in between. A slow answer
    // must not be taken for no answer.
    let faults = Faults {
        alarm: true,
        reply_delay: Duration::from_millis(300),
        ..Faults::default()
    };
    let (mut port, _) = spawn(Profile::laser(), faults);
    port.set_read_timeout(Some(Duration::from_millis(20)));

    let status = prepare(&mut port, true).unwrap();

    assert!(status.contains("<Idle"), "{status}");
}
