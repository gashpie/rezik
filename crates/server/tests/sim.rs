//! The whole chain on grbl-sim: a drawing as a toolpath, through the WebSocket of the server,
//! the postprocessor and the driver, to a simulated GRBL machine on a virtual serial port.

mod common;

use common::*;
use server::config::Config;
use server::protocol::*;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// The simulator is known to hang now and then, more on a busy computer, so it gets three attempts.
fn patiently(body: impl Fn()) {
    for _ in 0..2 {
        // What went wrong is written by the panic.
        if catch_unwind(AssertUnwindSafe(&body)).is_ok() {
            return;
        }
        eprintln!("the attempt failed, trying once more");
    }
    body();
}

#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn a_drawing_is_cut_on_grbl_sim_through_the_server() {
    patiently(|| {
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

#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn a_job_of_a_mill_with_two_tools_runs_on_grbl_sim_through_the_server() {
    use toolpath::{Op, Point, Toolpath};
    patiently(|| {
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let sim = testkit::sim::start("server-mill");
            let tool = |n: u32| {
                format!(
                    "[[machines.tools]]\nnumber = {n}\nname = \"T{n}\"\nshape = \"flat\"\n\
                     diameter = 3.0\nangle = 0.0\nfeed = 300.0\nplunge = 100.0\nrpm = 1000\n\
                     pass_depth = 1.0\n"
                )
            };
            let text = format!(
                "[[machines]]\nname = \"Mill\"\nkind = \"grbl-mill\"\n{}{}",
                tool(1),
                tool(2)
            );
            let address = start_with(Config::from_toml(&text).unwrap()).await;
            let mut client = Client::connect(address).await;
            let at = |x: f64, z: f64| Point { x, y: 0.0, z };
            let cut = |x: f64| Op::Feed {
                to: at(x, -1.0),
                power: 255,
                feed: 300.0,
            };
            let ops = vec![
                Op::Tool(1),
                Op::Rapid(at(0.0, 2.0)),
                cut(0.0),
                cut(2.0),
                Op::Rapid(at(2.0, 2.0)),
                Op::Tool(2),
                Op::Rapid(at(4.0, 2.0)),
                cut(4.0),
                cut(6.0),
                Op::Rapid(at(6.0, 2.0)),
            ];

            client.connect_machine(sim.link.to_str().unwrap()).await;
            client.set_origin().await;
            client.send(ClientMessage::SetZeroZ).await;
            client.state_until(|s| s.z_set).await;
            client
                .upload(toolpath::to_bytes(&Toolpath { ops }).unwrap())
                .await;
            client.uploaded().await;
            client.send(ClientMessage::Start).await;
            client
                .state_until(|s| matches!(s.job, Job::ToolChange { tool: 2, .. }))
                .await;
            client.send(ClientMessage::SetZeroZ).await;
            client.state_until(|s| s.z_set).await;
            client.send(ClientMessage::Continue).await;
            let finished = client.state_until(|s| s.job == Job::Finished).await;

            // The second tool ends 2 mm above the zero of its own, at x = 6.
            let (x, _, z) = finished.status.unwrap().work_position.unwrap();
            assert!((x - 6.0).abs() < 0.01 && (z - 2.0).abs() < 0.01, "{x} {z}");
        });
    });
}

#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn a_job_that_was_stopped_goes_on_to_its_end_on_grbl_sim() {
    use toolpath::{Op, Point, Toolpath};
    patiently(|| {
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let sim = testkit::sim::start("server-go-on");
            let mut client = Client::connect(start_with(Config::default()).await).await;
            client.connect_machine(sim.link.to_str().unwrap()).await;
            client.set_origin().await;
            // One line of 60 mm there and one back 1 mm beside it, at 10 mm/s.
            let at = |x: f64, y: f64| Point { x, y, z: 0.0 };
            let cut = |to: Point| Op::Feed {
                to,
                power: 255,
                feed: 600.0,
            };
            let ops = vec![
                Op::Rapid(at(0.0, 0.0)),
                cut(at(60.0, 0.0)),
                cut(at(60.0, 1.0)),
                cut(at(0.0, 1.0)),
            ];
            let job = toolpath::to_bytes(&Toolpath { ops }).unwrap();
            client.upload(job).await;
            client.uploaded().await;
            client.send(ClientMessage::Start).await;
            // The planner has the whole job at once, so only the head says how far it is.
            let place = |s: &Snapshot| s.status.as_ref().and_then(|s| s.work_position);
            client
                .state_until(|s| place(s).is_some_and(|(x, _, _)| x > 5.0))
                .await;
            client.send(ClientMessage::Stop).await;
            let stopped = client
                .state_until(|s| s.job == Job::Stopped && s.broken.is_some())
                .await;
            let (x, y, _) = place(&stopped).unwrap();
            let broken = stopped.broken.unwrap();
            let done = if y > 0.5 { 121.0 - x } else { x + y };
            assert!((broken.ended - done).abs() < 0.1, "{broken:?} at {x} {y}");
            assert!((broken.at - (done - 1.0).max(0.0)).abs() < 0.1);
            let state = |s: &Snapshot, wanted| s.status.as_ref().is_some_and(|s| s.state == wanted);
            let still = client
                .state_until(|s| state(s, "Idle") || state(s, "Alarm"))
                .await;
            // On a busy computer the simulator slows down for longer than the driver waits, and is then reset on its way.
            if state(&still, "Alarm") {
                client.send(ClientMessage::Unlock).await;
                client.state_until(|s| state(s, "Idle")).await;
            }
            client
                .send(ClientMessage::GoOn {
                    at: broken.at,
                    holds: true,
                })
                .await;
            client.state_until(|s| s.broken.is_none()).await;
            let finished = client.state_until(|s| s.job == Job::Finished).await;
            let (x, y, _) = place(&finished).unwrap();
            assert!(x.abs() < 0.01 && (y - 1.0).abs() < 0.01, "{x} {y}");
        });
    });
}
