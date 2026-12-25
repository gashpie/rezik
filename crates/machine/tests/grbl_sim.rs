//! Streams whole jobs to grbl-sim, a simulator of classic GRBL 1.1h, over a
//! virtual serial port made by socat. It is a GPL tool used only as an external
//! program: build it with `scripts/build-grbl-sim.sh` and point `GRBL_SIM` at it.
//! The port is a PTY in the temp folder, never a real serial port.

mod common;

use common::Conn;
use machine::stream::{Window, raster_job, stream};
use serialport::SerialPort;
use std::panic::{AssertUnwindSafe, catch_unwind};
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

/// Starts the simulator behind a PTY, waits for its banner and makes it fast.
fn start(name: &str) -> (Conn<Port>, testkit::sim::Sim) {
    let socat = testkit::sim::start(name);
    let port = serialport::new(socat.link.to_str().unwrap(), 115_200)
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
            (last.0 - 45.0).abs() < 1e-3 && (last.1 - 10.0).abs() < 1e-3,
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
        (45.0, 10.0),
    );
}

#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn postprocessed_job_ends_where_the_profile_sends_it() {
    // Swapped, then y inverted: (45, 10) is (10, 45), then (10, -45), then scaled by 1.1 and 0.5.
    let profile = post::Profile {
        swap_xy: true,
        invert_y: true,
        scale_x: 1.1,
        scale_y: 0.5,
        ..post::Profile::default()
    };
    the_head_ends_where_the_toolpath_ends("grbl-sim-post-profile", profile, (11.0, -22.5));
}

/// The driver on the simulator: the port that `start` has set up is handed to it.
fn driver_on_sim(
    name: &str,
) -> (
    machine::grbl::Driver,
    std::sync::mpsc::Receiver<machine::grbl::Event>,
    testkit::sim::Sim,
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

#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn the_feed_and_the_power_are_changed_in_a_job_on_grbl_sim_and_the_next_one_starts_at_100() {
    use machine::grbl::{Command, Event};
    use machine::status::State;
    twice("driver adjust", || {
        let (driver, events, _socat) = driver_on_sim("driver-adjust");
        let mut seen = Vec::new();
        wait_event(&events, &mut seen, |e| matches!(e, Event::Connected { .. }));
        driver.send(Command::Start(raster_job(10, 0.5, 60, 0)));
        wait_event(
            &events,
            &mut seen,
            |e| matches!(e, Event::Status(s) if s.state == State::Run),
        );

        driver.send(Command::AdjustFeed(10));
        let faster = Event::Adjusted {
            feed: 110,
            power: 100,
        };
        wait_event(&events, &mut seen, |e| *e == faster);
        driver.send(Command::AdjustPower(-10));
        let weaker = Event::Adjusted {
            feed: 110,
            power: 90,
        };
        wait_event(&events, &mut seen, |e| *e == weaker);
        wait_event(&events, &mut seen, |e| matches!(e, Event::Finished));

        driver.send(Command::Start(raster_job(5, 0.5, 6000, 0)));
        let normal = Event::Adjusted {
            feed: 100,
            power: 100,
        };
        wait_event(&events, &mut seen, |e| *e == normal);
        wait_event(&events, &mut seen, |e| matches!(e, Event::Finished));
    });
}

/// An engraving on the simulator: a small image in shades of grey, 12 by 8 mm at 2 lines per
/// millimetre, as G-code of many short moves with a new power each.
#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn an_engraving_runs_on_grbl_sim_and_ends_where_its_last_line_ends() {
    use doc::{Affine, Engrave, Image, Shading};
    twice("engraving", || {
        // A ramp from black to white, darker towards the bottom.
        let pixels: Vec<u8> = (0..8u32)
            .flat_map(|y| (0..12u32).map(move |x| (x * 23).saturating_sub(y * 10) as u8))
            .collect();
        let image = Image {
            width: 12,
            height: 8,
            pixels: pixels.into(),
            width_mm: 12.0,
            height_mm: 8.0,
        };
        let settings = Engrave {
            lines_per_mm: 2.0,
            shading: Shading::Grey,
            overscan: 2.0,
        };
        let ops = cam::raster::engrave(&image, Affine::IDENTITY, &settings, 255, 6000.0).unwrap();
        let last = match ops.last().unwrap() {
            toolpath::Op::Feed { to, .. } => (to.x, to.y),
            other => panic!("an engraving with an overscan ends with a dark move: {other:?}"),
        };
        let lines = post::gcode(&toolpath::Toolpath { ops }, &post::Profile::default()).unwrap();
        // 16 lines of up to 12 runs of equal power, and the moves around them.
        assert!(lines.len() > 150, "only {} lines", lines.len());
        let (mut conn, _socat) = start("engraving");

        let report = stream(&mut conn.port, &lines, Window::Counting(RX_BUFFER)).unwrap();

        assert_eq!(report.oks, lines.len(), "every line was accepted");
        let status = wait_until_idle(&mut conn);
        // The simulator has 250 steps per millimetre, so a position is right to a step of 0.004 mm.
        // An error that added up over the 16 lines would be far more.
        let numbers: Vec<f64> = status
            .split("MPos:")
            .nth(1)
            .and_then(|rest| rest.split('|').next())
            .map(|text| text.split(',').map(|n| n.parse().unwrap()).collect())
            .unwrap_or_else(|| panic!("no position in {status}"));
        assert!(
            (numbers[0] - last.0).abs() <= 0.004 && (numbers[1] - last.1).abs() <= 0.004,
            "expected {last:?} in {status}"
        );
    });
}

/// The status once the moves are over. The simulator is not asked while it moves: a dwell (`G4`)
/// is answered only when all the motion before it is done, however long that takes. During a jog
/// GRBL refuses G-code (`error:9`), so the dwell is tried until the jog is over.
fn after_the_move(conn: &mut Conn<Port>) -> String {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        conn.send("G4 P0.01\n");
        match conn.reply().as_str() {
            "ok" => break,
            "error:9" => thread::sleep(Duration::from_millis(100)),
            other => panic!("the dwell was answered with {other}"),
        }
        assert!(Instant::now() < deadline, "the jog did not end");
    }
    wait_until_idle(conn)
}

/// A simulator with a high acceleration, so that the moves of a test take a fraction of a second.
fn start_quick(name: &str) -> (Conn<Port>, testkit::sim::Sim) {
    let (mut conn, socat) = start(name);
    for setting in ["$120=10000", "$121=10000"] {
        conn.send(&format!("{setting}\n"));
        assert_eq!(conn.reply(), "ok", "{setting}");
    }
    (conn, socat)
}

/// The origin and jogging on the simulator, as the driver sends them: a jog, the work zero where
/// the head stands, an absolute move from it, and a jog that is cancelled on its way. The moves are
/// fast and the status is asked for only after them, because the simulator (two threads that share
/// their state with no lock) often goes silent when it is asked during a move.
#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn a_jog_the_origin_and_a_cancelled_jog_on_grbl_sim() {
    twice("jog and origin", || {
        let (mut conn, _socat) = start_quick("grbl-sim-jog");
        conn.send("$J=G91 G21 X20.000 Y10.000 F10000\n");
        assert_eq!(conn.reply(), "ok");
        let status = after_the_move(&mut conn);
        assert!(status.contains("MPos:20.000,10.000,0.000"), "{status}");

        conn.send("G10 L20 P1 X0 Y0\n");
        assert_eq!(conn.reply(), "ok");
        for line in ["G21", "G90", "G54", "G0 X5 Y5"] {
            conn.send(&format!("{line}\n"));
            assert_eq!(conn.reply(), "ok");
        }
        let status = after_the_move(&mut conn);
        assert!(status.contains("MPos:25.000,15.000,0.000"), "{status}");
        // The simulator says where the work zero is in one of its reports.
        let mut offset = None;
        for _ in 0..40 {
            conn.send("?");
            let report = std::iter::from_fn(|| conn.line())
                .find(|l| l.starts_with('<'))
                .unwrap();
            offset = machine::status::parse_offset(&report).or(offset);
        }
        assert_eq!(offset, Some((20.0, 10.0, 0.0)));

        // A long jog to the work zero and far past it, cancelled at once.
        conn.send("$J=G90 G21 X-500.000 Y0.000 F10000\n");
        assert_eq!(conn.reply(), "ok");
        // 500 mm take three seconds.
        thread::sleep(Duration::from_millis(300));
        conn.port.write_all(&[0x85]).unwrap();
        let status = after_the_move(&mut conn);
        let x: f64 = status
            .split("MPos:")
            .nth(1)
            .unwrap()
            .split(',')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert!(x < 25.0 && x > -400.0, "{status}");
    });
}

/// The outline of a sample on the simulator, from a work zero that is not the zero of the machine:
/// the head goes around what the job burns and ends at the corner where it began.
#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn the_outline_of_a_job_runs_on_grbl_sim_from_the_origin() {
    twice("outline", || {
        let sample = common::samples()
            .into_iter()
            .find(|sample| sample.ends_with("open-and-closed"))
            .unwrap();
        let svg = std::fs::read_to_string(sample.join("input.svg")).unwrap();
        let operations: Vec<cam::Operation> =
            serde_json::from_str(&std::fs::read_to_string(sample.join("operations.json")).unwrap())
                .unwrap();
        let toolpath = cam::plan(&geom::svg::import(&svg).unwrap(), &operations).unwrap();
        let lines = post::outline(&toolpath, &post::Profile::default())
            .unwrap()
            .expect("the sample burns something");
        // The first corner of what the sample burns.
        assert_eq!(lines[4], "G0 X5 Y5", "the sample has changed");
        let (mut conn, _socat) = start_quick("grbl-sim-outline");
        conn.send("$J=G91 G21 X30.000 Y20.000 F10000\n");
        assert_eq!(conn.reply(), "ok");
        after_the_move(&mut conn);
        conn.send("G10 L20 P1 X0 Y0\n");
        assert_eq!(conn.reply(), "ok");

        let report = stream(&mut conn.port, &lines, Window::Counting(RX_BUFFER)).unwrap();

        assert_eq!(report.oks, lines.len());
        let status = after_the_move(&mut conn);
        assert!(status.contains("MPos:35.000,25.000,0.000"), "{status}");
    });
}

#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn the_g_code_of_a_mill_runs_on_grbl_sim_and_ends_with_the_tool_up() {
    twice("mill", || {
        // Straight down in rings, and on a ramp with a finishing pass around the part.
        for gentle in [false, true] {
            let sample = common::samples()
                .into_iter()
                .find(|sample| sample.ends_with("square"))
                .unwrap();
            let svg = std::fs::read_to_string(sample.join("input.svg")).unwrap();
            let operations: Vec<cam::Operation> = serde_json::from_str(
                &std::fs::read_to_string(sample.join("operations.json")).unwrap(),
            )
            .unwrap();
            let mut document = cam::document_from(&svg, &operations).unwrap();
            for layer in &mut document.layers {
                layer.mill = doc::Mill {
                    enabled: true,
                    operation: if gentle {
                        doc::MillOperation::Outside
                    } else {
                        doc::MillOperation::Pocket
                    },
                    ramp: if gentle { 5.0 } else { 0.0 },
                    finish: if gentle { 0.2 } else { 0.0 },
                    tool: 1,
                    depth: 2.0,
                    ..doc::Mill::default()
                };
            }
            let mill = cam::mill::Mill {
                tools: vec![cam::mill::MillTool {
                    number: 1,
                    shape: cam::mill::ToolShape::Flat,
                    diameter: 3.175,
                    feed: 3000.0,
                    plunge: 1000.0,
                    pass_depth: 1.0,
                }],
                safe_z: 5.0,
                mirrored: true,
            };
            let toolpath = cam::mill::plan_mill(&document, &mill).unwrap();
            let spindle = post::Spindle { tool: 1, rpm: 1000 };
            let programs = post::mill(&toolpath, &post::Profile::default(), &[spindle]).unwrap();
            assert_eq!(programs.len(), 1);
            let lines = programs[0].clone();
            let (mut conn, _socat) = start("grbl-sim-mill");

            let report = stream(&mut conn.port, &lines, Window::Counting(RX_BUFFER)).unwrap();

            assert_eq!(report.oks, lines.len());
            let status = wait_until_idle(&mut conn);
            assert!(status.contains(",5.000|"), "the tool is not up: {status}");
        }
    });
}

/// The test piece of `docs/acceptance/m11-functions.md`: in every pocket the tool stands as deep as was asked.
#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn the_pockets_of_the_test_piece_are_as_deep_on_grbl_sim() {
    twice("depths", || {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/acceptance/samples/mill-depths.rezik");
        let document = doc::project::load(&std::fs::read_to_string(file).unwrap()).unwrap();
        let mill = cam::mill::Mill {
            tools: vec![cam::mill::MillTool {
                number: 1,
                shape: cam::mill::ToolShape::Flat,
                diameter: 3.175,
                feed: 600.0,
                plunge: 200.0,
                pass_depth: 1.0,
            }],
            safe_z: 5.0,
            mirrored: false,
        };
        let (mut conn, _socat) = start("grbl-sim-depths");
        for layer in &document.layers {
            // The way down to the floor of one pocket, faster than on the mill, and the simulator says where the tool is.
            let mut alone = document.clone();
            for other in &mut alone.layers {
                other.mill.enabled = other.id == layer.id;
                if let Some(cutting) = &mut other.mill.cutting {
                    (cutting.feed, cutting.plunge) = (6000.0, 3000.0);
                }
            }
            let toolpath = cam::mill::plan_mill(&alone, &mill).unwrap();
            let spindle = post::Spindle { tool: 1, rpm: 1000 };
            let programs = post::mill(&toolpath, &post::Profile::default(), &[spindle]).unwrap();
            let deep = format!("G1 Z{} ", -layer.mill.depth);
            let floor = programs[0]
                .iter()
                .position(|line| format!("{line} ").starts_with(&deep));
            // Only the ways down and over: the cuts sideways and the wait for the spindle take long on the clock of the simulator.
            let lines: Vec<String> = programs[0][..=floor.expect("a way down to the floor")]
                .iter()
                .filter(|line| {
                    !line.starts_with("G4")
                        && !(line.starts_with("G1") && line.contains(['X', 'Y']))
                })
                .cloned()
                .collect();
            let report = stream(&mut conn.port, &lines, Window::Counting(RX_BUFFER)).unwrap();
            assert_eq!(report.oks, lines.len());
            let status = after_the_move(&mut conn);
            let position = status
                .split("MPos:")
                .nth(1)
                .unwrap()
                .split(['|', '>'])
                .next()
                .unwrap();
            let z: f64 = position.split(',').nth(2).unwrap().parse().unwrap();
            // The simulator has 250 steps per millimetre.
            assert!(
                (z + layer.mill.depth).abs() < 0.005,
                "{}: {status}",
                layer.name
            );
            stream(
                &mut conn.port,
                &["M5".to_string(), "G0 Z5".to_string()],
                Window::Counting(RX_BUFFER),
            )
            .unwrap();
        }
    });
}

/// The time that is counted for a job is what GRBL needs for it. The simulator runs GRBL itself, on a clock that is
/// slower than a real one, so ways with corners are compared with a straight one. It cannot follow short moves; for
/// those there are the times of a real laser (`crates/machine/src/time.rs`).
#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn corners_take_as_long_on_grbl_sim_as_they_are_counted() {
    twice("time", || {
        let (mut conn, _socat) = start("grbl-sim-time");
        for setting in ["$11=0.010", "$120=200", "$121=200"] {
            conn.send(&format!("{setting}\n"));
            assert_eq!(conn.reply(), "ok", "{setting}");
        }
        let mut limits = machine::time::Limits::default();
        conn.send("$$\n");
        limits.read(&conn.until_ok());
        assert_eq!(limits.acceleration, [200.0, 200.0, 1000.0]);
        // How many times longer it takes than it is counted. The answer to `M5` comes when all is done.
        let mut slower = |moves: &[&str]| {
            let lines: Vec<String> = [&["G21", "G90", "M4 S0"], moves, &["M5"]]
                .concat()
                .into_iter()
                .map(String::from)
                .collect();
            let counted = machine::time::grbl(&lines, &limits, [0.0; 3], 115_200, 100).total;
            let report = stream(&mut conn.port, &lines, Window::Counting(RX_BUFFER)).unwrap();
            report.elapsed.as_secs_f64() / counted
        };
        let straight = slower(&["G1 X200 F3000", "G0 X0"]);
        let corners = slower(&["G1 X20 F4000", "G1 Y20", "G1 X0", "G1 Y0"].repeat(3));
        assert!(
            (corners / straight - 1.0).abs() < 0.05,
            "{corners} {straight}"
        );
    });
}
