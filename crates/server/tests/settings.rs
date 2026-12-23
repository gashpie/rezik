//! The settings of the machine: a client changes them, the server keeps them in its file.

mod common;

use common::*;
use server::config::{Config, Kind, Material};
use server::protocol::*;
use std::path::{Path, PathBuf};

/// A file of its own for one test, which does not exist yet.
fn file(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rezik-settings-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("rezik.toml")
}

fn config(file: &Path) -> Config {
    let mut config = Config::from_toml("fake = true").unwrap();
    config.file = Some(file.to_path_buf());
    config
}

fn changed() -> MachineSettings {
    MachineSettings {
        name: "Laser".to_string(),
        kind: Kind::GrblLaser,
        port: Some("/dev/serial/by-id/usb-laser".to_string()),
        auto_connect: false,
        baud: 57600,
        swap_xy: false,
        invert_x: false,
        invert_y: true,
        scale_x: 1.002,
        scale_y: 0.998,
        power_max: 255,
        jog_feed: 1500.0,
        homing: true,
        speed: 100.0,
        speed_control: false,
        knife_offset: 0.0,
        overcut: 0.0,
        panel: 0.0,
        feed_axis_y: false,
        tool_time: 80.0,
        spindle_control: false,
        probe: true,
        probe_plate: 20.0,
        tools: Vec::new(),
    }
}

async fn set(client: &mut Client, settings: MachineSettings) {
    client.send(ClientMessage::SetSettings { settings }).await;
}

#[tokio::test]
async fn the_state_shows_the_settings_of_the_file() {
    let mut config =
        Config::from_toml("[machine.profile]\ninvert_y = true\npower_max = 255").unwrap();
    config.fake = true;
    let mut client = Client::connect(start_with(config).await).await;

    let state = client.state_until(|_| true).await;

    assert!(state.settings.invert_y && !state.settings.invert_x);
    assert_eq!(state.settings.power_max, 255);
    assert_eq!(state.settings.baud, 115_200);
}

#[tokio::test]
async fn a_change_is_seen_by_every_client_written_to_the_file_and_read_by_the_next_server() {
    let file = file("change");
    let address = start_with(config(&file)).await;
    let mut client = Client::connect(address).await;
    let mut other = Client::connect(address).await;

    set(&mut client, changed()).await;

    for client in [&mut client, &mut other] {
        let state = client.state_until(|s| s.settings == changed()).await;
        assert!(state.homing_allowed);
    }
    // The file is a configuration that reads back as the same machine, and keeps the rest.
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("# Configuration of Rezik."), "{text}");
    let read = Config::load(&file).unwrap();
    assert_eq!(MachineSettings::from(read.machine()), changed());
    assert!(read.fake);

    // A server that starts from the file has the settings.
    let mut read = read;
    read.file = Some(file.clone());
    let mut later = Client::connect(start_with(read).await).await;
    assert_eq!(later.state_until(|_| true).await.settings, changed());
}

#[tokio::test]
async fn the_new_settings_are_used_at_once() {
    let mut client = Client::connect(start(true).await).await;
    client.connect_machine("fake:laser").await;

    // Down in the drawing is towards plus y of a machine as it comes.
    client.send(ClientMessage::Jog { dx: 0.0, dy: 5.0 }).await;
    client
        .state_until(|s| {
            s.status
                .as_ref()
                .is_some_and(|m| m.state == "Idle" && m.position == Some((0.0, 5.0, 0.0)))
        })
        .await;

    set(
        &mut client,
        MachineSettings {
            invert_y: true,
            ..Snapshot::default().settings
        },
    )
    .await;
    client.state_until(|s| s.settings.invert_y).await;
    client.send(ClientMessage::Jog { dx: 0.0, dy: 5.0 }).await;
    client
        .state_until(|s| {
            s.status
                .as_ref()
                .is_some_and(|m| m.state == "Idle" && m.position == Some((0.0, 0.0, 0.0)))
        })
        .await;
}

#[tokio::test]
async fn a_change_drops_the_job_that_was_made_for_the_old_settings() {
    let mut client = Client::connect(start(true).await).await;
    client.connect_machine("fake:laser").await;
    client.set_origin().await;
    let (bytes, _) = square();
    client.upload(bytes).await;
    client
        .state_until(|s| matches!(s.job, Job::Loaded { .. }))
        .await;

    set(
        &mut client,
        MachineSettings {
            scale_x: 1.01,
            ..Snapshot::default().settings
        },
    )
    .await;

    let state = client.state_until(|s| s.settings.scale_x == 1.01).await;
    assert_eq!(state.job, Job::None);
    client.send(ClientMessage::Start).await;
    assert!(client.error().await.contains("no job"));
}

#[tokio::test]
async fn settings_are_not_changed_while_a_job_runs() {
    let file = file("running");
    let mut client = Client::connect(start_with(config(&file)).await).await;
    client.connect_machine("fake:laser?line_ms=100").await;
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

    set(&mut client, changed()).await;

    assert!(client.error().await.contains("running"));
    let done = client.state_until(|s| s.job == Job::Finished).await;
    assert_eq!(done.settings, Snapshot::default().settings);
    assert!(!file.exists());
}

#[tokio::test]
async fn settings_that_cannot_be_a_machine_are_refused_and_nothing_is_written() {
    let file = file("refused");
    let mut client = Client::connect(start_with(config(&file)).await).await;
    let good = Snapshot::default().settings;

    for (bad, word) in [
        (
            MachineSettings {
                scale_x: 0.0,
                ..good.clone()
            },
            "scale_x",
        ),
        (
            MachineSettings {
                scale_y: -1.0,
                ..good.clone()
            },
            "scale_y",
        ),
        (
            MachineSettings {
                jog_feed: -1.0,
                ..good.clone()
            },
            "jog_feed",
        ),
        (
            MachineSettings {
                power_max: 0,
                ..good.clone()
            },
            "power_max",
        ),
        (
            MachineSettings {
                baud: 0,
                ..good.clone()
            },
            "baud",
        ),
    ] {
        set(&mut client, bad).await;
        let message = client.error().await;
        assert!(message.contains(word), "{message}");
    }

    // The state still has the old settings: a valid change after them is the first one seen.
    set(
        &mut client,
        MachineSettings {
            jog_feed: 2000.0,
            ..good.clone()
        },
    )
    .await;
    let state = client.state_until(|s| s.settings != good).await;
    assert_eq!(state.settings.jog_feed, 2000.0);
}

#[tokio::test]
async fn a_file_that_cannot_be_written_refuses_the_change() {
    // A file "inside" a file cannot be made.
    let blocker = file("blocked");
    std::fs::create_dir_all(blocker.parent().unwrap()).unwrap();
    std::fs::write(&blocker, "").unwrap();
    let mut client = Client::connect(start_with(config(&blocker.join("rezik.toml"))).await).await;

    set(&mut client, changed()).await;

    assert!(
        client
            .error()
            .await
            .contains("cannot write the configuration")
    );
    set(
        &mut client,
        MachineSettings {
            jog_feed: 2000.0,
            ..changed()
        },
    )
    .await;
    client.error().await;
    assert_eq!(
        client.state_until(|_| true).await.settings,
        Snapshot::default().settings
    );
}

#[tokio::test]
async fn the_port_on_which_a_machine_answered_is_remembered() {
    let file = file("port");
    let mut client = Client::connect(start_with(config(&file)).await).await;

    // A machine of a test, with options, is nobody's machine of tomorrow.
    client.connect_machine("fake:laser?line_ms=1").await;
    assert_eq!(client.state_until(|_| true).await.settings.port, None);
    assert!(!file.exists());
    client.send(ClientMessage::Disconnect).await;
    client
        .state_until(|s| s.connection == Connection::Disconnected)
        .await;

    client.connect_machine("fake:laser").await;

    let state = client.state_until(|s| s.settings.port.is_some()).await;
    assert_eq!(state.settings.port.as_deref(), Some("fake:laser"));
    let read = Config::load(&file).unwrap();
    assert_eq!(read.machine().port.as_deref(), Some("fake:laser"));
    // The rest of the settings is as it was.
    assert_eq!(
        MachineSettings {
            port: None,
            ..state.settings
        },
        Snapshot::default().settings
    );
}

#[test]
fn the_written_file_keeps_everything_and_says_that_it_is_written_by_the_application() {
    let config = Config::from_toml("listen = \"127.0.0.1:7878\"\nfake = true\n[machine]\nport = \"/dev/ttyUSB1\"\nhoming = true\n[machine.profile]\nscale_x = 1.002").unwrap();

    let text = config.to_toml();
    let read = Config::from_toml(&text).unwrap();

    assert!(text.contains("comments that were added by hand are then lost"));
    assert!(!text.contains("listen"));
    assert_eq!(read.fake, config.fake);
    assert_eq!(read.machine(), config.machine());
    // A machine with no port is written without one, and reads back so.
    let none = Config::from_toml("").unwrap();
    assert_eq!(
        Config::from_toml(&none.to_toml()).unwrap().machine().port,
        None
    );
}

/// The names and the kinds of the machines that a state shows.
fn names(state: &Snapshot) -> Vec<(&str, Kind)> {
    state
        .machines
        .iter()
        .map(|m| (m.name.as_str(), m.kind))
        .collect()
}

#[tokio::test]
async fn a_file_of_the_first_release_is_one_laser() {
    let mut config = Config::from_toml("[machine]\nbaud = 57600").unwrap();
    config.fake = true;
    let mut client = Client::connect(start_with(config).await).await;

    let state = client.state_until(|_| true).await;

    assert_eq!(names(&state), [("Laser", Kind::GrblLaser)]);
    assert_eq!(state.selected, 0);
    assert_eq!(state.settings.baud, 57600);
    assert!(state.abilities.jog && state.abilities.origin && state.abilities.unlock);
}

#[test]
fn a_file_with_the_old_and_the_new_machines_or_with_none_selected_is_a_mistake() {
    assert!(Config::from_toml("[machine]\nbaud = 9600\n[[machines]]\nname = \"A\"").is_err());
    assert!(Config::from_toml("selected = 1\n[[machines]]\nname = \"A\"").is_err());
    assert!(Config::from_toml("machines = []").is_err());
    assert!(Config::from_toml("[[machines]]\nkind = \"marlin\"").is_err());
}

#[tokio::test]
async fn a_plotter_is_added_chosen_and_kept_in_the_file() {
    let file = file("machines");
    let mut client = Client::connect(start_with(config(&file)).await).await;

    client
        .send(ClientMessage::AddMachine {
            kind: Kind::HpglPlotter,
        })
        .await;

    // The new machine is the one that is worked with, with the line of a plotter.
    let state = client.state_until(|s| s.machines.len() == 2).await;
    assert_eq!(
        names(&state),
        [("Laser", Kind::GrblLaser), ("Plotter", Kind::HpglPlotter)]
    );
    assert_eq!(state.selected, 1);
    assert_eq!(state.settings.baud, 9600);
    assert!(!state.abilities.jog && !state.abilities.origin && !state.abilities.unlock);

    // Its settings change without touching the laser.
    let mut settings = state.settings.clone();
    settings.name = "SK-870T".to_string();
    settings.swap_xy = true;
    set(&mut client, settings).await;
    client.state_until(|s| s.settings.name == "SK-870T").await;

    client.send(ClientMessage::SelectMachine { index: 0 }).await;
    let state = client.state_until(|s| s.selected == 0).await;
    assert_eq!(state.settings.name, "Laser");
    assert!(!state.settings.swap_xy && state.abilities.jog);

    let read = Config::load(&file).unwrap();
    assert_eq!(read.selected, 0);
    assert_eq!(read.machines.len(), 2);
    assert_eq!(read.machines[1].name, "SK-870T");
    assert_eq!(read.machines[1].kind, Kind::HpglPlotter);
    assert!(read.machines[1].profile.swap_xy);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("[[machines]]") && !text.contains("[machine]"),
        "{text}"
    );
}

#[tokio::test]
async fn the_kind_of_a_machine_cannot_be_changed() {
    let mut client = Client::connect(start_with(config(&file("kind"))).await).await;
    let mut settings = client.state_until(|_| true).await.settings;
    settings.kind = Kind::HpglPlotter;

    set(&mut client, settings).await;

    assert!(client.error().await.contains("kind"));
}

#[tokio::test]
async fn the_machines_do_not_change_while_one_is_connected() {
    let mut client = Client::connect(start_with(config(&file("connected"))).await).await;
    client
        .send(ClientMessage::AddMachine {
            kind: Kind::HpglPlotter,
        })
        .await;
    client.send(ClientMessage::SelectMachine { index: 0 }).await;
    client
        .state_until(|s| s.machines.len() == 2 && s.selected == 0)
        .await;
    client.connect_machine("fake:laser").await;

    for message in [
        ClientMessage::SelectMachine { index: 1 },
        ClientMessage::AddMachine {
            kind: Kind::GrblLaser,
        },
        ClientMessage::RemoveMachine { index: 1 },
    ] {
        client.send(message).await;
        assert!(client.error().await.contains("disconnect"));
    }
}

#[tokio::test]
async fn a_machine_is_removed_but_never_the_last_one() {
    let mut client = Client::connect(start_with(config(&file("remove"))).await).await;
    client
        .send(ClientMessage::AddMachine {
            kind: Kind::HpglPlotter,
        })
        .await;
    client.state_until(|s| s.selected == 1).await;

    // Removing the laser leaves the plotter, which stays the one that is worked with.
    client.send(ClientMessage::RemoveMachine { index: 0 }).await;
    let state = client.state_until(|s| s.machines.len() == 1).await;
    assert_eq!(names(&state), [("Plotter", Kind::HpglPlotter)]);
    assert_eq!(state.selected, 0);
    assert_eq!(state.settings.kind, Kind::HpglPlotter);

    client.send(ClientMessage::RemoveMachine { index: 0 }).await;
    assert!(client.error().await.contains("last"));
    client.send(ClientMessage::SelectMachine { index: 5 }).await;
    assert!(client.error().await.contains("no machine"));
}

#[tokio::test]
async fn the_blade_of_a_plotter_is_kept_and_a_blade_that_cannot_be_is_refused() {
    let file = file("knife");
    let mut client = Client::connect(start_with(config(&file)).await).await;
    client
        .send(ClientMessage::AddMachine {
            kind: Kind::HpglPlotter,
        })
        .await;
    let mut settings = client.state_until(|s| s.selected == 1).await.settings;
    assert_eq!((settings.knife_offset, settings.overcut), (0.0, 0.0));
    assert_eq!(settings.tool_time, 80.0);

    settings.knife_offset = 0.25;
    settings.tool_time = 60.0;
    settings.overcut = 0.5;
    settings.panel = 500.0;
    settings.feed_axis_y = true;
    set(&mut client, settings.clone()).await;
    client
        .state_until(|s| s.settings.knife_offset == 0.25)
        .await;
    let read = Config::load(&file).unwrap();
    assert_eq!(read.machines[1].knife_offset, 0.25);
    assert_eq!(read.machines[1].overcut, 0.5);
    assert_eq!(read.machines[1].panel, 500.0);
    assert!(read.machines[1].feed_axis_y);
    assert_eq!(read.machines[1].tool_time, 60.0);
    let mut bad = settings.clone();
    bad.panel = -1.0;
    set(&mut client, bad).await;
    assert!(client.error().await.contains("panel"));

    for value in [-1.0, 5000.0] {
        let mut bad = settings.clone();
        bad.tool_time = value;
        set(&mut client, bad).await;
        assert!(client.error().await.contains("tool_time"), "{value}");
    }

    for (offset, overcut) in [(-0.1, 0.0), (25.0, 0.0), (0.25, f64::NAN), (0.25, 9.0)] {
        let mut bad = settings.clone();
        bad.knife_offset = offset;
        bad.overcut = overcut;
        set(&mut client, bad).await;
        client.error().await;
    }
}

fn material(name: &str, feed: f64) -> Material {
    let row = format!("operation = \"cut\"\nthickness = 3\nfeed = {feed:.1}\npower_percent = 80");
    let mut material = Material::default();
    material.name = name.to_string();
    material.note = "two layers of tape".to_string();
    material.rows = vec![row.parse().unwrap()];
    material
}

#[tokio::test]
async fn materials_are_kept_in_the_file_and_a_prepared_job_stays() {
    let file = file("materials");
    let address = start_with(config(&file)).await;
    let mut client = Client::connect(address).await;
    let mut other = Client::connect(address).await;
    client.connect_machine("fake:laser").await;
    client.upload(square().0).await;
    client.uploaded().await;

    let materials = vec![material("Plywood", 250.0), material("card", 900.0)];
    client.send(ClientMessage::SetMaterials { materials }).await;

    // By name, whatever the case of its letters.
    let wanted = vec![material("card", 900.0), material("Plywood", 250.0)];
    let state = other.state_until(|s| s.materials == wanted).await;
    assert!(matches!(state.job, Job::Loaded { .. }), "{:?}", state.job);
    assert_eq!(Config::load(&file).unwrap().machine().materials, wanted);

    // A change of the settings leaves them.
    set(&mut client, changed()).await;
    let state = client.state_until(|s| s.settings == changed()).await;
    assert_eq!(state.materials, wanted);

    let read = Config::load(&file).unwrap();
    let mut later = Client::connect(start_with(read).await).await;
    assert_eq!(later.state_until(|_| true).await.materials, wanted);
}

#[test]
fn a_material_of_an_older_file_becomes_one_row() {
    let row = |kind: &str, values: &str| {
        let text = format!(
            "[[machines]]\nkind = \"{kind}\"\n[[machines.materials]]\nname = \"Plywood 3 mm\"\nvalues = {{ {values} }}\n"
        );
        let config = Config::from_toml(&text).unwrap();
        config.machine().materials[0].rows.clone()
    };
    let wanted = |text: &str| vec![text.parse::<toml::Table>().unwrap()];
    assert_eq!(
        row(
            "grbl-laser",
            "feed = 300.0, passes = 2, kind = { type = \"fill\", gap = 0.2, angle = 45.0 }"
        ),
        wanted("feed = 300.0\npasses = 2\noperation = \"fill\"\ngap = 0.2")
    );
    assert_eq!(
        row("hpgl-plotter", "tool = \"pen\", passes = 1"),
        wanted("operation = \"pen\"\npasses = 1")
    );
    assert_eq!(
        row("grbl-mill", "tool = 2, feed = 300"),
        wanted("tool = 2\nfeed = 300")
    );
}

#[tokio::test]
async fn a_material_without_a_name_is_refused_and_another_machine_has_its_own() {
    let mut client = Client::connect(start(true).await).await;
    for (names, wrong) in [([" ", "Card"], "name"), (["Card", "Card"], "two")] {
        let materials = names.map(|name| material(name, 1.0)).to_vec();
        client.send(ClientMessage::SetMaterials { materials }).await;
        assert!(client.error().await.contains(wrong));
    }
    let materials = vec![material("Plywood", 1.0)];
    client.send(ClientMessage::SetMaterials { materials }).await;
    client.state_until(|s| s.materials.len() == 1).await;

    let kind = Kind::HpglPlotter;
    client.send(ClientMessage::AddMachine { kind }).await;

    let state = client.state_until(|s| s.selected == 1).await;
    assert!(state.materials.is_empty());
}
