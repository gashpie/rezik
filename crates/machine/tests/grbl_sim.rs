//! Streams whole jobs to grbl-sim, a simulator of classic GRBL 1.1h, over a
//! virtual serial port made by socat. It is a GPL tool used only as an external
//! program: build it with `scripts/build-grbl-sim.sh` and point `GRBL_SIM` at it.
//! The port is a PTY in the temp folder, never a real serial port.

mod common;

use common::Conn;
use machine::stream::{Window, raster_job, stream};
use serialport::SerialPort;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const SAMPLE_JOB: &str = include_str!("data/sample.gcode");

/// The simulator's receive buffer, from `[OPT:V,15,128]` in its `$I` reply.
const RX_BUFFER: usize = 128;

/// How long a read waits. The simulator answers in milliseconds, so a long silence means that
/// it hung: it sometimes loses a byte of its input and then never answers that line.
const SILENCE: Duration = Duration::from_secs(15);

type Port = Box<dyn SerialPort>;

/// Runs a test, and once more if it fails. The simulator is known to hang now and then, or to
/// answer a line it has garbled with `error:2`, and that is not what the tests are about.
/// The first failure is printed, and a second one fails the test.
fn twice(name: &str, body: impl Fn()) {
    if let Err(first) = catch_unwind(AssertUnwindSafe(&body)) {
        let reason = first
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| first.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default();
        eprintln!("{name}: the first attempt failed ({reason}), trying once more");
        body();
    }
}

/// Kills socat when the test ends, which takes the simulator down with it.
struct Socat(Child);

impl Drop for Socat {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Starts the simulator behind a PTY, waits for its banner and makes it fast.
fn start(name: &str) -> (Conn<Port>, Socat) {
    let sim = std::env::var("GRBL_SIM").expect("set GRBL_SIM to the absolute path of grbl_sim.exe");

    // The simulator keeps its settings in EEPROM.DAT in the working directory,
    // so every run gets an empty directory of its own.
    let dir = std::env::temp_dir().join(format!("vojeto-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let link = dir.join("tty");
    // stdbuf: the simulator reads with getchar() but checks for input with
    // select(), so with buffered stdin it holds a line back until more arrives.
    let socat = Socat(
        Command::new("socat")
            .arg(format!("PTY,raw,echo=0,link={}", link.display()))
            .arg(format!("EXEC:stdbuf -i0 -o0 {sim} -n,pty,raw,echo=0"))
            .current_dir(&dir)
            // Nothing of it may stay connected to the output of the test: a child that outlives
            // socat would keep that pipe open and hold up cargo.
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("socat is not installed"),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while !link.exists() {
        assert!(Instant::now() < deadline, "socat did not create the port");
        thread::sleep(Duration::from_millis(50));
    }
    let port = serialport::new(link.to_str().unwrap(), 115_200)
        .timeout(SILENCE)
        .open()
        .expect("cannot open the virtual port");
    let mut conn = Conn { port };

    loop {
        let line = conn.line().expect("simulator closed before its banner");
        if line.starts_with("Grbl 1.1h") {
            break;
        }
    }
    conn.send("$I\n");
    assert!(conn.until_ok().contains(&"[OPT:V,15,128]".to_string()));

    // The defaults (500 mm/min, 10 mm/s^2) would make a job crawl.
    for setting in [
        "$32=1",
        "$110=10000",
        "$111=10000",
        "$112=10000",
        "$120=1000",
        "$121=1000",
        "$122=1000",
    ] {
        conn.send(&format!("{setting}\n"));
        assert_eq!(conn.reply(), "ok", "{setting}");
    }
    (conn, socat)
}

/// Every line is accepted once it is queued, so wait for the motion to end.
/// Returns the last status report.
fn wait_until_idle(conn: &mut Conn<Port>) -> String {
    let deadline = Instant::now() + Duration::from_secs(90);
    loop {
        conn.send("?");
        let status = std::iter::from_fn(|| conn.line())
            .find(|l| l.starts_with('<'))
            .expect("simulator closed during the job");
        if status.starts_with("<Idle|") {
            return status;
        }
        assert!(Instant::now() < deadline, "job did not finish: {status}");
        thread::sleep(Duration::from_millis(100));
    }
}

#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn whole_job_runs_on_grbl_sim() {
    twice("whole job", || {
        let (mut conn, _socat) = start("grbl-sim-sample");
        let lines: Vec<String> = SAMPLE_JOB.lines().map(String::from).collect();

        let report = stream(&mut conn.port, &lines, Window::Counting(RX_BUFFER)).unwrap();

        assert_eq!(report.oks, lines.len());
        // The job returns to the origin.
        let status = wait_until_idle(&mut conn);
        assert!(status.contains("MPos:0.000,0.000,0.000"), "{status}");
    });
}

#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn long_engraving_streams_without_errors_on_grbl_sim() {
    twice("long engraving", || {
        let (mut conn, _socat) = start("grbl-sim-raster");
        let job = raster_job(1000, 0.5, 6000, 0);

        let report = stream(&mut conn.port, &job, Window::Counting(RX_BUFFER)).unwrap();

        assert_eq!(report.oks, job.len());
        wait_until_idle(&mut conn);
    });
}

/// The G-code of a sample goes through the simulator, and the head ends where the toolpath
/// does after the profile, which is worked out here and not read from the G-code.
fn the_head_ends_where_the_toolpath_ends(name: &str, profile: post::Profile, expected: (f64, f64)) {
    twice("postprocessed job", || {
        let sample = common::samples()
            .into_iter()
            .find(|sample| sample.ends_with("open-and-closed"))
            .unwrap();
        let (lines, last) = common::job_of(&sample, &profile, Some(6000.0));
        assert!(
            (last.0 - 50.0).abs() < 1e-3 && (last.1 - 10.0).abs() < 1e-3,
            "the sample has changed: {last:?}"
        );
        let (mut conn, _socat) = start(name);

        let report = stream(&mut conn.port, &lines, Window::Counting(RX_BUFFER)).unwrap();

        assert_eq!(report.oks, lines.len());
        let status = wait_until_idle(&mut conn);
        let position = format!("MPos:{:.3},{:.3},0.000", expected.0, expected.1);
        assert!(
            status.contains(&position),
            "expected {position} in {status}"
        );
    });
}

#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn postprocessed_job_ends_where_the_toolpath_ends() {
    the_head_ends_where_the_toolpath_ends(
        "grbl-sim-post-identity",
        post::Profile::default(),
        (50.0, 10.0),
    );
}

#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn postprocessed_job_ends_where_the_profile_sends_it() {
    // Swapped, then y inverted: (50, 10) is (10, 50), then (10, -50), then scaled by 1.1 and 0.5.
    let profile = post::Profile {
        swap_xy: true,
        invert_y: true,
        scale_x: 1.1,
        scale_y: 0.5,
        ..post::Profile::default()
    };
    the_head_ends_where_the_toolpath_ends("grbl-sim-post-profile", profile, (11.0, -25.0));
}

/// The driver on the simulator: the port that `start` has set up is handed to it.
fn driver_on_sim(
    name: &str,
) -> (
    machine::grbl::Driver,
    std::sync::mpsc::Receiver<machine::grbl::Event>,
    Socat,
) {
    let (conn, socat) = start(name);
    let config = machine::grbl::Config {
        poll: Duration::from_millis(20),
        status_every: Duration::from_millis(1000),
        silence_limit: Duration::from_secs(10),
    };
    let (driver, events) = machine::grbl::connect(conn.port, config);
    (driver, events, socat)
}

/// Waits for an event, and says what came if it does not.
fn wait_event(
    events: &std::sync::mpsc::Receiver<machine::grbl::Event>,
    seen: &mut Vec<machine::grbl::Event>,
    what: impl Fn(&machine::grbl::Event) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline {
        if let Ok(event) = events.recv_timeout(Duration::from_millis(200)) {
            seen.push(event.clone());
            if what(&event) {
                return;
            }
        }
    }
    panic!("the event did not come, there were: {seen:#?}");
}

#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn driver_runs_a_whole_job_on_grbl_sim() {
    use machine::grbl::{Command, Event};
    twice("driver job", || {
        let (driver, events, _socat) = driver_on_sim("driver-job");
        let mut seen = Vec::new();
        wait_event(&events, &mut seen, |e| matches!(e, Event::Connected { .. }));
        let lines = raster_job(200, 0.5, 6000, 0);

        driver.send(Command::Start(lines.clone()));
        wait_event(&events, &mut seen, |e| matches!(e, Event::Finished));

        let last = seen.iter().rev().find_map(|e| match e {
            Event::Status(s) => s.position,
            _ => None,
        });
        // Four rows of 40 moves and 36 moves into the fifth: x = 18, y = 0.4.
        let (x, y, _) = last.expect("no position was reported");
        assert!(
            (x - 18.0).abs() < 0.01 && (y - 0.4).abs() < 0.01,
            "{last:?}"
        );
    });
}

#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn driver_pauses_and_resumes_on_grbl_sim() {
    use machine::grbl::{Command, Event};
    use machine::status::State;
    twice("driver pause", || {
        let (driver, events, _socat) = driver_on_sim("driver-pause");
        let mut seen = Vec::new();
        wait_event(&events, &mut seen, |e| matches!(e, Event::Connected { .. }));
        // A slow feed keeps the machine moving long enough to be paused. The job is shorter than the
        // planner of the simulator, which does not answer anything while the planner is full.
        driver.send(Command::Start(raster_job(10, 0.5, 60, 0)));
        wait_event(
            &events,
            &mut seen,
            |e| matches!(e, Event::Status(s) if s.state == State::Run),
        );

        driver.send(Command::Pause);
        wait_event(
            &events,
            &mut seen,
            |e| matches!(e, Event::Status(s) if matches!(s.state, State::Hold(_))),
        );
        driver.send(Command::Resume);
        wait_event(&events, &mut seen, |e| matches!(e, Event::Finished));
    });
}

#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn driver_stops_in_the_middle_of_a_job_on_grbl_sim() {
    use machine::grbl::{Command, Event};
    use machine::status::State;
    twice("driver stop", || {
        let (driver, events, _socat) = driver_on_sim("driver-stop");
        let mut seen = Vec::new();
        wait_event(&events, &mut seen, |e| matches!(e, Event::Connected { .. }));
        driver.send(Command::Start(raster_job(10, 0.5, 60, 0)));
        wait_event(
            &events,
            &mut seen,
            |e| matches!(e, Event::Status(s) if s.state == State::Run),
        );

        driver.send(Command::Stop);
        wait_event(&events, &mut seen, |e| matches!(e, Event::Stopped));

        assert!(
            !seen
                .iter()
                .any(|e| matches!(e, Event::Finished | Event::Lost { .. })),
            "{seen:#?}"
        );
        // The machine is usable again: a new short job runs.
        driver.send(Command::Start(raster_job(5, 0.5, 6000, 0)));
        wait_event(&events, &mut seen, |e| matches!(e, Event::Finished));
    });
}
