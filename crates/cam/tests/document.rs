//! The toolpath of a document: the layers in their order, the objects with their matrix, curves
//! divided after the matrix. For a drawing that is not moved it is exactly the toolpath of the SVG.

use doc::{Affine, Cut, Document, Layer, LayerId, Object, ObjectId, project};
use std::fs;
use std::path::{Path, PathBuf};
use toolpath::{Op, Point};

fn samples() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/samples");
    let mut samples: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    samples.sort();
    samples
}

/// The document of a sample: its drawing with its layers switched on, set and put in the order of
/// its operations.
fn document_of(sample: &Path) -> Document {
    let svg = fs::read_to_string(sample.join("input.svg")).unwrap();
    let operations: Vec<cam::Operation> =
        serde_json::from_str(&fs::read_to_string(sample.join("operations.json")).unwrap()).unwrap();
    cam::document_from(&svg, &operations).unwrap()
}

#[test]
fn the_document_of_every_sample_gives_exactly_the_toolpath_of_the_sample() {
    for sample in samples() {
        let svg = fs::read_to_string(sample.join("input.svg")).unwrap();
        let operations: Vec<cam::Operation> =
            serde_json::from_str(&fs::read_to_string(sample.join("operations.json")).unwrap())
                .unwrap();
        let of_svg = cam::plan(&geom::svg::import(&svg).unwrap(), &operations).unwrap();

        let of_document = cam::plan_document(&document_of(&sample)).unwrap();

        let name = sample.file_name().unwrap().to_string_lossy();
        assert_eq!(
            of_document, of_svg,
            "{name}: not the same toolpath to the bit"
        );
        let expected =
            testkit::unix_endings(&fs::read_to_string(sample.join("expected.txt")).unwrap());
        assert_eq!(
            toolpath::to_text(&of_document),
            expected,
            "{name}: not the expected text"
        );
    }
}

fn layer(id: u64, enabled: bool) -> Layer {
    Layer {
        plot: doc::Plot::default(),
        mill: doc::Mill::default(),
        id: LayerId(id),
        name: format!("layer {id}"),
        color: [0, 0, 0],
        cut: Cut {
            kerf: 0.0,
            inside: false,
            lead: 0.0,
            air: false,
            tabs: Default::default(),
            own: false,
            enabled,
            power_percent: 100.0,
            feed: 500.0,
            passes: 1,
            kind: doc::Kind::Cut,
        },
    }
}

fn square(id: u64, layer: u64, transform: Affine) -> Object {
    Object {
        tabs: None,
        text: None,
        id: ObjectId(id),
        layer: LayerId(layer),
        paths: vec![geom::shapes::rectangle(10.0, 10.0)],
        image: None,
        transform,
    }
}

fn points(ops: &[Op]) -> Vec<(f64, f64)> {
    ops.iter()
        .map(|op| match op {
            Op::Rapid(Point { x, y, .. })
            | Op::Feed {
                to: Point { x, y, .. },
                ..
            } => (*x, *y),
            other => panic!("{other:?}"),
        })
        .collect()
}

#[test]
fn an_object_is_cut_where_its_matrix_puts_it() {
    // Twice as large, then 5 mm to the right and 3 mm down.
    let document = Document {
        stock: Default::default(),
        layers: vec![layer(1, true)],
        objects: vec![square(
            10,
            1,
            Affine::translate((5.0, 3.0)) * Affine::scale(2.0),
        )],
    };

    let toolpath = cam::plan_document(&document).unwrap();

    assert_eq!(
        points(&toolpath.ops),
        [
            (5.0, 3.0),
            (25.0, 3.0),
            (25.0, 23.0),
            (5.0, 23.0),
            (5.0, 3.0)
        ]
    );
    assert!(matches!(toolpath.ops[0], Op::Rapid(_)));
}

#[test]
fn a_layer_that_is_off_is_not_cut_and_the_order_of_the_layers_is_the_order_of_cutting() {
    // The object of layer 2 comes first among the objects, but layer 2 comes after layer 1.
    let document = Document {
        stock: Default::default(),
        layers: vec![layer(1, true), layer(2, true), layer(3, false)],
        objects: vec![
            square(20, 2, Affine::translate((100.0, 0.0))),
            square(10, 1, Affine::IDENTITY),
            square(30, 3, Affine::translate((200.0, 0.0))),
        ],
    };

    let toolpath = cam::plan_document(&document).unwrap();

    let firsts: Vec<(f64, f64)> = toolpath
        .ops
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
        firsts,
        [(0.0, 0.0), (100.0, 0.0)],
        "layer 1, then layer 2, and not layer 3"
    );
}

#[test]
fn a_layer_that_is_on_but_has_nothing_on_it_is_left_out() {
    let document = Document {
        stock: Default::default(),
        layers: vec![layer(1, true), layer(2, true)],
        objects: vec![square(10, 1, Affine::IDENTITY)],
    };

    assert_eq!(points(&cam::plan_document(&document).unwrap().ops).len(), 5);
}

/// Every sample has its project, `project.rezik`, made from its drawing and operations. A change
/// of the format or of the import shows as a changed file, which is updated only on purpose.
#[test]
fn every_sample_has_its_project_and_the_project_cuts_what_is_expected() {
    let mut snapshots = testkit::Snapshots::new();
    for sample in samples() {
        let name = sample.file_name().unwrap().to_string_lossy().into_owned();
        snapshots.check(
            &name,
            &sample.join("project.rezik"),
            &project::save(&document_of(&sample)),
        );

        if let Ok(text) = fs::read_to_string(sample.join("project.rezik")) {
            let opened = project::load(&testkit::unix_endings(&text)).unwrap();
            let expected =
                testkit::unix_endings(&fs::read_to_string(sample.join("expected.txt")).unwrap());
            assert_eq!(
                toolpath::to_text(&cam::plan_document(&opened).unwrap()),
                expected,
                "{name}"
            );
        }
    }
    snapshots.finish("UPDATE_SNAPSHOTS=1 cargo test -p cam --test document");
}

#[test]
fn an_operation_of_a_layer_that_the_drawing_does_not_have_is_an_error() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10"><g id="a"><path d="M 0 0 H 5"/></g></svg>"#;
    let operations: Vec<cam::Operation> = serde_json::from_str(
        r#"[{"layer": "b", "operation": "cut", "power_percent": 10, "feed": 100, "passes": 1}]"#,
    )
    .unwrap();

    let error = cam::document_from(svg, &operations).unwrap_err();

    assert!(error.to_string().contains("\"b\""), "{error}");
    assert!(cam::document_from("not svg", &[]).is_err());
}
