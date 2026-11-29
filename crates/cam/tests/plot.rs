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

    let toolpath = cam::plan_plot(&document, &NO_KNIFE, None).unwrap();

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
        cam::plan_plot(&pen, &blade, None).unwrap(),
        cam::plan_plot(&pen, &NO_KNIFE, None).unwrap()
    );
    assert_eq!(
        cam::plan_plot(&knife, &NO_KNIFE, None).unwrap(),
        cam::plan_plot(&pen, &NO_KNIFE, None).unwrap()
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

    let ops = cam::plan_plot(&document, &blade, None).unwrap().ops;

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

    let ops = cam::plan_plot(&document, &blade, None).unwrap().ops;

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

    let plotter = cam::plan_plot(&document, &NO_KNIFE, None).unwrap();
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
        cam::plan_plot(&document_twice, &NO_KNIFE, None)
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
    let ops = cam::plan_plot(&filled, &NO_KNIFE, None).unwrap().ops;
    // The outline first, then five lines across the square, each a move there and a line.
    assert_eq!(
        ops[..5],
        cam::plan_plot(
            &document(
                vec![layer(1, plot(Tool::Pen))],
                vec![square(1, 1, 0.0, 0.0)]
            ),
            &NO_KNIFE,
            None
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
        cam::plan_plot(&bad, &NO_KNIFE, None),
        Err(cam::PlanError::BadFill(_))
    ));
}

#[test]
fn nothing_is_made_of_layers_that_are_off_or_empty() {
    let document = document(
        vec![layer(1, Plot::default()), layer(2, plot(Tool::Knife))],
        vec![square(1, 1, 0.0, 0.0)],
    );

    assert!(
        cam::plan_plot(&document, &NO_KNIFE, None)
            .unwrap()
            .ops
            .is_empty()
    );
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

    let toolpath = cam::plan_plot(&document, &blade, None).unwrap();
    let frame = cam::frame::Frame {
        margin: 5.0,
        divide: true,
    };
    let framed = cam::plan_plot(&document, &blade, Some(&frame)).unwrap();

    let mut snapshots = Snapshots::new();
    snapshots.check(
        "open-and-closed with a knife",
        &dir.join("plot/open-and-closed-knife.txt"),
        &toolpath::to_text(&toolpath),
    );
    snapshots.check(
        "open-and-closed with a knife and a frame",
        &dir.join("plot/open-and-closed-frame.txt"),
        &toolpath::to_text(&framed),
    );
    snapshots.finish("UPDATE_SNAPSHOTS=1 cargo test -p cam --test plot");
}

/// Where the tool goes down and how far the cut then goes: the first and the last point of every cut.
fn cuts_of(ops: &[Op]) -> Vec<([f64; 2], [f64; 2])> {
    let mut cuts: Vec<([f64; 2], [f64; 2])> = Vec::new();
    for op in ops {
        match op {
            Op::Rapid(to) => cuts.push(([to.x, to.y], [to.x, to.y])),
            Op::Feed { to, .. } => cuts.last_mut().unwrap().1 = [to.x, to.y],
            _ => unreachable!(),
        }
    }
    cuts
}

#[test]
fn a_frame_is_cut_around_the_shapes_after_them_with_a_line_through_every_gap() {
    use cam::frame::Frame;
    // Two squares side by side with a gap from x = 15 to x = 30, and a third below the first.
    let document = document(
        vec![layer(1, plot(Tool::Knife))],
        vec![
            square(1, 1, 5.0, 5.0),
            square(2, 1, 30.0, 5.0),
            square(3, 1, 5.0, 40.0),
        ],
    );
    let frame = Frame {
        margin: 3.0,
        divide: true,
    };

    let plain = cam::plan_plot(&document, &NO_KNIFE, None).unwrap().ops;
    let framed = cam::plan_plot(&document, &NO_KNIFE, Some(&frame))
        .unwrap()
        .ops;

    // The shapes are cut as without a frame, and the frame after them.
    assert_eq!(framed[..plain.len()], plain[..]);
    let extra = cuts_of(&framed[plain.len()..]);
    // The rectangle from (2, 2) to (43, 53), closed.
    assert_eq!(extra[0], ([2.0, 2.0], [2.0, 2.0]));
    assert_eq!(framed[plain.len() + 2], down(43.0, 53.0));
    // One line down the gap between the squares, one across the gap above the third.
    assert_eq!(
        extra[1..],
        [([22.5, 2.0], [22.5, 53.0]), ([2.0, 27.5], [43.0, 27.5])]
    );

    // Without the dividing lines only the rectangle is added.
    let only = Frame {
        margin: 3.0,
        divide: false,
    };
    let framed = cam::plan_plot(&document, &NO_KNIFE, Some(&only))
        .unwrap()
        .ops;
    assert_eq!(cuts_of(&framed[plain.len()..]).len(), 1);
}

#[test]
fn shapes_that_overlap_along_an_axis_get_no_line_there_and_a_pen_gets_no_frame() {
    use cam::frame::{Frame, cuts};
    let frame = Frame {
        margin: 1.0,
        divide: true,
    };
    // Two shapes that overlap along x and along y: a line anywhere would cut one of them.
    let overlapping = [[0.0, 0.0, 10.0, 10.0], [8.0, 9.0, 20.0, 20.0]];
    assert_eq!(cuts(&overlapping, &frame).len(), 1);
    // Shapes that touch have no gap either.
    let touching = [[0.0, 0.0, 10.0, 10.0], [10.0, 0.0, 20.0, 10.0]];
    assert_eq!(cuts(&touching, &frame).len(), 1);
    assert!(cuts(&[], &frame).is_empty());

    // A frame is of the knife: a drawing of the pen is left as it is.
    let pen = document(
        vec![layer(1, plot(Tool::Pen))],
        vec![square(1, 1, 5.0, 5.0)],
    );
    assert_eq!(
        cam::plan_plot(&pen, &NO_KNIFE, Some(&frame)).unwrap(),
        cam::plan_plot(&pen, &NO_KNIFE, None).unwrap()
    );
}

#[test]
fn the_frame_is_cut_with_the_blade_as_the_shapes_are() {
    use cam::frame::Frame;
    let blade = Knife {
        offset: 0.25,
        overcut: 1.0,
    };
    let document = document(
        vec![layer(1, plot(Tool::Knife))],
        vec![square(1, 1, 5.0, 5.0)],
    );
    let frame = Frame {
        margin: 5.0,
        divide: false,
    };

    let ops = cam::plan_plot(&document, &blade, Some(&frame)).unwrap().ops;

    // The frame from (0, 0) to (20, 20): the holder runs past its corners, and on by the overcut.
    assert!(ops.contains(&down(20.25, 0.0)));
    assert!(ops.contains(&down(20.0, 20.25)));
    assert_eq!(*ops.last().unwrap(), down(1.25, 0.0));
}
