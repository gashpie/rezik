//! The whole chain on grbl-sim: a drawing as a toolpath, through the WebSocket of the server,
//! the postprocessor and the driver, to a simulated GRBL machine on a virtual serial port.

mod common;

use common::*;
use server::config::Config;
use server::protocol::*;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// The simulator is known to hang now and then, so a failed attempt is made once more.
fn twice(body: impl Fn()) {
    if let Err(first) = catch_unwind(AssertUnwindSafe(&body)) {
        let reason = first
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| first.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default();
        eprintln!("the first attempt failed ({reason}), trying once more");
        body();
    }
}

#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn a_drawing_is_cut_on_grbl_sim_through_the_server() {
    twice(|| {
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let sim = testkit::sim::start("server-square");
            let address = start_with(Config::default()).await;
            let mut client = Client::connect(address).await;
            let (bytes, lines) = square();

            client
                .send(ClientMessage::Connect {
                    port: sim.link.to_str().unwrap().to_string(),
                })
                .await;
            let connected = client
                .state_until(|s| matches!(s.connection, Connection::Connected { .. }))
                .await;
            let Connection::Connected { version, .. } = connected.connection else {
                unreachable!()
            };
            assert!(version.is_some_and(|v| v.starts_with("1.1h")));

            // The origin is where the head stands. Jogging and the outline are tried on the
            // simulator without the driver (`crates/machine/tests/grbl_sim.rs`): it often goes
            // silent when it is asked for its status during such short moves, as the driver does.
            client.set_origin().await;

            client.upload(bytes).await;
            client
                .state_until(|s| matches!(s.job, Job::Loaded { .. }))
                .await;
            client.send(ClientMessage::Start).await;
            let finished = client.state_until(|s| s.job == Job::Finished).await;

            assert_eq!(finished.status.as_ref().unwrap().state, "Idle");
            let total = client.seen.iter().find_map(|m| match m {
                ServerMessage::State {
                    snapshot:
                        Snapshot {
                            job: Job::Running { total, .. },
                            ..
                        },
                } => Some(*total),
                _ => None,
            });
            assert_eq!(total, Some(lines as u32));
            // The head first goes to the corner of the square at (5, 5), and the closed square brings it back.
            let status = finished.status.unwrap();
            let (x, y, _) = status.position.unwrap();
            assert!((x - 5.0).abs() < 0.01 && (y - 5.0).abs() < 0.01, "{x} {y}");
            // The simulator has said where the work zero is, so the place from it is known too.
            let (x, y, _) = status.work_position.unwrap();
            assert!((x - 5.0).abs() < 0.01 && (y - 5.0).abs() < 0.01, "{x} {y}");
        });
    });
}
