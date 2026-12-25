use server::protocol::*;
use testkit::Snapshots;

fn json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap()
}

#[test]
fn every_message_of_the_client_has_a_fixed_shape() {
    let cases = [
        (ClientMessage::ListPorts, r#"{"type":"ListPorts"}"#),
        (
            ClientMessage::Connect {
                port: "fake:laser".to_string(),
            },
            r#"{"type":"Connect","port":"fake:laser"}"#,
        ),
        (ClientMessage::Disconnect, r#"{"type":"Disconnect"}"#),
        (ClientMessage::Start, r#"{"type":"Start"}"#),
        (
            ClientMessage::Laid { x: 5.0, y: -2.5 },
            r#"{"type":"Laid","x":5.0,"y":-2.5}"#,
        ),
        (ClientMessage::Pause, r#"{"type":"Pause"}"#),
        (ClientMessage::Resume, r#"{"type":"Resume"}"#),
        (ClientMessage::Stop, r#"{"type":"Stop"}"#),
        (ClientMessage::Unlock, r#"{"type":"Unlock"}"#),
        (ClientMessage::SetOrigin, r#"{"type":"SetOrigin"}"#),
        (
            ClientMessage::Jog { dx: 1.5, dy: -10.0 },
            r#"{"type":"Jog","dx":1.5,"dy":-10.0}"#,
        ),
        (ClientMessage::JogCancel, r#"{"type":"JogCancel"}"#),
        (ClientMessage::Outline, r#"{"type":"Outline"}"#),
        (ClientMessage::GoToOrigin, r#"{"type":"GoToOrigin"}"#),
        (ClientMessage::Home, r#"{"type":"Home"}"#),
    ];
    for (message, text) in cases {
        assert_eq!(json(&message), text);
        assert_eq!(
            serde_json::from_str::<ClientMessage>(text).unwrap(),
            message
        );
    }
}

#[test]
fn every_message_of_the_server_has_a_fixed_shape() {
    let hello = ServerMessage::Hello {
        protocol: PROTOCOL_VERSION,
        server: "rezik 0.3.0".to_string(),
        problem: None,
    };
    assert_eq!(
        json(&hello),
        r#"{"type":"Hello","protocol":8,"server":"rezik 0.3.0","problem":null}"#
    );

    let ports = ServerMessage::Ports {
        ports: vec!["fake:laser".to_string()],
    };
    assert_eq!(json(&ports), r#"{"type":"Ports","ports":["fake:laser"]}"#);

    // The answer to an uploaded toolpath, to the client that sent it.
    let uploaded = ServerMessage::Uploaded { lines: 12 };
    assert_eq!(json(&uploaded), r#"{"type":"Uploaded","lines":12}"#);

    let error = ServerMessage::Error {
        message: "no job".to_string(),
        fault: Fault::Other,
    };
    assert_eq!(
        json(&error),
        r#"{"type":"Error","message":"no job","fault":"Other"}"#
    );
    // A failure that a client explains in the language of the user.
    let denied = ServerMessage::Error {
        message: "cannot open /dev/ttyUSB0: Permission denied".to_string(),
        fault: Fault::PortDenied,
    };
    assert_eq!(
        json(&denied),
        r#"{"type":"Error","message":"cannot open /dev/ttyUSB0: Permission denied","fault":"PortDenied"}"#
    );
    let lost = Connection::Lost {
        reason: "the machine closed the connection".to_string(),
        fault: Fault::LineBroken,
    };
    assert_eq!(
        json(&lost),
        r#"{"type":"Lost","reason":"the machine closed the connection","fault":"LineBroken"}"#
    );

    let state = ServerMessage::State {
        snapshot: Snapshot {
            connection: Connection::Connected {
                port: "fake:laser".to_string(),
                version: Some("1.5C".to_string()),
            },
            status: Some(MachineStatus {
                state: "Run".to_string(),
                position: Some((1.5, 0.0, 0.0)),
                work_position: Some((0.5, -1.0, 0.0)),
                probe: false,
            }),
            job: Job::Running {
                acked: 3,
                total: 10,
                paused: false,
            },
            time: Some(JobTime {
                estimate: 60,
                left: 45,
                worked: 15,
                waited: 0,
            }),
            origin_set: true,
            alarm: Some(9),
            ..Snapshot::default()
        },
    };
    assert_eq!(
        json(&state),
        concat!(
            r#"{"type":"State","snapshot":{"connection":{"type":"Connected","port":"fake:laser","version":"1.5C"},"#,
            r#""status":{"state":"Run","position":[1.5,0.0,0.0],"work_position":[0.5,-1.0,0.0],"probe":false},"#,
            r#""job":{"type":"Running","acked":3,"total":10,"paused":false},"time":{"estimate":60,"left":45,"worked":15,"waited":0},"broken":null,"laid":null,"origin_set":true,"z_set":false,"alarm":9,"feed_percent":100,"power_percent":100,"homing_allowed":false,"settings":{"name":"Laser","kind":"grbl-laser","port":null,"auto_connect":true,"baud":115200,"swap_xy":false,"invert_x":false,"invert_y":false,"scale_x":1.0,"scale_y":1.0,"power_max":1000,"jog_feed":3000.0,"homing":false,"speed":100.0,"speed_control":false,"knife_offset":0.0,"overcut":0.0,"panel":0.0,"feed_axis_y":false,"tool_time":80.0,"spindle_control":false,"probe":true,"probe_plate":20.0,"tools":[]},"#,
            r#""materials":[],"abilities":{"jog":true,"origin":true,"unlock":true,"z":false,"feed":true,"power":true},"machines":[{"name":"Laser","kind":"grbl-laser"}],"selected":0}}"#
        )
    );
}

#[test]
fn the_first_state_of_a_server_is_disconnected_with_no_job() {
    let snapshot = Snapshot::default();

    assert_eq!(snapshot.connection, Connection::Disconnected);
    assert_eq!(snapshot.status, None);
    assert_eq!(snapshot.job, Job::None);
    assert!(!snapshot.origin_set);
}

#[test]
fn a_message_that_is_not_known_does_not_parse() {
    assert!(serde_json::from_str::<ClientMessage>(r#"{"type":"Explode"}"#).is_err());
    assert!(serde_json::from_str::<ClientMessage>(r#"{"type":"Connect"}"#).is_err());
}

/// `ui/src/lib/protocol.ts` is made from the Rust types, and a change of them shows as a failed
/// snapshot, which is updated only on purpose (`UPDATE_SNAPSHOTS=1`).
#[test]
fn the_typescript_types_are_the_snapshot() {
    let file =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/src/lib/protocol.ts");
    let mut snapshots = Snapshots::new();
    snapshots.check("protocol.ts", &file, &typescript());
    snapshots.finish("UPDATE_SNAPSHOTS=1 cargo test -p server --test protocol");
}
