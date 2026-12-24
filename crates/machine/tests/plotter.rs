//! The driver of the plotter on a plotter made of software, which has a small memory, no flow
//! control and no voice.

use machine::driver::{Command, Driver, Event, Lost};
use machine::fake::plotter::{FakePlotter, PlotterProfile, PlotterStats};
use machine::hpgl::{Config, connect, move_time, target};
use machine::status::State;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

/// A zigzag of `moves` cuts, each 10 mm long.
fn zigzag(moves: usize) -> Vec<String> {
    let mut lines = vec!["IN;".to_string(), "PU0,0;".to_string()];
    for i in 1..=moves {
        lines.push(format!("PD{},{};", i * 400, (i % 2) * 40));
    }
    lines.push(format!("PU{},{};", moves * 400, (moves % 2) * 40));
    lines
}

fn plotter(profile: PlotterProfile, speed: f64) -> (Driver, Receiver<Event>, PlotterStats) {
    let (port, stats) = FakePlotter::spawn(profile);
    let config = Config {
        speed,
        ..Config::default()
    };
    let (driver, events) = connect(port, config);
    (driver, events, stats)
}

/// The events until one that `what` accepts, which is the last of them.
fn until(events: &Receiver<Event>, what: impl Fn(&Event) -> bool) -> Vec<Event> {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut seen = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let event = events
            .recv_timeout(left)
            .unwrap_or_else(|_| panic!("the event did not come, only {seen:?}"));
        let done = what(&event);
        seen.push(event);
        if done {
            return seen;
        }
    }
}

/// Waits until the plotter has carried out `count` commands.
fn carried_out(stats: &PlotterStats, count: usize) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while stats.snapshot().commands.len() < count {
        assert!(Instant::now() < deadline, "{:?}", stats.snapshot());
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn connecting_sends_nothing_and_the_plotter_is_idle_with_no_position() {
    let (driver, events, stats) = plotter(PlotterProfile::default(), 100.0);

    let seen = until(&events, |e| matches!(e, Event::Connected { .. }));

    let Event::Connected { version, status } = &seen[0] else {
        panic!("{seen:?}");
    };
    assert_eq!(*version, None);
    assert_eq!(status.state, State::Idle);
    assert_eq!(status.position, None);
    std::thread::sleep(Duration::from_millis(100));
    assert!(stats.snapshot().commands.is_empty());
    driver.send(Command::Disconnect);
    driver.join();
}

#[test]
fn a_whole_job_is_carried_out_in_order_and_the_small_memory_never_overflows() {
    let profile = PlotterProfile {
        speed: 2000.0,
        memory: 128,
        drop_after: None,
    };
    let (driver, events, stats) = plotter(profile, 2000.0);
    let job = zigzag(60);

    driver.send(Command::Start(job.clone()));
    let seen = until(&events, |e| matches!(e, Event::Finished));

    assert!(seen.contains(&Event::JobStarted { lines: job.len() }));
    assert!(seen.contains(&Event::Progress {
        acked: job.len(),
        total: job.len()
    }));
    carried_out(&stats, job.len());
    let plotter = stats.snapshot();
    assert_eq!(plotter.commands, job);
    assert!(!plotter.overflowed, "peak {}", plotter.peak);
    // The pace keeps the memory nearly empty: a few commands at most.
    assert!(plotter.peak <= 64, "peak {}", plotter.peak);
    // And the plotter is said to be idle again.
    let after = until(&events, |e| matches!(e, Event::Status(_)));
    assert!(matches!(after.last(), Some(Event::Status(s)) if s.state == State::Idle));
}

#[test]
fn a_speed_that_is_higher_than_that_of_the_plotter_overflows_its_memory() {
    // What happens when the setting does not match the panel, and why the pace matters.
    let profile = PlotterProfile {
        speed: 200.0,
        memory: 128,
        drop_after: None,
    };
    let (driver, events, stats) = plotter(profile, 20_000.0);

    driver.send(Command::Start(zigzag(60)));
    until(&events, |e| matches!(e, Event::Finished));

    assert!(stats.snapshot().overflowed);
}

#[test]
fn a_new_pace_holds_from_the_next_job_on() {
    let profile = PlotterProfile {
        memory: 60,
        speed: 200.0,
        ..PlotterProfile::default()
    };
    let (driver, events, stats) = plotter(profile, 2000.0);
    driver.send(Command::Pace {
        speed: 200.0,
        tool_time: Duration::ZERO,
    });
    let start = Instant::now();
    driver.send(Command::Start(zigzag(20)));
    until(&events, |e| matches!(e, Event::Finished));
    // 20 moves of 10 mm.
    assert!(start.elapsed() >= Duration::from_millis(950));
    assert!(!stats.snapshot().overflowed);
}

#[test]
fn the_wait_after_a_command_is_the_length_of_its_move_at_the_speed() {
    // The first move of the job in the log of the real plotter: 321 mm from the origin.
    let time = move_time((0, 0), (2002, 12698), 101.6);
    assert!((time.as_secs_f64() - 3.163).abs() < 0.005, "{time:?}");
    // A cut of 577 units (14.4 mm).
    let time = move_time((14278, 20339), (14855, 20350), 101.6);
    assert!((time.as_secs_f64() - 0.142).abs() < 0.002, "{time:?}");
    assert_eq!(move_time((5, 5), (5, 5), 100.0), Duration::ZERO);
}

#[test]
fn the_wait_has_the_time_of_the_tool_when_it_goes_up_or_down() {
    // Twenty short lines of a fill: the tool goes down and up forty times.
    let mut lines = vec!["IN;".to_string()];
    for i in 0..20 {
        lines.push(format!("PU0,{};", i * 4));
        lines.push(format!("PD4,{};", i * 4));
    }
    lines.push("PU4,76;".to_string());
    let time = |tool_time| {
        let (port, _) = FakePlotter::spawn(PlotterProfile::default());
        let config = Config {
            speed: 100.0,
            tool_time,
            ..Config::default()
        };
        let (driver, events) = connect(port, config);
        let started = Instant::now();
        driver.send(Command::Start(lines.clone()));
        until(&events, |e| matches!(e, Event::Finished));
        started.elapsed()
    };

    // Forty changes of the tool at 25 ms: the job is never sent faster than that, which is what
    // keeps the driver from getting ahead of the plotter. A coarse timer, as that of Windows, only
    // makes every wait longer, so the upper bound is loose.
    let with = time(Duration::from_millis(25));
    assert!(with >= Duration::from_millis(990), "{with:?}");
    assert!(with < Duration::from_secs(4), "{with:?}");
    assert!(
        time(Duration::ZERO) < with,
        "the time of the tool made no difference"
    );
}

#[test]
fn the_start_of_a_real_job_is_hpgl_that_the_plotter_takes() {
    let text = include_str!("data/sk870t-start.hpgl");
    let job: Vec<String> = text.lines().map(str::to_string).collect();
    assert_eq!(job[0], "IN;");
    assert!(job[1..].iter().all(|line| target(line).is_some()));
    assert_eq!(target("PU2002,12698;"), Some((2002, 12698)));
    assert_eq!(target("IN;"), None);

    let profile = PlotterProfile {
        speed: 20_000.0,
        ..PlotterProfile::default()
    };
    let (driver, events, stats) = plotter(profile, 20_000.0);
    driver.send(Command::Start(job.clone()));
    until(&events, |e| matches!(e, Event::Finished));
    carried_out(&stats, job.len());

    assert_eq!(stats.snapshot().commands, job);
}

#[test]
fn a_stop_ends_the_sending_and_lifts_the_tool() {
    let profile = PlotterProfile {
        speed: 400.0,
        ..PlotterProfile::default()
    };
    let (driver, events, stats) = plotter(profile, 400.0);
    let job = zigzag(200);

    driver.send(Command::Start(job.clone()));
    carried_out(&stats, 5);
    driver.send(Command::Stop);
    let seen = until(&events, |e| matches!(e, Event::Stopped));
    assert!(!seen.contains(&Event::Finished));

    // The plotter ends what it has got, and the last of it is the tool going up in its place.
    std::thread::sleep(Duration::from_millis(300));
    let commands = stats.snapshot().commands;
    assert!(commands.len() < job.len(), "{}", commands.len());
    let (last, before) = (&commands[commands.len() - 1], &commands[commands.len() - 2]);
    assert!(last.starts_with("PU"), "{last}");
    assert_eq!(target(last), target(before));
    assert_eq!(commands[..commands.len() - 1], job[..commands.len() - 1]);

    // A new job can start.
    driver.send(Command::Start(zigzag(2)));
    until(&events, |e| matches!(e, Event::Finished));
}

#[test]
fn a_pause_holds_the_sending_until_it_is_resumed() {
    let profile = PlotterProfile {
        speed: 400.0,
        ..PlotterProfile::default()
    };
    let (driver, events, stats) = plotter(profile, 400.0);
    let job = zigzag(30);

    driver.send(Command::Start(job.clone()));
    carried_out(&stats, 5);
    driver.send(Command::Pause);
    until(&events, |e| matches!(e, Event::Paused));
    std::thread::sleep(Duration::from_millis(150));
    let held = stats.snapshot().commands.len();
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(stats.snapshot().commands.len(), held);
    assert!(held < job.len());

    driver.send(Command::Resume);
    let seen = until(&events, |e| matches!(e, Event::Finished));
    assert!(seen.contains(&Event::Resumed));
    carried_out(&stats, job.len());
    assert_eq!(stats.snapshot().commands, job);
}

#[test]
fn a_line_that_breaks_during_a_job_fails_the_job_and_loses_the_machine() {
    let profile = PlotterProfile {
        speed: 2000.0,
        drop_after: Some(5),
        ..PlotterProfile::default()
    };
    let (driver, events, _stats) = plotter(profile, 2000.0);

    driver.send(Command::Start(zigzag(60)));
    let seen = until(&events, |e| matches!(e, Event::Lost { .. }));

    assert!(seen.iter().any(|e| matches!(e, Event::Failed { .. })));
    assert!(matches!(
        seen.last(),
        Some(Event::Lost {
            why: Lost::Broken,
            ..
        })
    ));
    driver.join();
}

#[test]
fn what_only_the_panel_can_do_is_refused_with_a_reason() {
    let (driver, events, stats) = plotter(PlotterProfile::default(), 100.0);
    let commands = [
        Command::SetOrigin,
        Command::Unlock,
        Command::Home,
        Command::Jog {
            x: 1.0,
            y: 0.0,
            z: 0.0,
            feed: 600.0,
            relative: true,
        },
    ];

    for command in commands {
        driver.send(command);
        let seen = until(&events, |e| matches!(e, Event::Rejected { .. }));
        assert!(
            matches!(seen.last(), Some(Event::Rejected { reason }) if reason.contains("panel"))
        );
    }
    assert!(stats.snapshot().commands.is_empty());
}

#[test]
fn a_running_job_says_where_the_head_should_be() {
    let (driver, events, _stats) = plotter(PlotterProfile::default(), 100.0);

    // 100 mm along x, which take a second.
    driver.send(Command::Start(vec!["PU4000,0;".to_string()]));
    let seen = until(&events, |e| matches!(e, Event::Finished));

    let at: Vec<f64> = seen
        .iter()
        .filter_map(|e| match e {
            Event::Status(s) => s.position.map(|p| p.0),
            _ => None,
        })
        .collect();
    assert!(at.len() >= 3 && at.is_sorted(), "{at:?}");
    assert!(at[0] > 5.0 && at[0] < 60.0, "{at:?}");
    assert!(at.iter().all(|x| *x <= 100.0), "{at:?}");
}
