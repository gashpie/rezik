//! Tabs of a laser: it is dark over them in every pass, and the head goes on at the same speed.

use doc::{Affine, Document, Layer, LayerId, Object, ObjectId, Point};
use toolpath::{Op, Toolpath};

/// Two squares of 10 mm, 100 mm apart, cut in two passes with `count` tabs of 1 mm.
fn squares(count: u32, first: Option<Vec<Point>>) -> Document {
    let mut layer = Layer {
        id: LayerId(1),
        name: "cut".to_string(),
        color: [0, 0, 0],
        cut: doc::Cut::default(),
        plot: doc::Plot::default(),
        mill: doc::Mill::default(),
    };
    layer.cut.enabled = true;
    layer.cut.passes = 2;
    layer.cut.power_percent = 100.0;
    layer.cut.tabs = doc::LaserTabs { count, width: 1.0 };
    let square = |id, x, tabs| Object {
        id: ObjectId(id),
        layer: LayerId(1),
        paths: vec![geom::shapes::rectangle(10.0, 10.0)],
        image: None,
        transform: Affine::translate((x, 0.0)),
        tabs,
        text: None,
    };
    Document {
        stock: Default::default(),
        layers: vec![layer],
        objects: vec![square(2, 0.0, first), square(3, 100.0, None)],
    }
}

/// The places where the laser is dark on its way, each from where to where.
fn dark(toolpath: &Toolpath) -> Vec<[f64; 4]> {
    let mut at = [0.0, 0.0];
    let mut dark = Vec::new();
    for op in &toolpath.ops {
        if let Op::Feed { to, power: 0, .. } = op {
            dark.push([at[0], at[1], to.x, to.y].map(|v| (v * 1000.0).round() / 1000.0));
        }
        if let Op::Rapid(to) | Op::Feed { to, .. } = op {
            at = [to.x, to.y];
        }
    }
    dark
}

#[test]
fn the_laser_is_dark_over_the_tabs_in_every_pass() {
    let toolpath = cam::plan_document(&squares(2, None)).unwrap();

    // A quarter and three quarters of the way round, which is a corner of the side of 10 mm.
    let dark = dark(&toolpath);
    let long: f64 = dark
        .iter()
        .map(|d| (d[2] - d[0]).hypot(d[3] - d[1]))
        .sum::<f64>();
    assert!(
        (long - 8.0).abs() < 1e-6,
        "2 squares, 2 passes, 2 tabs: {dark:?}"
    );
    assert_eq!(dark[..dark.len() / 4], dark[dark.len() / 4..dark.len() / 2]);

    // The head does not stop: it goes on with G1 and no power, and the same feed.
    let lines = post::gcode(&toolpath, &post::Profile::default()).unwrap();
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("G1") && l.ends_with("S0")),
        "{lines:?}"
    );
    assert_eq!(
        lines.iter().filter(|l| l.contains('F')).count(),
        1,
        "{lines:?}"
    );
}

#[test]
fn tabs_by_hand_are_where_they_were_put_and_the_other_shape_keeps_its_own() {
    let document = squares(2, Some(vec![Point::new(5.0, 0.0)]));
    let dark = dark(&cam::plan_document(&document).unwrap());
    let first: Vec<_> = dark.iter().filter(|d| d[0] < 50.0).collect();
    assert_eq!(first, [&[4.5, 0.0, 5.5, 0.0], &[4.5, 0.0, 5.5, 0.0]]);
    assert!(dark.len() > 2);

    let automatic = cam::automatic_tabs(&document);
    assert_eq!(automatic.len(), 2);
    assert!(automatic.iter().all(|(id, _)| *id == ObjectId(3)));
}

#[test]
fn without_tabs_the_laser_is_never_dark_and_a_shape_too_small_gets_none() {
    assert!(dark(&cam::plan_document(&squares(0, None)).unwrap()).is_empty());
    assert!(dark(&cam::plan_document(&squares(40, None)).unwrap()).is_empty());
}
