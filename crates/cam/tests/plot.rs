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

/// The job of a plotter with this blade and frame, and no panels.
fn plan(
    document: &Document,
    knife: &Knife,
    frame: Option<&cam::frame::Frame>,
) -> Result<toolpath::Toolpath, cam::PlanError> {
    let plotter = cam::Plotter {
        knife: *knife,
        frame: frame.copied(),
        panels: None,
    };
    cam::plan_plot(document, &plotter)
}

fn layer(id: u64, plot: Plot) -> Layer {
    Layer {
        id: LayerId(id),
        name: format!("layer {id}"),
        color: [0, 0, 0],
        cut: Cut::default(),
        plot,
        mill: doc::Mill::default(),
    }
}

fn plot(tool: Tool) -> Plot {
    Plot {
        own: false,
        enabled: true,
        tool,
        passes: 1,
        fill: None,
    }
}

/// A square of 10 mm with its corner at (x, y).
fn square(id: u64, layer: u64, x: f64, y: f64) -> Object {
    Object {
        tabs: None,
        text: None,
        id: ObjectId(id),
        layer: LayerId(layer),
        paths: vec![geom::shapes::rectangle(10.0, 10.0)],
        image: None,
        transform: Affine::translate((x, y)),
    }
}

fn document(layers: Vec<Layer>, objects: Vec<Object>) -> Document {
    Document {
        stock: Default::default(),
        layers,
        objects,
    }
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

    let toolpath = plan(&document, &NO_KNIFE, None).unwrap();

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
        plan(&pen, &blade, None).unwrap(),
        plan(&pen, &NO_KNIFE, None).unwrap()
    );
    assert_eq!(
        plan(&knife, &NO_KNIFE, None).unwrap(),
        plan(&pen, &NO_KNIFE, None).unwrap()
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

    let ops = plan(&document, &blade, None).unwrap().ops;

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

    let ops = plan(&document, &blade, None).unwrap().ops;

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

    let plotter = plan(&document, &NO_KNIFE, None).unwrap();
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
        plan(&document_twice, &NO_KNIFE, None).unwrap().ops.len(),
        10
    );

    let mut filling = plot(Tool::Pen);
    filling.fill = Some(Fill {
        gap: 2.0,
        angle: 0.0,
        rings: false,
    });
    let filled = document(vec![layer(1, filling)], vec![square(1, 1, 0.0, 0.0)]);
    let ops = plan(&filled, &NO_KNIFE, None).unwrap().ops;
    // The outline first, then five lines across the square, each a move there and a line.
    assert_eq!(
        ops[..5],
        plan(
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
        rings: false,
    });
    let bad = document(vec![layer(1, bad)], vec![square(1, 1, 0.0, 0.0)]);
    assert!(matches!(
        plan(&bad, &NO_KNIFE, None),
        Err(cam::PlanError::BadFill(_))
    ));
}

#[test]
fn nothing_is_made_of_layers_that_are_off_or_empty() {
    let document = document(
        vec![layer(1, Plot::default()), layer(2, plot(Tool::Knife))],
        vec![square(1, 1, 0.0, 0.0)],
    );

    assert!(plan(&document, &NO_KNIFE, None).unwrap().ops.is_empty());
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

    let toolpath = plan(&document, &blade, None).unwrap();
    let frame = cam::frame::Frame {
        margin: 5.0,
        divide: true,
    };
    let framed = plan(&document, &blade, Some(&frame)).unwrap();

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

    let plain = plan(&document, &NO_KNIFE, None).unwrap().ops;
    let framed = plan(&document, &NO_KNIFE, Some(&frame)).unwrap().ops;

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
    let framed = plan(&document, &NO_KNIFE, Some(&only)).unwrap().ops;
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
        plan(&pen, &NO_KNIFE, Some(&frame)).unwrap(),
        plan(&pen, &NO_KNIFE, None).unwrap()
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

    let ops = plan(&document, &blade, Some(&frame)).unwrap().ops;

    // The frame from (0, 0) to (20, 20): the holder runs past its corners, and on by the overcut.
    assert!(ops.contains(&down(20.25, 0.0)));
    assert!(ops.contains(&down(20.0, 20.25)));
    assert_eq!(*ops.last().unwrap(), down(1.25, 0.0));
}

/// The x of the first point of every cut, in the order of cutting.
fn starts(ops: &[Op]) -> Vec<f64> {
    cuts_of(ops).iter().map(|(from, _)| from[0]).collect()
}

#[test]
fn a_long_job_is_cut_panel_by_panel_along_the_feed_and_no_path_is_lost() {
    use cam::{Axis, Panels, Plotter};
    // Squares in two rows down 1.2 m of material: without panels the nearest one is next, which
    // takes one row to its end and the other back; with panels each stretch of 300 mm is finished.
    let squares: Vec<Object> = (0..24)
        .map(|k| {
            square(
                k + 1,
                1,
                (k / 2) as f64 * 100.0 + 5.0,
                (k % 2) as f64 * 400.0,
            )
        })
        .collect();
    let document = document(vec![layer(1, plot(Tool::Knife))], squares);
    let plotter = |panels| Plotter {
        knife: NO_KNIFE,
        frame: None,
        panels,
    };
    let panel_of = |x: f64| (x / 300.0).floor() as i64;

    let whole = cam::plan_plot(&document, &plotter(None)).unwrap().ops;
    let panelled = cam::plan_plot(
        &document,
        &plotter(Some(Panels {
            length: 300.0,
            along: Axis::X,
            from_end: false,
        })),
    )
    .unwrap()
    .ops;

    // The panels come in order and none is returned to.
    let order: Vec<i64> = starts(&panelled).iter().map(|&x| panel_of(x)).collect();
    assert!(order.windows(2).all(|pair| pair[0] <= pair[1]), "{order:?}");
    assert_eq!(order.first(), Some(&0));
    assert_eq!(order.last(), Some(&3));
    // Without panels the job comes back along the material.
    let free: Vec<i64> = starts(&whole).iter().map(|&x| panel_of(x)).collect();
    assert!(free.windows(2).any(|pair| pair[0] > pair[1]), "{free:?}");
    // The same cuts, only in another order.
    let sorted = |ops: &[Op]| {
        let mut cuts = cuts_of(ops);
        cuts.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]).then(a.0[1].total_cmp(&b.0[1])));
        cuts
    };
    assert_eq!(sorted(&panelled), sorted(&whole));
    assert_eq!(panelled.len(), whole.len());
}

#[test]
fn a_hole_goes_with_the_shape_around_it_and_the_feed_may_be_along_y() {
    use cam::{Axis, Panels, Plotter};
    // A big square that begins in the first panel, with a small one inside it that lies in the
    // second panel: the hole must still be cut first.
    let big = Object {
        tabs: None,
        text: None,
        id: ObjectId(1),
        layer: LayerId(1),
        paths: vec![geom::shapes::rectangle(180.0, 50.0)],
        image: None,
        transform: Affine::translate((10.0, 0.0)),
    };
    let hole = square(2, 1, 150.0, 20.0);
    let later = square(3, 1, 250.0, 0.0);
    let document = document(vec![layer(1, plot(Tool::Knife))], vec![big, hole, later]);
    let plotter = |along| Plotter {
        knife: NO_KNIFE,
        frame: None,
        panels: Some(Panels {
            length: 100.0,
            along,
            from_end: false,
        }),
    };

    let ops = cam::plan_plot(&document, &plotter(Axis::X)).unwrap().ops;
    assert_eq!(starts(&ops), [150.0, 10.0, 250.0]);

    // Fed along y, the three are in one panel (they all begin within 100 mm of y) and in the
    // usual order: the hole, its shape, the nearest next.
    let ops = cam::plan_plot(&document, &plotter(Axis::Y)).unwrap().ops;
    assert_eq!(starts(&ops).len(), 3);
    assert_eq!(starts(&ops)[0], 150.0);
}

#[test]
fn the_feed_test_marks_the_start_runs_the_length_and_marks_the_start_again() {
    use cam::Axis;
    let ops = cam::feed_test(500.0, Axis::X, 3).ops;

    assert_eq!(
        cuts_of(&ops),
        [
            // The mark at the start, and the one at the far end.
            ([0.0, 0.0], [0.0, 10.0]),
            ([500.0, 0.0], [500.0, 10.0]),
            // Back at the start after one round, and after each of the two more.
            ([0.0, 12.0], [0.0, 22.0]),
            ([500.0, 0.0], [500.0, 0.0]),
            ([0.0, 24.0], [0.0, 34.0]),
            ([500.0, 0.0], [500.0, 0.0]),
            ([0.0, 36.0], [0.0, 46.0]),
        ]
    );
    // Along y the same job lies the other way.
    let turned = cam::feed_test(500.0, Axis::Y, 1).ops;
    assert_eq!(
        cuts_of(&turned),
        [
            ([0.0, 0.0], [10.0, 0.0]),
            ([0.0, 500.0], [10.0, 500.0]),
            ([12.0, 0.0], [22.0, 0.0]),
        ]
    );
}

#[test]
fn the_panels_go_from_the_side_where_the_head_starts() {
    use cam::{Axis, Panels, Plotter};
    // Up the canvas, where y is negative, from a head that stands at the bottom.
    let squares = (0..6)
        .map(|k| square(k + 1, 1, 0.0, k as f64 * -200.0 - 50.0))
        .collect();
    let document = document(vec![layer(1, plot(Tool::Knife))], squares);
    let first = |from_end| {
        let plotter = Plotter {
            knife: NO_KNIFE,
            frame: None,
            panels: Some(Panels {
                length: 300.0,
                along: Axis::Y,
                from_end,
            }),
        };
        let ops = cam::plan_plot(&document, &plotter).unwrap().ops;
        ops.iter()
            .find_map(|op| match op {
                Op::Feed { to, .. } => Some(to.y),
                _ => None,
            })
            .unwrap()
    };
    assert!(first(true) > -300.0, "{}", first(true));
    assert!(first(false) < -700.0, "{}", first(false));
}
