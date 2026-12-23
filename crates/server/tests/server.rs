//! The server in the same process, the fake device and a real WebSocket client.

mod common;

use common::*;
use futures_util::SinkExt;
use server::config::Config;
use server::protocol::*;

#[tokio::test]
async fn the_first_messages_are_hello_and_the_state() {
    let address = start(true).await;
    let mut client = Client::connect(address).await;

    assert_eq!(
        client.next().await,
        ServerMessage::Hello {
            protocol: PROTOCOL_VERSION,
            server: format!("rezik {}", env!("CARGO_PKG_VERSION")),
            problem: None,
        }
    );
    assert_eq!(
        client.next().await,
        ServerMessage::State {
            snapshot: Snapshot::default()
        }
    );
}

#[tokio::test]
async fn the_fake_ports_are_listed_only_when_they_are_allowed() {
    for (fake, listed) in [(true, true), (false, false)] {
        let address = start(fake).await;
        let mut client = Client::connect(address).await;

        client.send(ClientMessage::ListPorts).await;
        let ports = loop {
            if let ServerMessage::Ports { ports } = client.next().await {
                break ports;
            }
        };

        assert_eq!(
            ports.contains(&"fake:laser".to_string()),
            listed,
            "{ports:?}"
        );
        assert_eq!(
            ports.contains(&"fake:mill".to_string()),
            listed,
            "{ports:?}"
        );
    }
}

#[tokio::test]
async fn connecting_shows_the_version_and_the_state_of_the_machine() {
    let address = start(true).await;
    let mut client = Client::connect(address).await;

    client
        .send(ClientMessage::Connect {
            port: "fake:laser".to_string(),
        })
        .await;
    let snapshot = client
        .state_until(|s| matches!(s.connection, Connection::Connected { .. }))
        .await;

    let Connection::Connected { port, version } = snapshot.connection else {
        unreachable!()
    };
    assert_eq!(port, "fake:laser");
    assert!(version.is_some_and(|v| v.contains("1.5C")));
    // The state of the machine comes with the connection.
    assert_eq!(snapshot.status.unwrap().state, "Idle");
}

#[tokio::test]
async fn a_fake_machine_is_refused_unless_the_server_was_told_to_offer_one() {
    let address = start(false).await;
    let mut client = Client::connect(address).await;

    client
        .send(ClientMessage::Connect {
            port: "fake:laser".to_string(),
        })
        .await;

    assert!(client.error().await.contains("fake"));
}

#[tokio::test]
async fn a_server_of_fake_machines_never_opens_a_real_port() {
    let address = start(true).await;
    let mut client = Client::connect(address).await;

    client
        .send(ClientMessage::Connect {
            port: "/dev/null".to_string(),
        })
        .await;

    assert!(client.error().await.contains("only fake machines"));
}

#[tokio::test]
async fn a_drawing_goes_from_the_toolpath_to_the_machine_and_ends() {
    let address = start(true).await;
    let mut client = Client::connect(address).await;
    client.connect_machine("fake:laser").await;
    client.set_origin().await;
    let (bytes, lines) = square();

    client.upload(bytes).await;
    // The client that uploaded is told that it is done, with the number of lines of the G-code.
    assert_eq!(client.uploaded().await, lines as u32);
    let loaded = client
        .state_until(|s| matches!(s.job, Job::Loaded { .. }))
        .await;
    assert_eq!(
        loaded.job,
        Job::Loaded {
            lines: lines as u32
        }
    );

    client.send(ClientMessage::Start).await;
    let finished = client.state_until(|s| s.job == Job::Finished).await;

    assert_eq!(finished.status.unwrap().state, "Idle");
    assert!(
        client.seen.iter().any(|m| matches!(m, ServerMessage::State { snapshot } if matches!(snapshot.job, Job::Running { total, .. } if total == lines as u32))),
        "{:#?}",
        client.seen
    );
}

#[tokio::test]
async fn an_upload_is_answered_each_time_also_when_the_state_stays_the_same() {
    let address = start(true).await;
    let mut client = Client::connect(address).await;
    let (bytes, lines) = square();

    for _ in 0..2 {
        client.upload(bytes.clone()).await;
        assert_eq!(client.uploaded().await, lines as u32);
    }
}

#[tokio::test]
async fn commands_that_cannot_be_carried_out_are_errors_and_change_nothing() {
    let address = start(true).await;
    let mut client = Client::connect(address).await;
    let (bytes, _) = square();

    client.send(ClientMessage::Start).await;
    assert!(client.error().await.contains("no job"));

    client.upload(vec![1, 2, 3]).await;
    assert!(client.error().await.contains("toolpath"));

    client.upload(bytes).await;
    client
        .state_until(|s| matches!(s.job, Job::Loaded { .. }))
        .await;
    client.send(ClientMessage::Start).await;
    assert!(client.error().await.contains("not connected"));

    for message in [
        ClientMessage::Pause,
        ClientMessage::Resume,
        ClientMessage::Stop,
        ClientMessage::Unlock,
    ] {
        client.send(message).await;
        assert!(client.error().await.contains("not connected"));
    }
    client
        .send(ClientMessage::Connect {
            port: "/dev/nothing-here".to_string(),
        })
        .await;
    client.error().await;
    assert!(matches!(
        client.seen.iter().rev().find_map(|m| match m {
            ServerMessage::State { snapshot } => Some(snapshot.job.clone()),
            _ => None,
        }),
        Some(Job::Loaded { .. })
    ));
}

#[tokio::test]
async fn a_job_cannot_be_replaced_or_started_twice_while_it_runs() {
    let address = start(true).await;
    let mut client = Client::connect(address).await;
    client.connect_machine("fake:laser?line_ms=100").await;
    client.set_origin().await;
    let (bytes, _) = square();
    client.upload(bytes.clone()).await;
    client
        .state_until(|s| matches!(s.job, Job::Loaded { .. }))
        .await;
    client.send(ClientMessage::Start).await;
    client
        .state_until(|s| matches!(s.job, Job::Running { .. }))
        .await;

    client.upload(bytes).await;
    assert!(client.error().await.contains("running"));
    client.send(ClientMessage::Start).await;
    assert!(client.error().await.contains("running"));
    client.send(ClientMessage::Disconnect).await;
    assert!(client.error().await.contains("running"));

    client.state_until(|s| s.job == Job::Finished).await;
}

#[tokio::test]
async fn a_job_goes_on_when_the_client_leaves_and_a_new_client_is_told_where_it_is() {
    let address = start(true).await;
    let mut first = Client::connect(address).await;
    first.connect_machine("fake:laser?line_ms=100").await;
    first.set_origin().await;
    let (bytes, lines) = square();
    first.upload(bytes).await;
    first
        .state_until(|s| matches!(s.job, Job::Loaded { .. }))
        .await;
    first.send(ClientMessage::Start).await;
    first
        .state_until(|s| matches!(s.job, Job::Running { .. }))
        .await;

    drop(first);

    let mut second = Client::connect(address).await;
    assert!(matches!(second.next().await, ServerMessage::Hello { .. }));
    let ServerMessage::State { snapshot } = second.next().await else {
        panic!("no state after Hello")
    };
    assert!(
        matches!(snapshot.connection, Connection::Connected { .. }),
        "{snapshot:?}"
    );
    assert!(
        matches!(snapshot.job, Job::Running { total, .. } if total == lines as u32)
            || snapshot.job == Job::Finished,
        "{snapshot:?}"
    );
    second.state_until(|s| s.job == Job::Finished).await;
}

#[tokio::test]
async fn every_client_sees_the_same_state() {
    let address = start(true).await;
    let mut first = Client::connect(address).await;
    let mut second = Client::connect(address).await;

    first.connect_machine("fake:laser").await;
    first.set_origin().await;

    let snapshot = second
        .state_until(|s| matches!(s.connection, Connection::Connected { .. }))
        .await;
    assert!(
        matches!(snapshot.connection, Connection::Connected { port, .. } if port == "fake:laser")
    );
}

#[tokio::test]
async fn the_feed_and_the_power_are_changed_in_a_job_and_the_next_one_starts_at_100() {
    let mut client = Client::connect(start(true).await).await;
    client.connect_machine("fake:laser?line_ms=150").await;
    client.set_origin().await;
    client.send(ClientMessage::AdjustFeed { by: 10 }).await;
    assert!(client.error().await.contains("no job is running"));
    client.upload(square().0).await;
    client.uploaded().await;
    client.send(ClientMessage::Start).await;
    client
        .state_until(|s| matches!(s.job, Job::Running { .. }))
        .await;

    client.send(ClientMessage::AdjustFeed { by: 10 }).await;
    client.send(ClientMessage::AdjustPower { by: -10 }).await;
    client
        .state_until(|s| (s.feed_percent, s.power_percent) == (110, 90))
        .await;
    client.send(ClientMessage::AdjustFeed { by: 7 }).await;
    assert!(client.error().await.contains("7 %"));
    client.send(ClientMessage::AdjustPower { by: 0 }).await;
    client
        .state_until(|s| (s.feed_percent, s.power_percent) == (110, 100))
        .await;
    client.state_until(|s| s.job == Job::Finished).await;

    client.send(ClientMessage::Start).await;
    let state = client
        .state_until(|s| matches!(s.job, Job::Running { .. }))
        .await;
    assert_eq!((state.feed_percent, state.power_percent), (100, 100));
}

#[tokio::test]
async fn pause_resume_and_stop_show_in_the_state() {
    let address = start(true).await;
    let mut client = Client::connect(address).await;
    client.connect_machine("fake:laser?line_ms=150").await;
    client.set_origin().await;
    let (bytes, _) = square();
    client.upload(bytes).await;
    client
        .state_until(|s| matches!(s.job, Job::Loaded { .. }))
        .await;

    client.send(ClientMessage::Start).await;
    client
        .state_until(|s| matches!(s.job, Job::Running { .. }))
        .await;
    client.send(ClientMessage::Pause).await;
    client
        .state_until(|s| matches!(s.job, Job::Running { paused: true, .. }))
        .await;
    client.send(ClientMessage::Resume).await;
    client
        .state_until(|s| matches!(s.job, Job::Running { paused: false, .. }))
        .await;
    client.state_until(|s| s.job == Job::Finished).await;

    client.send(ClientMessage::Start).await;
    client
        .state_until(|s| matches!(s.job, Job::Running { .. }))
        .await;
    client.send(ClientMessage::Stop).await;
    let stopped = client.state_until(|s| s.job == Job::Stopped).await;
    assert!(matches!(stopped.connection, Connection::Connected { .. }));
}

#[tokio::test]
async fn a_machine_that_hangs_up_is_reported_as_lost_and_can_be_connected_again() {
    let address = start(true).await;
    let mut client = Client::connect(address).await;
    client.connect_machine("fake:laser?drop=6").await;
    client.set_origin().await;
    let (bytes, _) = square();
    client.upload(bytes).await;
    client
        .state_until(|s| matches!(s.job, Job::Loaded { .. }))
        .await;

    client.send(ClientMessage::Start).await;
    // Both are said: the machine is lost, and the job that was running has failed, with the reason.
    // (On the real laser, with a pulled cable, the user saw only the failed job and asked.)
    let lost = client
        .state_until(|s| {
            matches!(s.connection, Connection::Lost { .. }) && matches!(s.job, Job::Failed { .. })
        })
        .await;
    let (
        Connection::Lost {
            reason: why_lost,
            fault,
        },
        Job::Failed { reason: why_failed },
    ) = (&lost.connection, &lost.job)
    else {
        unreachable!()
    };
    // Which comes first depends on the timing: the end of the line when reading ("closed the
    // connection") or a failed write ("broken pipe"). Both say the truth.
    assert!(!why_lost.is_empty());
    assert_eq!(why_lost, why_failed);
    // Either way the line itself failed, and a client says so in the language of the user.
    assert_eq!(*fault, Fault::LineBroken);
    assert_eq!(lost.status, None, "no state of a machine that is gone");

    client.connect_machine("fake:laser").await;
}

/// The position of the head from the work zero, when the machine has said it.
fn work(snapshot: &Snapshot) -> Option<(f64, f64, f64)> {
    snapshot.status.as_ref()?.work_position
}

fn idle_at(x: f64, y: f64) -> impl Fn(&Snapshot) -> bool {
    move |s| {
        s.status
            .as_ref()
            .is_some_and(|status| status.state == "Idle" && status.position == Some((x, y, 0.0)))
    }
}

#[tokio::test]
async fn a_job_starts_only_after_the_origin_was_set_in_this_connection() {
    let address = start(true).await;
    let mut client = Client::connect(address).await;
    client.connect_machine("fake:laser").await;
    let (bytes, _) = square();
    client.upload(bytes).await;
    client.uploaded().await;

    client.send(ClientMessage::Start).await;
    assert!(client.error().await.contains("origin"));
    client.send(ClientMessage::Outline).await;
    assert!(client.error().await.contains("origin"));
    client.send(ClientMessage::GoToOrigin).await;
    assert!(client.error().await.contains("origin"));

    // The head is moved to where the sheet is, and that is the origin.
    client.send(ClientMessage::Jog { dx: 30.0, dy: 20.0 }).await;
    client.state_until(idle_at(30.0, 20.0)).await;
    client.set_origin().await;
    let zero = client
        .state_until(|s| work(s) == Some((0.0, 0.0, 0.0)))
        .await;
    assert!(zero.origin_set);

    client.send(ClientMessage::Start).await;
    let finished = client.state_until(|s| s.job == Job::Finished).await;
    // The square is from (5, 5) to (15, 15) and ends at its first corner.
    let status = finished.status.unwrap();
    assert_eq!(status.position, Some((35.0, 25.0, 0.0)));
    assert_eq!(status.work_position, Some((5.0, 5.0, 0.0)));

    // A new connection does not know where the origin of the old one was.
    client.send(ClientMessage::Disconnect).await;
    let gone = client
        .state_until(|s| s.connection == Connection::Disconnected)
        .await;
    assert!(!gone.origin_set);
    client.connect_machine("fake:laser").await;
    client.send(ClientMessage::Start).await;
    assert!(client.error().await.contains("origin"));
}

#[tokio::test]
async fn the_outline_runs_around_the_job_and_leaves_it_ready() {
    let address = start(true).await;
    let mut client = Client::connect(address).await;
    client.send(ClientMessage::Outline).await;
    assert!(client.error().await.contains("no job"));
    // Slow enough for every corner to be seen in a report of the machine, which comes every 200 ms.
    client.connect_machine("fake:laser?line_ms=250").await;
    client.send(ClientMessage::Jog { dx: 100.0, dy: 0.0 }).await;
    client.state_until(idle_at(100.0, 0.0)).await;
    client.set_origin().await;
    let (bytes, lines) = square();
    client.upload(bytes).await;
    client.uploaded().await;
    let seen = client.seen.len();

    client.send(ClientMessage::Outline).await;
    client
        .state_until(|s| matches!(s.job, Job::Running { .. }))
        .await;
    let after = client
        .state_until(|s| matches!(s.job, Job::Loaded { .. }) && idle_at(105.0, 5.0)(s))
        .await;

    assert_eq!(
        after.job,
        Job::Loaded {
            lines: lines as u32
        },
        "the job is still ready"
    );
    // The head went to all four corners of the square, 10 mm from (5, 5).
    let visited: Vec<(f64, f64)> = client.seen[seen..]
        .iter()
        .filter_map(|m| match m {
            ServerMessage::State { snapshot } => work(snapshot).map(|p| (p.0, p.1)),
            _ => None,
        })
        .collect();
    for corner in [(5.0, 5.0), (15.0, 5.0), (15.0, 15.0), (5.0, 15.0)] {
        assert!(
            visited.contains(&corner),
            "{corner:?} is not in {visited:?}"
        );
    }
    assert!(
        !client.seen.iter().any(
            |m| matches!(m, ServerMessage::State { snapshot } if snapshot.job == Job::Finished)
        )
    );

    client.send(ClientMessage::Start).await;
    client.state_until(|s| s.job == Job::Finished).await;
}

#[tokio::test]
async fn a_jog_follows_the_profile_and_the_head_goes_back_to_the_origin() {
    let config = Config::from_toml(
        "fake = true\n[machine]\njog_feed = 1500\n[machine.profile]\ninvert_y = true",
    )
    .unwrap();
    assert_eq!(config.machine().jog_feed, 1500.0);
    let address = start_with(config).await;
    let mut client = Client::connect(address).await;
    client.send(ClientMessage::Jog { dx: 1.0, dy: 0.0 }).await;
    assert!(client.error().await.contains("not connected"));
    client.connect_machine("fake:laser").await;

    // Down in the drawing is towards minus y of this machine.
    client.send(ClientMessage::Jog { dx: 10.0, dy: 5.0 }).await;
    client.state_until(idle_at(10.0, -5.0)).await;
    client.set_origin().await;
    client.send(ClientMessage::Jog { dx: -4.0, dy: 1.0 }).await;
    let moved = client.state_until(idle_at(6.0, -6.0)).await;
    assert_eq!(work(&moved), Some((-4.0, -1.0, 0.0)));

    client.send(ClientMessage::GoToOrigin).await;
    let back = client.state_until(idle_at(10.0, -5.0)).await;
    assert_eq!(work(&back), Some((0.0, 0.0, 0.0)));
}

#[tokio::test]
async fn letting_the_button_go_stops_the_jog() {
    let address = start(true).await;
    let mut client = Client::connect(address).await;
    client.connect_machine("fake:laser?line_ms=300").await;

    for _ in 0..4 {
        client.send(ClientMessage::Jog { dx: 10.0, dy: 0.0 }).await;
    }
    client
        .state_until(|s| {
            s.status
                .as_ref()
                .is_some_and(|status| status.state == "Jog")
        })
        .await;
    client.send(ClientMessage::JogCancel).await;
    let stopped = client
        .state_until(|s| {
            s.status
                .as_ref()
                .is_some_and(|status| status.state == "Idle")
        })
        .await;

    let (x, _, _) = stopped.status.unwrap().position.unwrap();
    assert!(x < 40.0, "the head went all the way: {x}");
}

#[tokio::test]
async fn a_jog_that_is_not_a_distance_is_refused() {
    let address = start(true).await;
    let mut client = Client::connect(address).await;
    client.connect_machine("fake:laser").await;

    for (dx, dy) in [
        (f64::NAN, 0.0),
        (0.0, f64::INFINITY),
        (0.0, 0.0),
        (5000.0, 0.0),
    ] {
        let text = format!(
            r#"{{"type":"Jog","dx":{},"dy":{}}}"#,
            if dx.is_nan() {
                "null".to_string()
            } else {
                dx.to_string()
            },
            if dy.is_infinite() {
                "1e999".to_string()
            } else {
                dy.to_string()
            }
        );
        client
            .ws
            .send(tokio_tungstenite::tungstenite::Message::text(text))
            .await
            .unwrap();
        client.error().await;
    }
}

fn with_homing() -> Config {
    Config::from_toml("fake = true\n[machine]\nhoming = true").unwrap()
}

#[tokio::test]
async fn homing_is_refused_unless_the_configuration_allows_it_for_this_machine() {
    assert!(
        !Config::default().machine().homing,
        "homing is off unless it is asked for"
    );
    let address = start(true).await;
    let mut client = Client::connect(address).await;
    client.connect_machine("fake:mill").await;
    client.send(ClientMessage::Jog { dx: 10.0, dy: 5.0 }).await;
    let moved = client.state_until(idle_at(10.0, 5.0)).await;
    assert!(!moved.homing_allowed);

    client.send(ClientMessage::Home).await;

    assert!(client.error().await.contains("homing = true"));
    // Nothing was sent to the machine: the head is where it was.
    client.send(ClientMessage::Jog { dx: 1.0, dy: 0.0 }).await;
    client.state_until(idle_at(11.0, 5.0)).await;
}

#[tokio::test]
async fn homing_takes_the_head_home_and_the_origin_must_be_set_again() {
    let address = start_with(with_homing()).await;
    let mut client = Client::connect(address).await;
    client.send(ClientMessage::Home).await;
    assert!(client.error().await.contains("not connected"));
    client.connect_machine("fake:mill").await;
    client.send(ClientMessage::Jog { dx: 10.0, dy: 5.0 }).await;
    let moved = client.state_until(idle_at(10.0, 5.0)).await;
    assert!(moved.homing_allowed);
    client.set_origin().await;

    client.send(ClientMessage::Home).await;

    let home = client
        .state_until(|s| idle_at(0.0, 0.0)(s) && !s.origin_set)
        .await;
    assert_eq!(home.alarm, None);
}

#[tokio::test]
async fn an_alarm_is_shown_with_its_number_until_the_machine_is_unlocked() {
    let address = start_with(with_homing()).await;
    let mut client = Client::connect(address).await;
    // A machine with no limit switches, as the laser is.
    client.connect_machine("fake:laser?home_fails=1").await;

    client.send(ClientMessage::Home).await;

    let alarm = client.state_until(|s| s.alarm.is_some()).await;
    assert_eq!(alarm.alarm, Some(9));
    client
        .state_until(|s| {
            s.status
                .as_ref()
                .is_some_and(|status| status.state == "Alarm")
        })
        .await;

    client.send(ClientMessage::Unlock).await;
    let unlocked = client
        .state_until(|s| {
            s.status
                .as_ref()
                .is_some_and(|status| status.state == "Idle")
        })
        .await;
    assert_eq!(unlocked.alarm, None);
}

#[tokio::test]
async fn an_alarm_in_the_middle_of_a_job_fails_it_and_is_shown() {
    let address = start(true).await;
    let mut client = Client::connect(address).await;
    // The 7th line that the machine gets is answered with an alarm: five come before the job
    // (`$I`, `$#` and `$$`, then the origin and `$#` again), so it is the second line of the job.
    client.connect_machine("fake:laser?alarm_on=7:2").await;
    client.set_origin().await;
    let (bytes, _) = square();
    client.upload(bytes).await;
    client.uploaded().await;

    client.send(ClientMessage::Start).await;

    let failed = client
        .state_until(|s| matches!(s.job, Job::Failed { .. }))
        .await;
    assert!(
        matches!(&failed.job, Job::Failed { reason } if reason.contains("alarm 2")),
        "{:?}",
        failed.job
    );
    // The reset that ends the job does not clear the alarm: it is shown until the machine is
    // unlocked.
    let alarm_in = |state: &'static str, alarm: Option<u8>| {
        move |s: &Snapshot| {
            s.alarm == alarm
                && s.status
                    .as_ref()
                    .is_some_and(|status| status.state == state)
        }
    };
    let locked = client.state_until(alarm_in("Alarm", Some(2))).await;
    assert!(matches!(locked.job, Job::Failed { .. }));
    client.send(ClientMessage::Unlock).await;
    client.state_until(alarm_in("Idle", None)).await;
}

#[tokio::test]
async fn a_port_that_is_not_there_is_a_failure_with_its_kind() {
    let address = start(false).await;
    let mut client = Client::connect(address).await;

    // No such file: nothing is opened.
    client
        .send(ClientMessage::Connect {
            port: "/dev/rezik-no-such-port".to_string(),
        })
        .await;

    assert_eq!(client.fault().await, Fault::PortNotFound);
    // Any other refusal has no kind of its own.
    client.send(ClientMessage::Start).await;
    assert_eq!(client.fault().await, Fault::Other);
}

#[tokio::test]
async fn a_machine_that_does_not_answer_is_lost_as_silent() {
    let address = start(true).await;
    let mut client = Client::connect(address).await;

    client
        .send(ClientMessage::Connect {
            port: "fake:laser?mute=0".to_string(),
        })
        .await;

    let lost = client
        .state_until(|s| matches!(s.connection, Connection::Lost { .. }))
        .await;
    assert!(matches!(
        lost.connection,
        Connection::Lost {
            fault: Fault::NoAnswer,
            ..
        }
    ));
}

#[tokio::test]
async fn the_time_of_a_job_is_counted_down_and_then_says_how_long_it_took() {
    let mut client = Client::connect(start(true).await).await;
    let (bytes, _) = square();
    // 100 ms for each line, so that there is something to measure.
    client.connect_machine("fake:laser?line_ms=100").await;
    client.set_origin().await;
    client.upload(bytes).await;
    let loaded = client.state_until(|s| s.time.is_some()).await.time.unwrap();
    assert!(loaded.estimate > 0);
    assert_eq!((loaded.left, loaded.worked), (loaded.estimate, 0));

    // The outline is not the job.
    client.send(ClientMessage::Outline).await;
    let outline = client
        .state_until(|s| matches!(s.job, Job::Running { .. }))
        .await;
    assert_eq!(outline.time, None);
    let outlined = client
        .state_until(|s| matches!(s.job, Job::Loaded { .. }))
        .await;
    assert_eq!(outlined.time, Some(loaded.clone()));

    client.send(ClientMessage::Start).await;
    client
        .state_until(|s| matches!(s.job, Job::Running { .. }))
        .await;
    client.send(ClientMessage::Pause).await;
    // The time of the pause goes on although the machine says nothing new.
    client
        .state_until(|s| s.time.as_ref().is_some_and(|t| t.waited >= 1))
        .await;
    client.send(ClientMessage::Resume).await;
    let done = client.state_until(|s| s.job == Job::Finished).await;
    let time = done.time.unwrap();
    assert_eq!((time.estimate, time.left), (loaded.estimate, 0));
    assert!(time.waited >= 1, "{time:?}");
}
