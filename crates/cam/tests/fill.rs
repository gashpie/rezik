//! A layer that fills: the closed shapes of its objects are covered with parallel lines.

use doc::{Affine, BezPath, Cut, Document, Fill, Kind, Layer, LayerId, Object, ObjectId};
use toolpath::{Op, Point};

fn layer(kind: Kind, passes: u32) -> Layer {
    let cut = Cut {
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
        id: ObjectId(id),
        layer: LayerId(1),
        paths,
        image: None,
        transform,
    }
}

fn fill(gap: f64, angle: f64) -> Kind {
    Kind::Fill(Fill { gap, angle })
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
    for (name, angle) in [("flat", 0.0), ("slanted", 45.0)] {
        let mut editor = doc::Editor::new(Document::default());
        let command = doc::import_svg(&mut editor, &svg).unwrap();
        editor.apply(command).unwrap();
        let mut text = editor.document().layers[0].clone();
        text.cut = Cut {
            own: false,
            enabled: true,
            power_percent: 30.0,
            feed: 2000.0,
            passes: 1,
            kind: fill(0.5, angle),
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
