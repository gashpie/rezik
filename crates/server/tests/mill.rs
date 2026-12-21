//! A mill through the server: a machine of GRBL like the laser, added as a kind of its own.

mod common;

use common::*;
use server::config::{Config, Kind};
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
            unlock: true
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
