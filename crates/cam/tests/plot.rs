//! The toolpath of a document for a plotter: the layers that are on for it, a pen that draws the
//! curves as they are, and a knife whose holder goes ahead of the blade.

use cam::knife::Knife;
use doc::{Affine, Cut, Document, Fill, Layer, LayerId, Object, ObjectId, Plot, Tool};
use std::fs;
use std::path::Path;
use testkit::Snapshots;
use toolpath::{Op, Point};

const NO_KNIFE: Knife = Knife {
    offset: 0.0,
    overcut: 0.0,
};

fn layer(id: u64, plot: Plot) -> Layer {
    Layer {
        id: LayerId(id),
        name: format!("layer {id}"),
        color: [0, 0, 0],
        cut: Cut::default(),
        plot,
    }
}

fn plot(tool: Tool) -> Plot {
    Plot {
        enabled: true,
        tool,
        passes: 1,
        fill: None,
    }
}

/// A square of 10 mm with its corner at (x, y).
fn square(id: u64, layer: u64, x: f64, y: f64) -> Object {
    Object {
        id: ObjectId(id),
        layer: LayerId(layer),
        paths: vec![geom::shapes::rectangle(10.0, 10.0)],
        image: None,
        transform: Affine::translate((x, y)),
    }
}

fn document(layers: Vec<Layer>, objects: Vec<Object>) -> Document {
    Document { layers, objects }
}

fn rapid(x: f64, y: f64) -> Op {
    Op::Rapid(Point { x, y, z: 0.0 })
}

fn down(x: f64, y: f64) -> Op {
    Op::Feed {
        to: Point { x, y, z: 0.0 },
        power: 255,
        feed: 0.0,
    }
}

#[test]
fn a_pen_draws_the_curves_as_they_are_with_the_tool_down() {
    let document = document(
        vec![layer(1, plot(Tool::Pen))],
        vec![square(1, 1, 5.0, 5.0)],
    );

    let toolpath = cam::plan_plot(&document, &NO_KNIFE).unwrap();

    assert_eq!(
        toolpath.ops,
        [
            rapid(5.0, 5.0),
            down(15.0, 5.0),
            down(15.0, 15.0),
            down(5.0, 15.0),
            down(5.0, 5.0),
        ]
    );
}

#[test]
fn a_pen_is_not_compensated_and_a_knife_with_no_offset_goes_the_same_way() {
    let blade = Knife {
        offset: 0.25,
        overcut: 1.0,
    };
    let pen = document(
        vec![layer(1, plot(Tool::Pen))],
        vec![square(1, 1, 5.0, 5.0)],
    );
    let knife = document(
        vec![layer(1, plot(Tool::Knife))],
        vec![square(1, 1, 5.0, 5.0)],
    );

    assert_eq!(
        cam::plan_plot(&pen, &blade).unwrap(),
        cam::plan_plot(&pen, &NO_KNIFE).unwrap()
    );
    assert_eq!(
        cam::plan_plot(&knife, &NO_KNIFE).unwrap(),
        cam::plan_plot(&pen, &NO_KNIFE).unwrap()
    );
}

#[test]
fn the_holder_of_a_knife_runs_past_every_corner_and_on_by_the_overcut() {
    let blade = Knife {
        offset: 0.25,
        overcut: 1.0,
    };
    let document = document(
        vec![layer(1, plot(Tool::Knife))],
        vec![square(1, 1, 5.0, 5.0)],
    );

    let ops = cam::plan_plot(&document, &blade).unwrap().ops;

    // It comes down ahead of the first corner and ends the first side past the second one.
    assert_eq!(ops[0], rapid(5.25, 5.0));
    assert_eq!(ops[1], down(15.25, 5.0));
    // After the turn it goes down the second side, past its end.
    let turned = ops
        .iter()
        .position(|op| *op == down(15.0, 15.25))
        .expect("the end of the second side");
    assert!(turned > 2, "no arc at the corner");
    // The cut ends 1 mm along the first side again, with the holder ahead of the tip.
    assert_eq!(*ops.last().unwrap(), down(6.25, 5.0));
}

#[test]
fn the_blade_keeps_its_direction_from_one_cut_to_the_next() {
    let blade = Knife {
        offset: 0.25,
        overcut: 0.0,
    };
    // Two squares side by side: the first ends going up its last side (towards y = 5).
    let document = document(
        vec![layer(1, plot(Tool::Knife))],
        vec![square(1, 1, 5.0, 5.0), square(2, 1, 30.0, 5.0)],
    );

    let ops = cam::plan_plot(&document, &blade).unwrap().ops;

    // The second cut begins with the blade as the first left it: pointing to -y, so the holder
    // comes down 0.25 mm before the corner in y, and swings to the direction of the first side.
    let second = ops
        .iter()
        .position(|op| matches!(op, Op::Rapid(to) if to.x > 20.0))
        .expect("the second square");
    assert_eq!(ops[second], rapid(30.0, 4.75));
    assert!(ops[second + 1..].contains(&down(30.25, 5.0)));
}

#[test]
fn a_layer_is_on_for_the_plotter_on_its_own() {
    let mut laser_only = layer(1, Plot::default());
    laser_only.cut.enabled = true;
    let document = document(
        vec![laser_only, layer(2, plot(Tool::Pen))],
        vec![square(1, 1, 0.0, 0.0), square(2, 2, 50.0, 0.0)],
    );

    let plotter = cam::plan_plot(&document, &NO_KNIFE).unwrap();
    let laser = cam::plan_document(&document).unwrap();

    assert_eq!(plotter.ops[0], rapid(50.0, 0.0));
    assert_eq!(plotter.ops.len(), 5);
    assert_eq!(laser.ops[0], rapid(0.0, 0.0));
    assert_eq!(laser.ops.len(), 5);
}

#[test]
fn passes_repeat_the_cut_and_a_pen_fills_after_the_outline() {
    let mut twice = plot(Tool::Pen);
    twice.passes = 2;
    let document_twice = document(vec![layer(1, twice)], vec![square(1, 1, 0.0, 0.0)]);
    assert_eq!(
        cam::plan_plot(&document_twice, &NO_KNIFE)
            .unwrap()
            .ops
            .len(),
        10
    );

    let mut filling = plot(Tool::Pen);
    filling.fill = Some(Fill {
        gap: 2.0,
        angle: 0.0,
    });
    let filled = document(vec![layer(1, filling)], vec![square(1, 1, 0.0, 0.0)]);
    let ops = cam::plan_plot(&filled, &NO_KNIFE).unwrap().ops;
    // The outline first, then five lines across the square, each a move there and a line.
    assert_eq!(
        ops[..5],
        cam::plan_plot(
            &document(
                vec![layer(1, plot(Tool::Pen))],
                vec![square(1, 1, 0.0, 0.0)]
            ),
            &NO_KNIFE
        )
        .unwrap()
        .ops[..]
    );
    assert_eq!(ops.len(), 5 + 2 * 5);

    // A bad gap is refused as for the laser.
    let mut bad = plot(Tool::Pen);
    bad.fill = Some(Fill {
        gap: 0.0,
        angle: 0.0,
    });
    let bad = document(vec![layer(1, bad)], vec![square(1, 1, 0.0, 0.0)]);
    assert!(matches!(
        cam::plan_plot(&bad, &NO_KNIFE),
        Err(cam::PlanError::BadFill(_))
    ));
}

#[test]
fn nothing_is_made_of_layers_that_are_off_or_empty() {
    let document = document(
        vec![layer(1, Plot::default()), layer(2, plot(Tool::Knife))],
        vec![square(1, 1, 0.0, 0.0)],
    );

    assert!(cam::plan_plot(&document, &NO_KNIFE).unwrap().ops.is_empty());
}

/// A sticker: the sample with an open and a closed path, cut with a knife of the usual offset.
/// A change of the output fails the test. See `crates/cam/tests/regression.rs` for what to do
/// when a change is right.
#[test]
fn the_sample_cut_with_a_knife_gives_the_toolpath_that_is_expected() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let sample = dir.join("samples/open-and-closed");
    let svg = fs::read_to_string(sample.join("input.svg")).unwrap();
    let operations: Vec<cam::Operation> =
        serde_json::from_str(&fs::read_to_string(sample.join("operations.json")).unwrap()).unwrap();
    let mut document = cam::document_from(&svg, &operations).unwrap();
    for layer in &mut document.layers {
        layer.plot = plot(Tool::Knife);
    }
    let blade = Knife {
        offset: 0.25,
        overcut: 0.5,
    };

    let toolpath = cam::plan_plot(&document, &blade).unwrap();

    let mut snapshots = Snapshots::new();
    snapshots.check(
        "open-and-closed with a knife",
        &dir.join("plot/open-and-closed-knife.txt"),
        &toolpath::to_text(&toolpath),
    );
    snapshots.finish("UPDATE_SNAPSHOTS=1 cargo test -p cam --test plot");
}
