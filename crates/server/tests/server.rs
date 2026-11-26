//! The server in the same process, the fake device and a real WebSocket client.

mod common;

use common::*;
use server::protocol::*;

#[tokio::test]
async fn the_first_messages_are_hello_and_the_state() {
    let address = start(true).await;
    let mut client = Client::connect(address).await;

    assert_eq!(
        client.next().await,
        ServerMessage::Hello {
            protocol: PROTOCOL_VERSION,
            server: format!("vojeto {}", env!("CARGO_PKG_VERSION"))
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
async fn a_drawing_goes_from_the_toolpath_to_the_machine_and_ends() {
    let address = start(true).await;
    let mut client = Client::connect(address).await;
    client.connect_machine("fake:laser").await;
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

    let snapshot = second
        .state_until(|s| matches!(s.connection, Connection::Connected { .. }))
        .await;
    assert!(
        matches!(snapshot.connection, Connection::Connected { port, .. } if port == "fake:laser")
    );
}

#[tokio::test]
async fn pause_resume_and_stop_show_in_the_state() {
    let address = start(true).await;
    let mut client = Client::connect(address).await;
    client.connect_machine("fake:laser?line_ms=150").await;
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
    client.connect_machine("fake:laser?drop=3").await;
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
    let (Connection::Lost { reason: why_lost }, Job::Failed { reason: why_failed }) =
        (&lost.connection, &lost.job)
    else {
        unreachable!()
    };
    // Which comes first depends on the timing: the end of the line when reading ("closed the
    // connection") or a failed write ("broken pipe"). Both say the truth.
    assert!(!why_lost.is_empty());
    assert_eq!(why_lost, why_failed);
    assert_eq!(lost.status, None, "no state of a machine that is gone");

    client.connect_machine("fake:laser").await;
}
