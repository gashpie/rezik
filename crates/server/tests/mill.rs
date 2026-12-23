//! A mill through the server: a machine of GRBL like the laser, added as a kind of its own.

mod common;

use common::*;
use server::config::{Config, Kind, Shape, Tool};
use server::protocol::*;

/// A server whose only machine is a mill.
async fn mill() -> Client {
    let config =
        Config::from_toml("fake = true\n[[machines]]\nname = \"Mill\"\nkind = \"grbl-mill\"")
            .unwrap();
    Client::connect(start_with(config).await).await
}

#[tokio::test]
async fn a_mill_is_added_with_the_values_of_a_mill_and_homing_off() {
    let mut client = Client::connect(start(true).await).await;
    client
        .send(ClientMessage::AddMachine {
            kind: Kind::GrblMill,
        })
        .await;

    let state = client.state_until(|s| s.selected == 1).await;

    assert_eq!(state.settings.kind, Kind::GrblMill);
    assert_eq!(state.settings.name, "Mill");
    assert_eq!(state.settings.baud, 115_200);
    // The highest speed of the spindle, `$30` of the mill.
    assert_eq!(state.settings.power_max, 10_000);
    // `$H` drives the axes of the maintainer's mill into their stops.
    assert!(!state.settings.homing);
    assert!(!state.homing_allowed);
    assert_eq!(
        state.abilities,
        Abilities {
            jog: true,
            origin: true,
            unlock: true,
            z: true,
            feed: true,
            power: false
        }
    );
}

#[tokio::test]
async fn the_fake_mill_connects_as_a_mill_and_not_as_a_laser() {
    let mut client = mill().await;
    client.connect_machine("fake:mill").await;
    let state = client
        .state_until(|s| s.status.as_ref().is_some_and(|s| s.state == "Idle"))
        .await;
    assert!(matches!(state.connection, Connection::Connected { .. }));
    client.send(ClientMessage::Disconnect).await;

    client
        .send(ClientMessage::Connect {
            port: "fake:plotter".to_string(),
        })
        .await;
    assert!(client.error().await.contains("kind"));
}

/// The work zero of Z that the machine says, once it is not 0.
async fn zero_z(client: &mut Client) -> f64 {
    let state = client
        .state_until(|s| {
            s.status.as_ref().is_some_and(|status| {
                status
                    .position
                    .zip(status.work_position)
                    .is_some_and(|(at, work)| at.2 - work.2 != 0.0)
            })
        })
        .await;
    let status = state.status.unwrap();
    status.position.unwrap().2 - status.work_position.unwrap().2
}

#[tokio::test]
async fn the_tool_is_moved_in_z_and_its_zero_is_set_by_hand() {
    let mut client = mill().await;
    client.connect_machine("fake:mill").await;
    client
        .state_until(|s| s.status.as_ref().is_some_and(|s| s.state == "Idle"))
        .await;

    client.send(ClientMessage::JogZ { dz: -4.0 }).await;
    client
        .state_until(|s| {
            s.status
                .as_ref()
                .is_some_and(|s| s.position == Some((0.0, 0.0, -4.0)))
        })
        .await;
    client.send(ClientMessage::SetZeroZ).await;
    let state = client.state_until(|s| s.z_set).await;
    assert!(!state.origin_set);
    assert_eq!(zero_z(&mut client).await, -4.0);
}

#[tokio::test]
async fn the_probe_sets_the_zero_of_z_by_the_thickness_of_its_plate() {
    let mut client = mill().await;
    client.connect_machine("fake:mill").await;
    client
        .state_until(|s| s.status.as_ref().is_some_and(|s| s.work_position.is_some()))
        .await;

    client.send(ClientMessage::ProbeZ).await;
    client.state_until(|s| s.z_set).await;
    // The plate of the fake mill lies 10 mm down, and it is 20 mm thick by default.
    assert_eq!(
        zero_z(&mut client).await,
        -machine::fake::PLATE_BELOW - 20.0
    );
}

#[tokio::test]
async fn a_probe_that_touches_nothing_leaves_the_zero_of_z_unset() {
    let mut client = mill().await;
    client.connect_machine("fake:mill?probe_misses=1").await;
    client
        .state_until(|s| s.status.as_ref().is_some_and(|s| s.work_position.is_some()))
        .await;

    client.send(ClientMessage::ProbeZ).await;
    assert!(client.error().await.contains("touched nothing"));
    let state = client.state_until(|s| s.alarm == Some(5)).await;
    assert!(!state.z_set);
}

#[tokio::test]
async fn a_mill_without_a_probe_refuses_to_probe_and_its_zero_is_set_by_hand() {
    let mut client = mill().await;
    let mut settings = client.state_until(|_| true).await.settings;
    assert!(settings.probe, "a file that does not say it has the probe");
    settings.probe = false;
    client.send(ClientMessage::SetSettings { settings }).await;
    client.state_until(|s| !s.settings.probe).await;
    client.connect_machine("fake:mill").await;
    client
        .state_until(|s| s.status.as_ref().is_some_and(|s| s.work_position.is_some()))
        .await;

    client.send(ClientMessage::ProbeZ).await;
    assert!(client.error().await.contains("no probe"));
    client.send(ClientMessage::SetZeroZ).await;
    client.state_until(|s| s.z_set).await;
}

#[tokio::test]
async fn the_speed_of_a_spindle_is_changed_only_when_it_follows_the_program() {
    let mut client = mill().await;
    let state = client.state_until(|_| true).await;
    assert_eq!((state.abilities.feed, state.abilities.power), (true, false));
    client.connect_machine("fake:mill").await;
    client.send(ClientMessage::AdjustPower { by: 10 }).await;
    assert!(client.error().await.contains("on its panel"));
    client.send(ClientMessage::Disconnect).await;

    let settings = MachineSettings {
        spindle_control: true,
        ..state.settings
    };
    client.send(ClientMessage::SetSettings { settings }).await;
    client.state_until(|s| s.abilities.power).await;
}

#[tokio::test]
async fn a_laser_has_no_z() {
    let mut client = Client::connect(start(true).await).await;
    client.connect_machine("fake:laser").await;
    for message in [
        ClientMessage::JogZ { dz: 1.0 },
        ClientMessage::SetZeroZ,
        ClientMessage::ProbeZ,
    ] {
        client.send(message).await;
        assert!(client.error().await.contains("no Z axis"));
    }
}

#[tokio::test]
async fn the_tools_of_the_mill_are_kept_and_a_tool_that_cannot_be_is_refused() {
    let file = std::env::temp_dir().join(format!("rezik-mill-tools-{}.toml", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let mut config =
        Config::from_toml("fake = true\n[[machines]]\nname = \"Mill\"\nkind = \"grbl-mill\"")
            .unwrap();
    config.file = Some(file.clone());
    let mut client = Client::connect(start_with(config).await).await;
    // A mill written by hand with no tools; one added in the application starts with one.
    let mut settings = client.state_until(|_| true).await.settings;
    assert!(settings.tools.is_empty());
    client
        .send(ClientMessage::AddMachine {
            kind: Kind::GrblMill,
        })
        .await;
    let added = client.state_until(|s| s.selected == 1).await.settings;
    assert_eq!(added.tools.len(), 1);
    assert_eq!(added.tools[0].diameter, 3.175);
    client.send(ClientMessage::SelectMachine { index: 0 }).await;
    client.state_until(|s| s.selected == 0).await;

    let v = Tool {
        number: 2,
        name: "V 30°".to_string(),
        shape: Shape::V,
        diameter: 3.175,
        angle: 30.0,
        feed: 400.0,
        plunge: 100.0,
        rpm: 10_000,
        pass_depth: 0.2,
    };
    // The file says nothing of the spindle, so it has the 1000 of a laser.
    settings.power_max = 10_000;
    settings.tools = vec![added.tools[0].clone(), v.clone()];
    client
        .send(ClientMessage::SetSettings {
            settings: settings.clone(),
        })
        .await;
    client.state_until(|s| s.settings.tools.len() == 2).await;
    let read = Config::load(&file).unwrap();
    assert_eq!(read.machines[0].tools[1], v);

    let bad_tools = [
        Tool {
            number: 1,
            ..v.clone()
        },
        Tool {
            number: 0,
            ..v.clone()
        },
        Tool {
            diameter: 0.0,
            ..v.clone()
        },
        Tool {
            angle: 180.0,
            ..v.clone()
        },
        Tool {
            rpm: 20_000,
            ..v.clone()
        },
        Tool {
            pass_depth: 60.0,
            ..v.clone()
        },
    ];
    for bad in bad_tools {
        let mut wrong = settings.clone();
        wrong.tools = vec![added.tools[0].clone(), bad.clone()];
        client
            .send(ClientMessage::SetSettings { settings: wrong })
            .await;
        assert!(client.error().await.contains("tool"), "{bad:?}");
    }
    let _ = std::fs::remove_file(&file);
}

/// A mill with two tools, which have nothing to wait for.
async fn mill_with_tools() -> Client {
    let tool = |n: u32| {
        format!(
            "[[machines.tools]]\nnumber = {n}\nname = \"T{n}\"\nshape = \"flat\"\ndiameter = 3.0\n\
             angle = 0.0\nfeed = 600.0\nplunge = 200.0\nrpm = {}\npass_depth = 1.0\n",
            1000 * n
        )
    };
    let text = format!(
        "fake = true\n[[machines]]\nname = \"Mill\"\nkind = \"grbl-mill\"\n\
         [machines.profile]\npower_max = 10000\n{}{}",
        tool(1),
        tool(2)
    );
    Client::connect(start_with(Config::from_toml(&text).unwrap()).await).await
}

/// A cut with tool 1, then one with tool 2.
fn two_tools() -> Vec<u8> {
    use toolpath::{Op, Point, Toolpath};
    let at = |x: f64, z: f64| Point { x, y: 0.0, z };
    let cut = |x: f64| Op::Feed {
        to: at(x, -1.0),
        power: 255,
        feed: 600.0,
    };
    let ops = vec![
        Op::Tool(1),
        Op::Rapid(at(0.0, 5.0)),
        cut(0.0),
        cut(10.0),
        Op::Rapid(at(10.0, 5.0)),
        Op::Tool(2),
        Op::Rapid(at(20.0, 5.0)),
        cut(20.0),
        cut(30.0),
        Op::Rapid(at(30.0, 5.0)),
    ];
    toolpath::to_bytes(&Toolpath { ops }).unwrap()
}

/// Connected to the fake mill, with the origin and the zero of Z set and the job uploaded.
async fn ready() -> Client {
    let mut client = mill_with_tools().await;
    client.connect_machine("fake:mill").await;
    client
        .state_until(|s| s.status.as_ref().is_some_and(|s| s.state == "Idle"))
        .await;
    client.upload(two_tools()).await;
    // Each program: 3 lines of start, M3, G4, the moves and M5.
    assert!(client.uploaded().await > 10);
    client.set_origin().await;
    client.send(ClientMessage::SetZeroZ).await;
    client.state_until(|s| s.z_set).await;
    client
}

#[tokio::test]
async fn a_job_of_a_mill_waits_for_the_next_tool_and_its_zero_of_z() {
    let mut client = ready().await;
    client.send(ClientMessage::Start).await;

    let state = client
        .state_until(|s| matches!(s.job, Job::ToolChange { .. }))
        .await;
    assert_eq!(
        state.job,
        Job::ToolChange {
            tool: 2,
            next: 2,
            parts: 2
        }
    );
    // The zero of Z belongs to the tool that was taken out.
    assert!(!state.z_set);
    client.send(ClientMessage::Continue).await;
    assert!(client.error().await.contains("zero of Z"));
    // Start would begin again from the first tool.
    client.send(ClientMessage::Start).await;
    assert!(client.error().await.contains("tool change"));

    // The tool may be moved and its zero set while the job waits.
    client.send(ClientMessage::JogZ { dz: 2.0 }).await;
    client.send(ClientMessage::SetZeroZ).await;
    client.state_until(|s| s.z_set).await;
    client.send(ClientMessage::Continue).await;
    client.state_until(|s| s.job == Job::Finished).await;
}

#[tokio::test]
async fn a_stop_during_a_tool_change_ends_the_job() {
    let mut client = ready().await;
    client.send(ClientMessage::Start).await;
    client
        .state_until(|s| matches!(s.job, Job::ToolChange { .. }))
        .await;

    client.send(ClientMessage::Stop).await;

    client.state_until(|s| s.job == Job::Stopped).await;
    client.send(ClientMessage::Continue).await;
    assert!(client.error().await.contains("no tool"));
}

#[tokio::test]
async fn a_job_of_a_mill_needs_the_zero_of_z_of_this_connection() {
    let mut client = mill_with_tools().await;
    client.connect_machine("fake:mill").await;
    client
        .state_until(|s| s.status.as_ref().is_some_and(|s| s.state == "Idle"))
        .await;
    client.upload(two_tools()).await;
    client.uploaded().await;
    client.set_origin().await;

    client.send(ClientMessage::Start).await;
    assert!(client.error().await.contains("zero of Z"));
    client.send(ClientMessage::Outline).await;

    assert!(client.error().await.contains("zero of Z"));
}
