//! A layer that fills: the closed shapes of its objects are covered with parallel lines.

use doc::{Affine, BezPath, Cut, Document, Fill, Kind, Layer, LayerId, Object, ObjectId};
use toolpath::{Op, Point};

fn layer(kind: Kind, passes: u32) -> Layer {
    let cut = Cut {
        kerf: 0.0,
        inside: false,
        lead: 0.0,
        air: false,
        tabs: Default::default(),
        own: false,
        enabled: true,
        power_percent: 100.0,
        feed: 1500.0,
        passes,
        kind,
    };
    Layer {
        plot: doc::Plot::default(),
        mill: doc::Mill::default(),
        id: LayerId(1),
        name: "fill".to_string(),
        color: [0, 0, 0],
        cut,
    }
}

fn object(id: u64, paths: &[&str], transform: Affine) -> Object {
    let paths = paths
        .iter()
        .map(|d| BezPath::from_svg(d).unwrap())
        .collect();
    Object {
        tabs: None,
        text: None,
        id: ObjectId(id),
        layer: LayerId(1),
        paths,
        image: None,
        transform,
    }
}

fn fill(gap: f64, angle: f64) -> Kind {
    Kind::Fill(Fill {
        gap,
        angle,
        rings: false,
    })
}

fn at(x: f64, y: f64) -> Point {
    Point { x, y, z: 0.0 }
}

const SQUARE: &str = "M 0 0 H 10 V 10 H 0 Z";

#[test]
fn a_filled_square_is_a_rapid_and_a_cut_for_every_line() {
    let document = Document {
        stock: Default::default(),
        layers: vec![layer(fill(5.0, 0.0), 1)],
        objects: vec![object(1, &[SQUARE], Affine::IDENTITY)],
    };

    let ops = cam::plan_document(&document).unwrap().ops;

    // Lines at y = 2.5 and 7.5, the second one back.
    let cut = |x: f64, y: f64| Op::Feed {
        to: at(x, y),
        power: 255,
        feed: 1500.0,
    };
    assert_eq!(
        ops,
        [
            Op::Rapid(at(0.0, 2.5)),
            cut(10.0, 2.5),
            Op::Rapid(at(10.0, 7.5)),
            cut(0.0, 7.5)
        ]
    );
}

#[test]
fn the_fill_follows_the_matrix_of_the_object() {
    // Twice as large and moved: the square is 20 mm from (100, 0), and the gap is still 5 mm.
    let placed = Affine::translate((100.0, 0.0)) * Affine::scale(2.0);
    let document = Document {
        stock: Default::default(),
        layers: vec![layer(fill(5.0, 0.0), 1)],
        objects: vec![object(1, &[SQUARE], placed)],
    };

    let ops = cam::plan_document(&document).unwrap().ops;

    let rapids: Vec<(f64, f64)> = ops
        .iter()
        .filter_map(|op| {
            if let Op::Rapid(p) = op {
                Some((p.x, p.y))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        rapids,
        [(100.0, 2.5), (120.0, 7.5), (100.0, 12.5), (120.0, 17.5)]
    );
}

#[test]
fn a_path_inside_another_is_a_hole_and_an_open_path_is_not_filled() {
    // The letter O as one object of two paths, and a line.
    let ring = object(
        1,
        &["M 0 0 H 10 V 10 H 0 Z", "M 4 4 H 6 V 6 H 4 Z"],
        Affine::IDENTITY,
    );
    let open = object(2, &["M 20 0 L 30 10"], Affine::IDENTITY);
    let document = Document {
        stock: Default::default(),
        layers: vec![layer(fill(2.0, 0.0), 1)],
        objects: vec![ring, open],
    };

    let ops = cam::plan_document(&document).unwrap().ops;

    let cuts = ops
        .iter()
        .filter(|op| matches!(op, Op::Feed { .. }))
        .count();
    assert_eq!(
        cuts, 6,
        "five lines, and the one through the hole is two pieces"
    );
    assert!(ops.iter().all(|op| match op {
        Op::Rapid(p) | Op::Feed { to: p, .. } => p.x <= 10.0,
        _ => false,
    }));
}

#[test]
fn every_object_is_filled_on_its_own_and_the_passes_repeat_it() {
    // Two squares that overlap: each is filled whole, the overlap is not a hole.
    let first = object(1, &[SQUARE], Affine::IDENTITY);
    let second = object(2, &[SQUARE], Affine::translate((5.0, 0.0)));
    let once = Document {
        stock: Default::default(),
        layers: vec![layer(fill(5.0, 0.0), 1)],
        objects: vec![first.clone(), second.clone()],
    };
    let twice = Document {
        stock: Default::default(),
        layers: vec![layer(fill(5.0, 0.0), 2)],
        objects: vec![first, second],
    };

    let one = cam::plan_document(&once).unwrap().ops;
    let two = cam::plan_document(&twice).unwrap().ops;

    assert_eq!(one.len(), 8, "two lines for each square");
    assert_eq!(two.len(), 16);
    assert_eq!(&two[..4], [&one[..4], &one[..4]].concat().get(..4).unwrap());
    assert_eq!(
        &two[4..8],
        &one[..4],
        "the first square again before the second"
    );
}

#[test]
fn a_gap_that_is_not_a_length_is_an_error() {
    for gap in [0.0, -0.1, f64::NAN] {
        let document = Document {
            stock: Default::default(),
            layers: vec![layer(fill(gap, 0.0), 1)],
            objects: vec![object(1, &[SQUARE], Affine::IDENTITY)],
        };
        let error = cam::plan_document(&document).unwrap_err();
        assert!(error.to_string().contains("gap"), "{error}");
    }
    // A gap far too small for the size.
    let tiny = Document {
        stock: Default::default(),
        layers: vec![layer(fill(1e-7, 0.0), 1)],
        objects: vec![object(1, &[SQUARE], Affine::IDENTITY)],
    };
    assert!(cam::plan_document(&tiny).is_err());
}

/// The sample `tests/fill/letters.svg`: letters as curves, with holes, filled at two angles. A
/// change of the fill shows as a changed file, which is updated only on purpose.
#[test]
fn the_sample_text_gives_the_toolpath_that_is_expected() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fill");
    let svg = std::fs::read_to_string(dir.join("letters.svg")).unwrap();
    let mut snapshots = testkit::Snapshots::new();
    let ringed = Kind::Fill(Fill {
        gap: 0.5,
        angle: 0.0,
        rings: true,
    });
    for (name, kind) in [
        ("flat", fill(0.5, 0.0)),
        ("slanted", fill(0.5, 45.0)),
        ("rings", ringed),
    ] {
        let mut editor = doc::Editor::new(Document::default());
        let command = doc::import_svg(&mut editor, &svg).unwrap();
        editor.apply(command).unwrap();
        let mut text = editor.document().layers[0].clone();
        text.cut = Cut {
            kerf: 0.0,
            inside: false,
            lead: 0.0,
            air: false,
            tabs: Default::default(),
            own: false,
            enabled: true,
            power_percent: 30.0,
            feed: 2000.0,
            passes: 1,
            kind,
        };
        editor.apply(doc::Command::UpdateLayer(text)).unwrap();
        let toolpath = cam::plan_document(editor.document()).unwrap();
        assert!(
            toolpath.ops.len() > 40,
            "{name}: only {} moves",
            toolpath.ops.len()
        );
        snapshots.check(
            name,
            &dir.join(format!("letters.{name}.txt")),
            &toolpath::to_text(&toolpath),
        );
    }
    snapshots.finish("UPDATE_SNAPSHOTS=1 cargo test -p cam --test fill");
}

/// The lines of a fill with rings.
fn rings(gap: f64, paths: &[&str]) -> Vec<Vec<[f64; 2]>> {
    let kind = Kind::Fill(Fill {
        gap,
        angle: 0.0,
        rings: true,
    });
    let document = Document {
        stock: Default::default(),
        layers: vec![layer(kind, 1)],
        objects: vec![object(1, paths, Affine::IDENTITY)],
    };
    let mut rings: Vec<Vec<[f64; 2]>> = Vec::new();
    for op in cam::plan_document(&document).unwrap().ops {
        match op {
            Op::Rapid(p) => rings.push(vec![[p.x, p.y]]),
            Op::Feed { to, .. } => rings.last_mut().unwrap().push([to.x, to.y]),
            other => panic!("{other:?}"),
        }
    }
    rings
}

/// How far the point is from the nearest cut.
fn from_cut(rings: &[Vec<[f64; 2]>], p: [f64; 2]) -> f64 {
    rings
        .iter()
        .flat_map(|ring| ring.windows(2))
        .map(|w| {
            let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
            let along = ((p[0] - w[0][0]) * d[0] + (p[1] - w[0][1]) * d[1])
                / (d[0] * d[0] + d[1] * d[1]).max(1e-12);
            let t = along.clamp(0.0, 1.0);
            (p[0] - w[0][0] - d[0] * t).hypot(p[1] - w[0][1] - d[1] * t)
        })
        .fold(f64::INFINITY, f64::min)
}

fn width(ring: &[[f64; 2]]) -> f64 {
    let x = ring.iter().map(|p| p[0]);
    x.clone().fold(f64::NEG_INFINITY, f64::max) - x.fold(f64::INFINITY, f64::min)
}

#[test]
fn rings_go_along_the_outline_a_gap_apart_from_the_middle_out() {
    let rings = rings(2.0, &[SQUARE]);

    // Half a gap from the edge, a gap further, and one between the sides that are two gaps apart.
    let widths: Vec<f64> = rings.iter().map(|ring| width(ring)).collect();
    assert_eq!(widths.len(), 3, "{widths:?}");
    for (width, expected) in widths.iter().zip([2.0, 4.0, 8.0]) {
        assert!((width - expected).abs() < 1e-6, "{widths:?}");
    }
    assert!(rings.iter().all(|ring| ring.first() == ring.last()));
}

#[test]
fn rings_leave_no_strip_in_the_middle_at_any_width() {
    // Along the middle of a strip, away from its ends, there is a cut within half a gap.
    for tenths in 11..60 {
        let wide = f64::from(tenths) / 10.0;
        let strip = format!("M 0 0 H 40 V {wide} H 0 Z");
        let rings = rings(1.0, &[&strip]);
        for k in 0..=100 {
            let y = wide * f64::from(k) / 100.0;
            let far = from_cut(&rings, [20.0, y]);
            assert!(far <= 0.5 + 1e-6, "{wide} mm wide, at {y}: {far}");
        }
    }
}

#[test]
fn rings_keep_out_of_a_hole_and_fill_what_lies_in_it() {
    // A frame with a hole, and a small square in the hole.
    let paths = [
        "M 0 0 H 20 V 20 H 0 Z",
        "M 4 4 H 16 V 16 H 4 Z",
        "M 8 8 H 12 V 12 H 8 Z",
    ];
    let rings = rings(0.9, &paths);

    for x in 0..=200 {
        let p = [f64::from(x) / 10.0, 10.0];
        let hole = (4.0..8.0).contains(&p[0]) || (12.0..=16.0).contains(&p[0]);
        let far = from_cut(&rings, p);
        if hole {
            let edge = [4.0, 8.0, 12.0, 16.0]
                .map(|e: f64| (e - p[0]).abs())
                .into_iter()
                .fold(f64::INFINITY, f64::min);
            assert!(far >= edge + 0.45 - 1e-6, "in the hole at {p:?}: {far}");
        } else {
            assert!(far <= 0.45 + 1e-6, "not filled at {p:?}: {far}");
        }
    }
}

#[test]
fn rings_fill_a_narrow_neck_and_a_tail_beside_wide_parts() {
    // Two squares with a neck between them, and a tail on the right that ends in a taper.
    for tenths in 11..40 {
        let half = f64::from(tenths) / 20.0;
        let (low, high) = (5.0 - half, 5.0 + half);
        let shape = format!(
            "M 0 0 H 10 V {low} H 20 V 0 H 30 V {low} L 45 4.5 V 5.5 L 30 {high} V 10 H 20 V {high} H 10 V 10 H 0 Z"
        );
        let rings = rings(1.0, &[&shape]);
        for k in 0..=450 {
            let far = from_cut(&rings, [f64::from(k) / 10.0, 5.0]);
            assert!(far <= 0.75, "neck of {} mm, at {k}: {far}", 2.0 * half);
        }
    }
}

#[test]
fn rings_finish_one_shape_before_the_next() {
    let rings = rings(1.0, &["M 0 0 H 10 V 10 H 0 Z", "M 50 0 H 60 V 10 H 50 Z"]);
    let changes = rings
        .windows(2)
        .filter(|w| (w[0][0][0] < 30.0) != (w[1][0][0] < 30.0))
        .count();
    assert_eq!(changes, 1);
}

#[test]
fn a_small_ring_in_a_circle_has_few_points() {
    let circle = "M 20 0 C 20 11.046 11.046 20 0 20 C -11.046 20 -20 11.046 -20 0 C -20 -11.046 -11.046 -20 0 -20 C 11.046 -20 20 -11.046 20 0 Z";
    let rings = rings(0.5, &[circle]);
    assert!(rings.len() >= 40);
    assert!(rings[1].len() < rings[rings.len() - 1].len() / 2);
}

#[test]
fn a_gap_far_too_small_for_rings_is_an_error() {
    let kind = Kind::Fill(Fill {
        gap: 0.001,
        angle: 0.0,
        rings: true,
    });
    let document = Document {
        stock: Default::default(),
        layers: vec![layer(kind, 1)],
        objects: vec![object(1, &[SQUARE], Affine::IDENTITY)],
    };
    assert!(cam::plan_document(&document).is_err());
}
