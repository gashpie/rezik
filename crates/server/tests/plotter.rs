//! A plotter through the server: a machine of another kind, which gets HPGL at the pace of its
//! speed, has no origin of the application and cannot be moved from it.

mod common;

use common::*;
use server::config::{Config, Kind};
use server::protocol::*;
use toolpath::{Op, Point, RasterLine, Toolpath};

/// A server whose only machine is a plotter that is fast, so that a test does not wait.
async fn plotter() -> Client {
    let config = Config::from_toml(
        "fake = true\n[[machines]]\nname = \"Plotter\"\nkind = \"hpgl-plotter\"\nbaud = 9600\nspeed = 20000.0",
    )
    .unwrap();
    Client::connect(start_with(config).await).await
}

/// A zigzag of cuts, each 10 mm long, as the bytes of a toolpath.
fn zigzag(moves: usize) -> Vec<u8> {
    let point = |i: usize| Point {
        x: i as f64 * 10.0,
        y: (i % 2) as f64,
        z: 0.0,
    };
    let mut ops = vec![Op::Rapid(point(0))];
    ops.extend((1..=moves).map(|i| Op::Feed {
        to: point(i),
        power: 255,
        feed: 600.0,
    }));
    toolpath::to_bytes(&Toolpath { ops }).unwrap()
}

#[tokio::test]
async fn a_job_runs_on_the_plotter_without_an_origin_of_the_application() {
    let mut client = plotter().await;
    let state = client.state_until(|_| true).await;
    assert_eq!(state.settings.kind, Kind::HpglPlotter);
    assert!(!state.abilities.origin);

    client.connect_machine("fake:plotter").await;
    let state = client.state_until(|s| s.status.is_some()).await;
    let status = state.status.unwrap();
    assert_eq!(status.state, "Idle");
    assert_eq!(status.position, None);
    let Connection::Connected { version, .. } = state.connection else {
        panic!("not connected");
    };
    assert_eq!(version, None);

    // The square of the samples: IN, four cuts after the way there, and the tool up.
    let (bytes, _) = square();
    client.upload(bytes).await;
    assert_eq!(client.uploaded().await, 7);

    client.send(ClientMessage::Start).await;
    client
        .state_until(|s| matches!(s.job, Job::Running { .. }))
        .await;
    let state = client.state_until(|s| s.job == Job::Finished).await;
    assert!(!state.origin_set);
}

#[tokio::test]
async fn the_outline_runs_and_leaves_the_job_ready() {
    let mut client = plotter().await;
    client.connect_machine("fake:plotter").await;
    client.upload(zigzag(4)).await;
    let lines = client.uploaded().await;

    client.send(ClientMessage::Outline).await;
    client
        .state_until(|s| matches!(s.job, Job::Running { .. }))
        .await;

    let state = client
        .state_until(|s| matches!(s.job, Job::Loaded { .. }))
        .await;
    assert_eq!(state.job, Job::Loaded { lines });
}

#[tokio::test]
async fn a_plotter_that_takes_its_speed_is_told_it_before_the_job() {
    let mut client = plotter().await;
    let settings = client.state_until(|_| true).await.settings;
    assert!(!settings.speed_control);
    client.upload(square().0).await;
    assert_eq!(client.uploaded().await, 7);

    let settings = MachineSettings {
        speed: 105.0,
        speed_control: true,
        ..settings
    };
    client.send(ClientMessage::SetSettings { settings }).await;
    client.state_until(|s| s.settings.speed_control).await;
    // One command more: the speed.
    client.upload(square().0).await;
    assert_eq!(client.uploaded().await, 8);
    client.connect_machine("fake:plotter").await;
    client.send(ClientMessage::Start).await;
    client.state_until(|s| s.job == Job::Finished).await;
}

#[tokio::test]
async fn a_speed_that_is_changed_while_connected_is_also_the_pace_of_the_sending() {
    let mut client = plotter().await;
    let settings = MachineSettings {
        speed: 1000.0,
        speed_control: true,
        tool_time: 0.0,
        ..client.state_until(|_| true).await.settings
    };
    let slow = MachineSettings {
        speed: 20.0,
        ..settings.clone()
    };
    client.send(ClientMessage::SetSettings { settings }).await;
    client.state_until(|s| s.settings.speed == 1000.0).await;
    client.connect_machine("fake:plotter").await;
    client
        .send(ClientMessage::SetSettings { settings: slow })
        .await;
    client.state_until(|s| s.settings.speed == 20.0).await;
    client.upload(square().0).await;
    client.uploaded().await;

    let start = std::time::Instant::now();
    client.send(ClientMessage::Start).await;
    let state = client.state_until(|s| s.job == Job::Finished).await;

    let counted = f64::from(state.time.unwrap().estimate);
    let took = start.elapsed().as_secs_f64();
    // It is counted in whole seconds, rounded up.
    assert!(
        counted >= 2.0 && took > counted - 1.1,
        "{took} s, counted {counted} s"
    );
}

#[tokio::test]
async fn what_is_done_on_the_panel_is_refused_and_says_so() {
    let mut client = plotter().await;
    client.connect_machine("fake:plotter").await;

    for message in [
        ClientMessage::SetOrigin,
        ClientMessage::Jog { dx: 1.0, dy: 0.0 },
        ClientMessage::GoToOrigin,
        ClientMessage::Unlock,
        ClientMessage::Home,
    ] {
        client.send(message).await;
        let error = client.error().await;
        assert!(error.contains("panel"), "{error}");
    }
}

#[tokio::test]
async fn a_fake_machine_of_the_other_kind_is_refused() {
    let mut client = plotter().await;
    client
        .send(ClientMessage::Connect {
            port: "fake:laser".to_string(),
        })
        .await;
    assert!(client.error().await.contains("kind"));

    // And the plotter on the laser.
    let mut laser = Client::connect(start(true).await).await;
    laser
        .send(ClientMessage::Connect {
            port: "fake:plotter".to_string(),
        })
        .await;
    assert!(laser.error().await.contains("kind"));
}

#[tokio::test]
async fn an_engraving_is_refused_by_the_plotter() {
    let mut client = plotter().await;
    let raster = Toolpath {
        ops: vec![Op::Raster(RasterLine {
            start: Point {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            end: Point {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            },
            step: 0.1,
            feed: 600.0,
            power: vec![255; 10],
        })],
    };

    client.upload(toolpath::to_bytes(&raster).unwrap()).await;

    let error = client.error().await;
    assert!(
        error.contains("HPGL") && error.contains("engraving"),
        "{error}"
    );
}

#[tokio::test]
async fn a_stop_ends_the_job_of_the_plotter() {
    let mut client = plotter().await;
    // A plotter that is slow enough to be stopped: 60 cuts of 10 mm at 400 mm/s.
    let mut settings = client.state_until(|_| true).await.settings;
    settings.speed = 400.0;
    client.send(ClientMessage::SetSettings { settings }).await;
    client.state_until(|s| s.settings.speed == 400.0).await;
    client.connect_machine("fake:plotter").await;
    client.upload(zigzag(60)).await;
    client.uploaded().await;

    client.send(ClientMessage::Start).await;
    client
        .state_until(|s| matches!(s.job, Job::Running { acked, .. } if acked > 3))
        .await;
    client.send(ClientMessage::Stop).await;

    client.state_until(|s| s.job == Job::Stopped).await;
}

#[tokio::test]
async fn a_line_that_breaks_fails_the_job_and_loses_the_plotter() {
    let mut client = plotter().await;
    client.connect_machine("fake:plotter?drop=5").await;
    client.upload(zigzag(60)).await;
    client.uploaded().await;

    client.send(ClientMessage::Start).await;

    let state = client
        .state_until(|s| matches!(s.connection, Connection::Lost { .. }))
        .await;
    assert!(matches!(state.job, Job::Failed { .. }));
    let Connection::Lost { fault, .. } = state.connection else {
        unreachable!();
    };
    assert_eq!(fault, Fault::LineBroken);
}

#[tokio::test]
async fn the_fake_plotter_is_offered_with_the_other_fake_machines() {
    let mut client = plotter().await;

    client.send(ClientMessage::ListPorts).await;

    loop {
        if let ServerMessage::Ports { ports } = client.next().await {
            assert!(ports.contains(&"fake:plotter".to_string()));
            assert!(ports.contains(&"fake:laser".to_string()));
            break;
        }
    }
}

#[tokio::test]
async fn what_a_fake_plotter_did_is_drawn_when_the_configuration_asks_for_it() {
    let folder = std::env::temp_dir().join(format!("rezik-pictures-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut config = Config::from_toml(
        "fake = true\n[[machines]]\nname = \"Plotter\"\nkind = \"hpgl-plotter\"\nspeed = 20000.0",
    )
    .unwrap();
    config.pictures = Some(folder.clone());
    let mut client = Client::connect(start_with(config).await).await;
    client.connect_machine("fake:plotter").await;
    client.upload(zigzag(4)).await;
    client.uploaded().await;
    // The second job is drawn alone, and not over the first one.
    for _ in 0..2 {
        client.send(ClientMessage::Start).await;
        client
            .state_until(|s| matches!(s.job, Job::Running { .. }))
            .await;
        client.state_until(|s| s.job == Job::Finished).await;
    }
    let picture = std::fs::read_to_string(folder.join("plotter.svg")).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(picture.contains("Cut: 40.00 × 1.00 mm"), "{picture}");
    assert!(picture.contains("40 mm long"), "{picture}");
}

/// Where the points of the cuts in the picture of a plotter are, in mm of the machine.
fn drawn(picture: &str) -> Vec<[f64; 2]> {
    picture
        .lines()
        .filter(|line| line.contains("stroke=\"hsl("))
        .flat_map(|line| {
            let d = line.split(" d=\"").nth(1).unwrap();
            d[..d.find('"').unwrap()]
                .split(['M', 'L'])
                .skip(1)
                .map(|point| {
                    let (x, y) = point.split_once(' ').unwrap();
                    [x.parse().unwrap(), -y.parse::<f64>().unwrap()]
                })
                .collect::<Vec<[f64; 2]>>()
        })
        .collect()
}

#[tokio::test]
async fn a_cut_around_a_print_lies_on_a_sheet_that_is_crooked_and_stretched() {
    let folder = std::env::temp_dir().join(format!("rezik-sheet-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    // As the plotter of the maintainer: the axes swapped and inverted, and a scale.
    let mut config = Config::from_toml(
        "fake = true\n[[machines]]\nname = \"Plotter\"\nkind = \"hpgl-plotter\"\nspeed = 20000.0\n[machines.profile]\nswap_xy = true\ninvert_x = true\ninvert_y = true\nscale_x = 0.98\nscale_y = 0.985",
    )
    .unwrap();
    config.pictures = Some(folder.clone());
    let mut client = Client::connect(start_with(config).await).await;
    client.connect_machine("fake:plotter").await;

    let marks = [
        [-10.0, -10.0],
        [290.0, -10.0],
        [-10.0, 190.0],
        [290.0, 190.0],
    ];
    // The sheet, in mm of the drawing from the origin of the plotter, which is a few mm before the mark at the bottom right:
    // stretched, skewed by a fifth of a degree and turned by a degree and a half.
    let on_the_sheet = |[x, y]: [f64; 2]| {
        let (x, y) = ((x - 290.0) * 1.004, (y - 190.0) * 0.997);
        let x = x + 0.0035 * y;
        let (sin, cos) = 1.5_f64.to_radians().sin_cos();
        [x * cos - y * sin - 8.0, x * sin + y * cos - 9.0]
    };
    // What the machine reports, turned back into the drawing.
    let back = |[x, y]: [f64; 2]| [-y / 0.985, -x / 0.98];

    // The user moves the head by tenths of a millimetre until it is as near as it gets.
    let mut found = [[0.0; 2]; 4];
    for (mark, found) in marks.iter().zip(&mut found) {
        let [x, y] = on_the_sheet(*mark).map(|v| (v * 10.0).round() / 10.0);
        client.send(ClientMessage::Aim { x, y }).await;
        let near = |s: &Snapshot| {
            let (px, py, _) = s.status.as_ref()?.position?;
            let [px, py] = back([px, py]);
            ((px - x).hypot(py - y) < 0.05).then_some([px, py])
        };
        let state = client.state_until(|s| near(s).is_some()).await;
        assert_eq!(state.status.as_ref().unwrap().state, "Idle");
        *found = near(&state).unwrap();
    }

    let shape: Vec<[f64; 2]> = (0..=60)
        .map(|k| {
            let (sin, cos) = (f64::from(k) * std::f64::consts::TAU / 60.0).sin_cos();
            let far = if k % 2 == 0 { 1.0 } else { 0.8 };
            [140.0 + 139.0 * far * cos, 90.0 + 89.0 * far * sin]
        })
        .collect();
    let point = |[x, y]: [f64; 2]| Point { x, y, z: 0.0 };
    let mut ops = vec![Op::Rapid(point(shape[0]))];
    ops.extend(shape[1..].iter().map(|&p| Op::Feed {
        to: point(p),
        power: 255,
        feed: 0.0,
    }));
    let job = cam::sheet::lay(Toolpath { ops }, &cam::sheet::Sheet { marks, found }).unwrap();
    client.upload(toolpath::to_bytes(&job).unwrap()).await;
    client.uploaded().await;
    client.send(ClientMessage::Start).await;
    client.state_until(|s| s.job == Job::Finished).await;

    let picture = std::fs::read_to_string(folder.join("plotter.svg")).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    let cut = drawn(&picture);
    assert_eq!(cut.len(), shape.len(), "{picture}");
    let off = cut.iter().zip(&shape).map(|(cut, drawn)| {
        let (cut, print) = (back(*cut), on_the_sheet(*drawn));
        (cut[0] - print[0]).hypot(cut[1] - print[1])
    });
    let off = off.fold(0.0, f64::max);
    println!("the cut is at most {off:.3} mm from the print");
    assert!(off < 0.1, "{off}");
}

#[tokio::test]
async fn the_head_of_a_plotter_is_not_sent_before_its_origin() {
    let mut client = plotter().await;
    client.connect_machine("fake:plotter").await;
    client.send(ClientMessage::Aim { x: -0.5, y: 3.0 }).await;
    assert!(client.error().await.contains("before the origin"));
    client
        .send(ClientMessage::Aim {
            x: f64::NAN,
            y: 3.0,
        })
        .await;
    client.error().await;
}
