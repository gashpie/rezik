//! The settings of the machine: a client changes them, the server keeps them in its file.

mod common;

use common::*;
use server::config::Config;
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
        port: Some("/dev/serial/by-id/usb-laser".to_string()),
        baud: 57600,
        swap_xy: false,
        invert_x: false,
        invert_y: true,
        scale_x: 1.002,
        scale_y: 0.998,
        power_max: 255,
        jog_feed: 1500.0,
        homing: true,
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
    assert_eq!(MachineSettings::from(&read.machine), changed());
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
    assert_eq!(read.machine.port.as_deref(), Some("fake:laser"));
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
    assert_eq!(read.listen, config.listen);
    assert_eq!(read.fake, config.fake);
    assert_eq!(read.machine, config.machine);
    // A machine with no port is written without one, and reads back so.
    let none = Config::from_toml("").unwrap();
    assert_eq!(
        Config::from_toml(&none.to_toml()).unwrap().machine.port,
        None
    );
}
