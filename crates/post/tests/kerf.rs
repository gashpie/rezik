//! The width of the beam: the shapes come out in the size that was drawn.

use doc::{Affine, Document, Layer, LayerId, Object, ObjectId};
use toolpath::Op;

/// Squares and circles on one layer, each of its size with its middle at x, and as an object of its own.
fn drawing(kerf: f64, inside: bool, shapes: &[(&str, f64, f64)]) -> Document {
    let cut = doc::Cut {
        enabled: true,
        kerf,
        inside,
        ..Default::default()
    };
    let objects = shapes.iter().enumerate().map(|(k, &(shape, size, x))| {
        let middle = x - size / 2.0;
        Object {
            id: ObjectId(k as u64 + 2),
            layer: LayerId(1),
            paths: vec![match shape {
                "square" => geom::shapes::rectangle(size, size),
                "circle" => geom::shapes::ellipse(size, size),
                _ => geom::shapes::line(size, 0.0),
            }],
            image: None,
            transform: Affine::translate((middle, -size / 2.0)),
            tabs: None,
            text: None,
        }
    });
    Document {
        stock: Default::default(),
        objects: objects.collect(),
        layers: vec![Layer {
            id: LayerId(1),
            name: "cut".to_string(),
            color: [0, 0, 0],
            cut,
            plot: doc::Plot::default(),
            mill: doc::Mill::default(),
        }],
    }
}

/// The width in x of every cut, in the order of cutting, to a tenth of the tolerance of a curve.
fn widths(document: &Document) -> Vec<f64> {
    let mut cuts: Vec<Vec<f64>> = Vec::new();
    for op in cam::plan_document(document).unwrap().ops {
        match op {
            Op::Rapid(to) => cuts.push(vec![to.x]),
            Op::Feed { to, .. } => cuts.last_mut().unwrap().push(to.x),
            _ => {}
        }
    }
    let ends = |cut: Vec<f64>| {
        let high = cut.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        high - cut.iter().copied().fold(f64::INFINITY, f64::min)
    };
    cuts.into_iter().map(ends).collect()
}

fn near(widths: &[f64], wanted: &[f64]) {
    assert_eq!(widths.len(), wanted.len(), "{widths:?}");
    for (width, wanted) in widths.iter().zip(wanted) {
        assert!((width - wanted).abs() < 0.02, "{widths:?}, not {wanted}");
    }
}

/// A plate with a hole that is an object of its own, and a pin in the hole.
const PLATE: [(&str, f64, f64); 3] = [
    ("square", 40.0, 0.0),
    ("circle", 20.0, 0.0),
    ("circle", 10.0, 0.0),
];

#[test]
fn the_beam_goes_outside_a_part_and_inside_its_hole() {
    near(&widths(&drawing(0.0, false, &PLATE)), &[10.0, 20.0, 40.0]);
    near(&widths(&drawing(0.2, false, &PLATE)), &[10.2, 19.8, 40.2]);
    near(&widths(&drawing(0.2, true, &PLATE)), &[9.8, 20.2, 39.8]);
}

#[test]
fn the_direction_of_a_curve_does_not_matter() {
    let mut document = drawing(0.2, false, &PLATE);
    for object in &mut document.objects {
        object.transform = Affine::scale_non_uniform(-1.0, 1.0) * object.transform;
    }
    near(&widths(&document), &[10.2, 19.8, 40.2]);
}

#[test]
fn nothing_is_lost() {
    // A line has no side, and a hole smaller than the beam is cut as it is drawn.
    let shapes = [
        ("square", 40.0, 0.0),
        ("circle", 0.1, 0.0),
        ("line", 10.0, 50.0),
    ];
    near(&widths(&drawing(0.2, false, &shapes)), &[0.1, 40.2, 10.0]);
    // The same shape twice is no hole in itself.
    let twice = [("square", 40.0, 0.0); 2];
    near(&widths(&drawing(0.2, false, &twice)), &[40.2, 40.2]);
}

#[test]
fn a_tab_keeps_its_width_and_is_shown_on_the_outline() {
    let mut document = drawing(0.2, false, &PLATE[..1]);
    document.layers[0].cut.tabs = doc::LaserTabs {
        count: 4,
        width: 0.5,
    };
    let (mut at, mut dark) = ([0.0; 2], 0.0);
    for op in cam::plan_document(&document).unwrap().ops {
        if let Op::Rapid(to) | Op::Feed { to, .. } = &op {
            if matches!(op, Op::Feed { power: 0, .. }) {
                dark += (to.x - at[0]).hypot(to.y - at[1]);
            }
            at = [to.x, to.y];
        }
    }
    assert!((dark - 4.0 * 0.7).abs() < 0.02, "{dark}");

    // The drawing shows the same way, open over the tabs. It starts and ends at a corner.
    let burned = cam::burned(&document, None);
    assert_eq!(burned.len(), 5);
    let length = |line: &cam::Burned| -> f64 {
        let step = |w: &[[f64; 2]]| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        line.points.windows(2).map(step).sum()
    };
    let round = 160.0 + 0.2 * std::f64::consts::PI;
    let all: f64 = burned.iter().map(length).sum();
    assert!((all + dark - round).abs() < 0.03, "{all} and {dark}");
    document.layers[0].cut.kerf = 0.0;
    assert!(cam::burned(&document, None).is_empty());
    document.layers[0].cut.kerf = 0.2;

    let tabs = cam::automatic_tabs(&document);
    assert_eq!(tabs.len(), 4);
    for (_, [x, y]) in tabs {
        assert!((x.abs().max(y.abs()) - 20.0).abs() < 1e-6, "{x} {y}");
    }
}
