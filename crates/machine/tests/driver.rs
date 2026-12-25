use machine::fake::{FakeGrbl, FakeStats, Faults, Profile};
use machine::grbl::{Command, Config, Driver, Event, Version, connect};
use machine::status::State;
use machine::stream::raster_job;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

/// A driver on a fake machine, and the events it has given so far.
struct Session {
    driver: Driver,
    events: Receiver<Event>,
    stats: FakeStats,
    seen: Vec<Event>,
}

/// Quick polling, so that the tests do not take long.
fn config() -> Config {
    Config {
        poll: Duration::from_millis(10),
        status_every: Duration::from_millis(40),
        silence_limit: Duration::from_secs(1),
    }
}

impl Session {
    fn new(profile: Profile, faults: Faults) -> Self {
        Session::with(profile, faults, config())
    }

    fn with(profile: Profile, faults: Faults, config: Config) -> Self {
        let (port, stats) = FakeGrbl::spawn(profile, faults);
        let (driver, events) = connect(port, config);
        Session {
            driver,
            events,
            stats,
            seen: Vec::new(),
        }
    }

    /// Waits for an event that `what` accepts and returns it. All that came before is in `seen`.
    fn until(&mut self, what: impl Fn(&Event) -> bool) -> Event {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.events.recv_timeout(left) {
                Ok(event) => {
                    self.seen.push(event.clone());
                    if what(&event) {
                        return event;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    panic!("the event did not come, there were: {:#?}", self.seen)
                }
                Err(RecvTimeoutError::Disconnected) => {
                    panic!("the driver has ended, there were: {:#?}", self.seen)
                }
            }
        }
    }

    /// Takes in what has come.
    fn drain(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            self.seen.push(event);
        }
    }

    fn connected(&mut self) -> (Option<Version>, State) {
        match self.until(|e| matches!(e, Event::Connected { .. })) {
            Event::Connected { version, status } => (version, status.state),
            _ => unreachable!(),
        }
    }

    fn start(&mut self, lines: &[String]) {
        assert!(self.driver.send(Command::Start(lines.to_vec())));
    }

    fn acked(&self) -> usize {
        self.seen
            .iter()
            .filter_map(|e| match e {
                Event::Progress { acked, .. } => Some(*acked),
                _ => None,
            })
            .max()
            .unwrap_or(0)
    }

    /// The machine has been seen idle: already, or soon.
    fn idle(&mut self) {
        let is_idle = |e: &Event| matches!(e, Event::Status(s) if s.state == State::Idle);
        if !self.seen.iter().rev().take(3).any(is_idle) {
            self.until(is_idle);
        }
    }

    fn state_now(&self) -> Option<State> {
        self.seen.iter().rev().find_map(|e| match e {
            Event::Status(status) => Some(status.state.clone()),
            _ => None,
        })
    }
}

fn job(moves: usize) -> Vec<String> {
    raster_job(moves, 0.5, 6000, 0)
}

fn is(event: &Event, wanted: &Event) -> bool {
    std::mem::discriminant(event) == std::mem::discriminant(wanted)
}

#[test]
fn it_reports_the_version_and_the_buffer_of_the_laser_and_of_the_mill() {
    let mut laser = Session::new(Profile::laser(), Faults::default());
    let (version, state) = laser.connected();
    assert_eq!(
        version,
        Some(Version {
            text: "1.5C.20220217".to_string(),
            rx_buffer: 128
        })
    );
    assert_eq!(state, State::Idle);

    let mut mill = Session::new(Profile::mill(), Faults::default());
    let (version, _) = mill.connected();
    assert_eq!(
        version,
        Some(Version {
            text: "1.1h,20250811".to_string(),
            rx_buffer: 511
        })
    );
}

#[test]
fn in_the_door_state_the_version_is_not_known_and_nothing_is_sent() {
    let mut session = Session::new(
        Profile::laser(),
        Faults {
            door: true,
            ..Faults::default()
        },
    );

    let (version, state) = session.connected();

    assert_eq!((version, state), (None, State::Door));
    assert_eq!(
        session.stats.snapshot().lines,
        0,
        "the machine ignores lines, so none is sent"
    );
}

#[test]
fn a_whole_job_is_sent_acknowledged_and_ends_with_the_head_where_it_should_be() {
    let mut session = Session::new(Profile::laser(), Faults::default());
    session.connected();
    let lines = job(100);

    session.start(&lines);
    session.until(|e| matches!(e, Event::Finished));

    assert!(
        session
            .seen
            .iter()
            .any(|e| matches!(e, Event::JobStarted { lines: n } if *n == lines.len()))
    );
    assert_eq!(session.acked(), lines.len());
    assert_eq!(
        session.stats.snapshot().lines,
        lines.len() + 3,
        "the job, and `$I`, `$#` and `$$` of the connection"
    );
    // 40 moves right, a row down, 40 back, a row down, 18 right: x = 9, y = 0.2.
    session.drain();
    let last = session.seen.iter().rev().find_map(|e| match e {
        Event::Status(status) => status.position,
        _ => None,
    });
    assert!(
        last.is_some_and(|(x, y, _)| (x - 9.0).abs() < 1e-6 && (y - 0.2).abs() < 1e-6),
        "{last:?}"
    );
}

#[test]
fn a_job_is_refused_while_the_machine_is_in_alarm_and_not_a_byte_of_it_is_sent() {
    let mut session = Session::new(
        Profile::laser(),
        Faults {
            alarm: true,
            ..Faults::default()
        },
    );
    let (_, state) = session.connected();
    assert_eq!(state, State::Alarm);

    session.start(&job(10));
    let refused = session.until(|e| matches!(e, Event::NotStarted { .. }));

    assert!(format!("{refused:?}").contains("Alarm"), "{refused:?}");
    assert_eq!(
        session.stats.snapshot().lines,
        3,
        "only `$I`, `$#` and `$$` of the connection"
    );
}

#[test]
fn nothing_is_unlocked_unless_it_is_asked_for_and_then_the_job_runs() {
    // Alarm, then `$X`, then the door state, then a soft reset, then idle: the laser.
    let faults = Faults {
        alarm: true,
        door_on_unlock: true,
        ..Faults::default()
    };
    let mut session = Session::new(Profile::laser(), faults);
    session.connected();
    session.start(&job(5));
    session.until(|e| matches!(e, Event::NotStarted { .. }));
    assert_eq!(session.stats.snapshot().resets, 0);

    assert!(session.driver.send(Command::Unlock));
    session.until(|e| matches!(e, Event::Unlocked));
    session.start(&job(20));
    session.until(|e| matches!(e, Event::Finished));

    assert_eq!(session.stats.snapshot().resets, 1);
}

#[test]
fn an_error_of_the_machine_in_the_middle_of_a_job_stops_it_and_resets_the_machine() {
    let mut session = Session::new(
        Profile::laser(),
        Faults {
            error_on_line: Some((30, 9)),
            ..Faults::default()
        },
    );
    session.connected();

    session.start(&job(100));
    let failed = session.until(|e| matches!(e, Event::Failed { .. }));

    assert!(format!("{failed:?}").contains("error:9"), "{failed:?}");
    let stats = session.stats.snapshot();
    assert!(stats.feed_holds >= 1 && stats.resets >= 1, "{stats:?}");
    session.idle();
}

#[test]
fn pause_holds_the_machine_and_resume_goes_on_to_the_end() {
    let mut session = Session::new(
        Profile::laser(),
        Faults {
            line_time: Duration::from_millis(20),
            ..Faults::default()
        },
    );
    session.connected();
    session.start(&job(100));
    session.until(|e| matches!(e, Event::Progress { acked, .. } if *acked >= 10));

    assert!(session.driver.send(Command::Pause));
    session.until(|e| matches!(e, Event::Status(s) if matches!(s.state, State::Hold(_))));
    thread::sleep(Duration::from_millis(100));
    let lines_when_held = session.stats.snapshot().lines;
    thread::sleep(Duration::from_millis(300));
    session.drain();

    assert_eq!(
        session.stats.snapshot().lines,
        lines_when_held,
        "nothing new is sent in a hold"
    );
    assert!(!session.seen.iter().any(|e| matches!(e, Event::Finished)));
    assert!(session.seen.iter().any(|e| matches!(e, Event::Paused)));

    assert!(session.driver.send(Command::Resume));
    session.until(|e| matches!(e, Event::Finished));
    let stats = session.stats.snapshot();
    assert_eq!((stats.feed_holds, stats.resumes), (1, 1));
}

#[test]
fn stop_holds_resets_and_leaves_the_machine_idle_with_the_job_unfinished() {
    let mut session = Session::new(
        Profile::laser(),
        Faults {
            line_time: Duration::from_millis(20),
            ..Faults::default()
        },
    );
    session.connected();
    let lines = job(200);
    session.start(&lines);
    session.until(|e| matches!(e, Event::Progress { acked, .. } if *acked >= 10));

    assert!(session.driver.send(Command::Stop));
    session.until(|e| matches!(e, Event::Stopped));

    let stats = session.stats.snapshot();
    assert!(stats.feed_holds >= 1 && stats.resets >= 1, "{stats:?}");
    assert!(stats.lines < lines.len(), "the job was not sent to the end");
    session.idle();
    assert!(!session.seen.iter().any(|e| matches!(e, Event::Finished)));
}

#[test]
fn stop_and_a_line_that_is_refused_end_the_air() {
    for (refused, slow) in [(None, 20), (Some((15, 20)), 0)] {
        let faults = Faults {
            line_time: Duration::from_millis(slow),
            error_on_line: refused,
            ..Faults::default()
        };
        let mut session = Session::new(Profile::laser(), faults);
        session.connected();
        let mut lines = job(200);
        lines.insert(0, "M8".to_string());
        session.start(&lines);
        if refused.is_none() {
            session.until(|e| matches!(e, Event::Progress { acked, .. } if *acked >= 5));
            assert!(session.stats.snapshot().air);
            assert!(session.driver.send(Command::Stop));
            session.until(|e| matches!(e, Event::Stopped));
        } else {
            session.until(|e| matches!(e, Event::Failed { .. }));
        }
        session.idle();
        assert!(!session.stats.snapshot().air, "refused: {refused:?}");
    }
}

#[test]
fn a_machine_that_hangs_up_is_lost_and_its_job_has_failed() {
    let mut session = Session::new(
        Profile::laser(),
        Faults {
            drop_after_lines: Some(10),
            ..Faults::default()
        },
    );
    session.connected();

    session.start(&job(100));
    session.until(|e| matches!(e, Event::Lost { .. }));

    assert!(
        session
            .seen
            .iter()
            .any(|e| matches!(e, Event::Failed { .. }))
    );
    thread::sleep(Duration::from_millis(200));
    assert!(!session.driver.send(Command::Stop), "the driver has ended");
}

#[test]
fn slow_acknowledgements_are_no_reason_to_give_up_while_the_machine_answers_the_status() {
    // A line takes 1 s, which is longer than the silence limit of 500 ms. The
    // replies come late, but `?` is answered at once, so the machine is alive.
    let config = Config {
        silence_limit: Duration::from_millis(500),
        ..config()
    };
    let mut session = Session::with(
        Profile::laser(),
        Faults {
            line_time: Duration::from_secs(1),
            ..Faults::default()
        },
        config,
    );
    session.connected();

    session.start(&["G21".to_string(), "M5".to_string()]);
    session.until(|e| matches!(e, Event::Finished));

    assert!(
        !session.seen.iter().any(|e| matches!(e, Event::Lost { .. })),
        "{:#?}",
        session.seen
    );
}

#[test]
fn a_machine_that_says_nothing_at_all_is_lost_after_the_silence_limit() {
    let mut session = Session::new(
        Profile::laser(),
        Faults {
            mute_after_lines: Some(5),
            ..Faults::default()
        },
    );
    session.connected();
    let started = Instant::now();

    session.start(&job(50));
    let lost = session.until(|e| matches!(e, Event::Lost { .. }));

    assert!(
        started.elapsed() < Duration::from_secs(5),
        "took {:?}",
        started.elapsed()
    );
    assert!(
        session
            .seen
            .iter()
            .any(|e| matches!(e, Event::Failed { .. }))
    );
    assert!(format!("{lost:?}").contains("silence"), "{lost:?}");
}

#[test]
fn a_line_that_cannot_fit_into_the_buffer_is_refused() {
    let mut session = Session::new(Profile::laser(), Faults::default());
    session.connected();

    session.start(&["G".repeat(200)]);

    session.until(|e| matches!(e, Event::NotStarted { .. }));
    assert_eq!(
        session.stats.snapshot().lines,
        3,
        "only `$I`, `$#` and `$$`"
    );
}

#[test]
fn a_second_job_is_refused_while_one_runs() {
    let mut session = Session::new(
        Profile::laser(),
        Faults {
            line_time: Duration::from_millis(10),
            ..Faults::default()
        },
    );
    session.connected();
    let first = job(50);
    session.start(&first);
    session.until(|e| is(e, &Event::JobStarted { lines: 0 }));

    session.start(&job(5));
    session.until(|e| matches!(e, Event::NotStarted { .. }));
    session.until(|e| matches!(e, Event::Finished));

    assert_eq!(session.acked(), first.len(), "only the first job ran");
}

#[test]
fn disconnect_ends_the_driver_without_touching_the_machine() {
    let mut session = Session::new(Profile::laser(), Faults::default());
    session.connected();

    assert!(session.driver.send(Command::Disconnect));

    let ended = session.events.recv_timeout(Duration::from_secs(3));
    assert!(matches!(ended, Err(RecvTimeoutError::Disconnected) | Ok(_)));
    thread::sleep(Duration::from_millis(100));
    assert!(!session.driver.send(Command::Stop));
    let stats = session.stats.snapshot();
    assert_eq!((stats.resets, stats.feed_holds), (0, 0));
    let _ = session.state_now();
}

fn position_now(session: &Session) -> Option<(f64, f64, f64)> {
    session.seen.iter().rev().find_map(|e| match e {
        Event::Status(status) => status.position,
        _ => None,
    })
}

fn jog(x: f64, y: f64) -> Command {
    Command::Jog {
        x,
        y,
        z: 0.0,
        feed: 3000.0,
        relative: true,
    }
}

#[test]
fn a_jog_moves_the_head_and_the_origin_is_set_where_it_stands() {
    let mut session = Session::new(Profile::laser(), Faults::default());
    session.connected();

    assert!(session.driver.send(jog(12.5, -3.0)));
    session.until(|e| matches!(e, Event::Status(s) if s.position == Some((12.5, -3.0, 0.0)) && s.state == State::Idle));

    assert!(session.driver.send(Command::SetOrigin));
    session.until(|e| is(e, &Event::OriginSet));
    session.until(|e| *e == Event::Offset((12.5, -3.0, 0.0)));

    // To the work zero again from somewhere else, with an absolute jog.
    assert!(session.driver.send(jog(5.0, 5.0)));
    session.until(|e| matches!(e, Event::Status(s) if s.position == Some((17.5, 2.0, 0.0))));
    assert!(session.driver.send(Command::Jog {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        feed: 3000.0,
        relative: false
    }));
    session.until(|e| matches!(e, Event::Status(s) if s.position == Some((12.5, -3.0, 0.0))));
    assert!(
        !session
            .seen
            .iter()
            .any(|e| matches!(e, Event::Rejected { .. })),
        "{:#?}",
        session.seen
    );
}

#[test]
fn a_job_in_absolute_positions_ends_where_it_says_from_the_origin() {
    let mut session = Session::new(Profile::laser(), Faults::default());
    session.connected();
    session.driver.send(jog(100.0, 50.0));
    session.until(|e| matches!(e, Event::Status(s) if s.position == Some((100.0, 50.0, 0.0)) && s.state == State::Idle));
    session.driver.send(Command::SetOrigin);
    session.until(|e| is(e, &Event::OriginSet));

    let lines: Vec<String> = [
        "G21",
        "G90",
        "G54",
        "M4 S0",
        "G0 X5 Y5",
        "G1 X15 S800 F600",
        "G1 Y-2",
        "M5",
    ]
    .map(String::from)
    .to_vec();
    session.start(&lines);
    session.until(|e| is(e, &Event::Finished));

    assert_eq!(position_now(&session), Some((115.0, 48.0, 0.0)));
}

#[test]
fn a_jog_is_cancelled_when_the_button_is_let_go() {
    let faults = Faults {
        line_time: Duration::from_millis(300),
        ..Faults::default()
    };
    let mut session = Session::new(Profile::laser(), faults);
    session.connected();

    for _ in 0..4 {
        session.driver.send(jog(10.0, 0.0));
    }
    session.until(|e| matches!(e, Event::Status(s) if s.state == State::Other("Jog".to_string())));
    session.driver.send(Command::JogCancel);
    session.until(|e| matches!(e, Event::Status(s) if s.state == State::Idle));

    let (x, _, _) = position_now(&session).unwrap();
    assert!(x < 40.0, "the head went all the way: {x}");
    // Still idle a while later: nothing of the jog is left.
    thread::sleep(Duration::from_millis(400));
    session.drain();
    assert_eq!(session.state_now(), Some(State::Idle));
    assert_eq!(position_now(&session).unwrap().0, x);
}

#[test]
fn the_origin_and_a_jog_are_refused_when_the_machine_is_not_ready_for_them() {
    let alarm = Faults {
        alarm: true,
        ..Faults::default()
    };
    let mut locked = Session::new(Profile::laser(), alarm);
    locked.connected();
    locked.driver.send(Command::SetOrigin);
    locked.until(|e| matches!(e, Event::Rejected { .. }));
    locked.driver.send(jog(1.0, 0.0));
    locked.until(|e| matches!(e, Event::Rejected { .. }));
    assert!(!locked.seen.iter().any(|e| is(e, &Event::OriginSet)));
    assert_eq!(
        locked.stats.snapshot().lines,
        3,
        "only `$I`, `$#` and `$$` of the handshake reached the machine"
    );

    // While a job runs.
    let slow = Faults {
        line_time: Duration::from_millis(20),
        ..Faults::default()
    };
    let mut busy = Session::new(Profile::laser(), slow);
    busy.connected();
    busy.start(&job(200));
    busy.until(|e| is(e, &Event::JobStarted { lines: 0 }));
    busy.driver.send(jog(1.0, 0.0));
    busy.until(|e| matches!(e, Event::Rejected { .. }));
    busy.driver.send(Command::SetOrigin);
    let before = busy.seen.len();
    busy.until(|e| matches!(e, Event::Rejected { .. }));
    assert!(busy.seen.len() > before);
    busy.driver.send(Command::Stop);
    busy.until(|e| is(e, &Event::Stopped));
}

#[test]
fn an_error_of_the_machine_to_a_jog_is_reported() {
    // The machine answers its fourth line, the jog, with an error (`$I`, `$#` and `$$` come first).
    let faults = Faults {
        error_on_line: Some((4, 15)),
        ..Faults::default()
    };
    let mut session = Session::new(Profile::laser(), faults);
    session.connected();

    session.driver.send(jog(1.0, 0.0));

    let event = session.until(|e| matches!(e, Event::Rejected { .. }));
    assert!(matches!(event, Event::Rejected { reason } if reason.contains("error:15")));
}

fn at_zero(e: &Event) -> bool {
    matches!(e, Event::Status(s) if s.position == Some((0.0, 0.0, 0.0)) && s.state == State::Idle)
}

#[test]
fn homing_takes_the_head_to_the_zero_of_the_machine() {
    let mut session = Session::new(Profile::mill(), Faults::default());
    session.connected();
    session.driver.send(jog(10.0, 5.0));
    session.until(|e| matches!(e, Event::Status(s) if s.position == Some((10.0, 5.0, 0.0)) && s.state == State::Idle));

    session.driver.send(Command::Home);

    session.until(|e| is(e, &Event::Homed));
    session.until(at_zero);
    assert!(
        !session
            .seen
            .iter()
            .any(|e| matches!(e, Event::Rejected { .. } | Event::Alarm(_)))
    );
}

#[test]
fn homing_clears_the_lock_of_a_machine_that_starts_in_alarm() {
    let alarm = Faults {
        alarm: true,
        ..Faults::default()
    };
    let mut session = Session::new(Profile::mill(), alarm);
    assert_eq!(session.connected().1, State::Alarm);

    session.driver.send(Command::Home);

    session.until(|e| is(e, &Event::Homed));
    session.until(|e| matches!(e, Event::Status(s) if s.state == State::Idle));
}

#[test]
fn a_machine_that_is_silent_while_it_homes_is_not_taken_as_lost() {
    // Homing takes longer than the silence that loses a machine (a second in these tests), and
    // GRBL answers nothing during it, not even `?`.
    let slow = Faults {
        line_time: Duration::from_millis(1800),
        ..Faults::default()
    };
    let mut session = Session::new(Profile::mill(), slow);
    session.connected();

    session.driver.send(Command::Home);

    session.until(|e| is(e, &Event::Homed));
    assert!(
        !session.seen.iter().any(|e| matches!(e, Event::Lost { .. })),
        "{:#?}",
        session.seen
    );
    // And after it the silence counts again: the machine is still there.
    thread::sleep(Duration::from_millis(1200));
    session.driver.send(jog(1.0, 0.0));
    session.until(|e| matches!(e, Event::Status(s) if s.position == Some((1.0, 0.0, 0.0))));
}

#[test]
fn homing_that_finds_no_switch_ends_in_an_alarm_that_is_reported() {
    let no_switches = Faults {
        home_fails: true,
        ..Faults::default()
    };
    let mut session = Session::new(Profile::laser(), no_switches);
    session.connected();

    session.driver.send(Command::Home);

    session.until(|e| *e == Event::Alarm(9));
    session.until(|e| matches!(e, Event::Status(s) if s.state == State::Alarm));
    assert!(!session.seen.iter().any(|e| is(e, &Event::Homed)));
}

#[test]
fn homing_is_stopped_by_stop_and_refused_while_a_job_runs() {
    let slow = Faults {
        line_time: Duration::from_millis(3000),
        ..Faults::default()
    };
    let mut session = Session::new(Profile::mill(), slow);
    session.connected();
    session.driver.send(Command::Home);
    thread::sleep(Duration::from_millis(200));

    session.driver.send(Command::Stop);

    // The driver is still there after the reset, and the homing never ends.
    session.driver.send(jog(1.0, 0.0));
    session.until(|e| matches!(e, Event::Status(s) if s.position == Some((1.0, 0.0, 0.0))));
    assert_eq!(session.stats.snapshot().resets, 1);
    assert!(
        !session
            .seen
            .iter()
            .any(|e| is(e, &Event::Homed) || matches!(e, Event::Lost { .. })),
        "{:#?}",
        session.seen
    );

    let busy_faults = Faults {
        line_time: Duration::from_millis(20),
        ..Faults::default()
    };
    let mut busy = Session::new(Profile::mill(), busy_faults);
    busy.connected();
    busy.start(&job(200));
    busy.until(|e| is(e, &Event::JobStarted { lines: 0 }));
    busy.driver.send(Command::Home);
    busy.until(|e| matches!(e, Event::Rejected { .. }));
    busy.driver.send(Command::Stop);
    busy.until(|e| is(e, &Event::Stopped));
}

#[test]
fn an_alarm_during_a_job_fails_the_job_and_says_which_alarm_it_is() {
    // The machine hits a limit switch at its 20th line (the first are `$I`, `$#` and `$$`).
    let limit = Faults {
        alarm_on_line: Some((20, 1)),
        ..Faults::default()
    };
    let mut session = Session::new(Profile::mill(), limit);
    session.connected();

    session.start(&job(200));

    session.until(|e| *e == Event::Alarm(1));
    let failed = session.until(|e| matches!(e, Event::Failed { .. }));
    assert!(matches!(failed, Event::Failed { reason } if reason.contains("alarm 1")));
    assert!(
        session.stats.snapshot().lines < 150,
        "the job went on after the alarm"
    );
}

#[test]
fn the_tool_is_jogged_in_z_and_its_zero_is_set_by_hand() {
    let mut session = Session::new(Profile::mill(), Faults::default());
    session.connected();

    assert!(session.driver.send(Command::Jog {
        x: 0.0,
        y: 0.0,
        z: -7.5,
        feed: 600.0,
        relative: true,
    }));
    session.until(|e| matches!(e, Event::Status(s) if s.position == Some((0.0, 0.0, -7.5)) && s.state == State::Idle));

    assert!(session.driver.send(Command::SetZ(0.0)));
    session.until(|e| is(e, &Event::ZSet));
    session.until(|e| *e == Event::Offset((0.0, 0.0, -7.5)));

    // Going to the origin keeps the height: an absolute jog sends no Z.
    assert!(session.driver.send(jog(5.0, 5.0)));
    session.until(|e| matches!(e, Event::Status(s) if s.position == Some((5.0, 5.0, -7.5))));
    assert!(session.driver.send(Command::Jog {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        feed: 3000.0,
        relative: false,
    }));
    session.until(|e| matches!(e, Event::Status(s) if s.position == Some((0.0, 0.0, -7.5)) && s.state == State::Idle));
}

#[test]
fn the_probe_makes_the_touch_the_thickness_of_the_plate_above_the_zero() {
    let mut session = Session::new(Profile::mill(), Faults::default());
    session.connected();
    // The height is known only from a report with the offset.
    session.until(|e| matches!(e, Event::Offset(_)));

    assert!(session.driver.send(Command::Probe {
        travel: 25.0,
        feed: 60.0,
        plate: 15.0,
    }));
    session.until(|e| is(e, &Event::ZSet));
    // The plate is 10 mm under the tool, and the tool stands on it: 15 mm above the zero, which
    // is 25 mm under where the tool started.
    let touch = -machine::fake::PLATE_BELOW;
    session.until(|e| *e == Event::Offset((0.0, 0.0, touch - 15.0)));
    assert!(
        !session
            .seen
            .iter()
            .any(|e| matches!(e, Event::Rejected { .. })),
        "{:#?}",
        session.seen
    );
}

#[test]
fn a_probe_that_touches_nothing_ends_in_the_alarm_and_says_so() {
    let faults = Faults {
        probe_misses: true,
        ..Faults::default()
    };
    let mut session = Session::new(Profile::mill(), faults);
    session.connected();
    session.until(|e| matches!(e, Event::Offset(_)));

    assert!(session.driver.send(Command::Probe {
        travel: 25.0,
        feed: 60.0,
        plate: 15.0,
    }));
    session.until(|e| *e == Event::Alarm(5));
    session
        .until(|e| matches!(e, Event::Rejected { reason } if reason.contains("touched nothing")));
    assert!(!session.seen.iter().any(|e| is(e, &Event::ZSet)));
}

#[test]
fn a_faster_feed_ends_a_job_sooner_and_a_stop_puts_it_back() {
    let faults = || Faults {
        real_time: true,
        ..Faults::default()
    };
    // 40 mm at 600 mm/min are 4 s.
    let lines: Vec<String> = ["G21 G90", "G1 F600 X20", "X40"].map(String::from).into();
    let mut session = Session::new(Profile::laser(), faults());
    session.connected();
    let begin = Instant::now();
    session.start(&lines);
    session.until(|e| matches!(e, Event::JobStarted { .. }));
    for _ in 0..10 {
        session.driver.send(Command::AdjustFeed(10));
    }
    session.until(|e| {
        *e == Event::Adjusted {
            feed: 200,
            power: 100,
        }
    });
    session.until(|e| *e == Event::Finished);
    let took = begin.elapsed().as_secs_f64();
    assert!((1.9..3.2).contains(&took), "{took}");

    session.start(&lines);
    session.until(|e| {
        *e == Event::Adjusted {
            feed: 100,
            power: 100,
        }
    });
    session.driver.send(Command::AdjustPower(-10));
    session.until(|e| {
        *e == Event::Adjusted {
            feed: 100,
            power: 90,
        }
    });
    session.driver.send(Command::Stop);
    session.until(|e| {
        *e == Event::Adjusted {
            feed: 100,
            power: 100,
        }
    });
}
