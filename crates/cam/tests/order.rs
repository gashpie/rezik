//! The order of cutting within a layer: a shape inside another comes first, so that it is cut
//! while the sheet still holds it, and otherwise the nearest shape comes next.

use cam::{Kind, Operation, plan};
use geom::Path;
use toolpath::{Op, Toolpath};

fn path(layer: &str, points: &[[f64; 2]], closed: bool) -> Path {
    Path {
        layer: layer.to_string(),
        points: points.to_vec(),
        closed,
    }
}

fn square(x: f64, y: f64, size: f64) -> Path {
    path(
        "a",
        &[[x, y], [x + size, y], [x + size, y + size], [x, y + size]],
        true,
    )
}

fn cut(layer: &str) -> Operation {
    Operation {
        layer: layer.to_string(),
        kind: Kind::Cut {
            power_percent: 100.0,
            feed: 600.0,
            passes: 1,
        },
    }
}

/// Where every path starts, in the order of cutting.
fn starts(toolpath: &Toolpath) -> Vec<(f64, f64)> {
    toolpath
        .ops
        .iter()
        .filter_map(|op| {
            if let Op::Rapid(p) = op {
                Some((p.x, p.y))
            } else {
                None
            }
        })
        .collect()
}

/// The length of the moves with the laser off, from the origin.
fn travel(toolpath: &Toolpath) -> f64 {
    let (mut head, mut length) = ((0.0_f64, 0.0_f64), 0.0);
    for op in &toolpath.ops {
        let to = match op {
            Op::Rapid(p) => {
                length += (p.x - head.0).hypot(p.y - head.1);
                p
            }
            Op::Feed { to, .. } => to,
            other => panic!("{other:?}"),
        };
        head = (to.x, to.y);
    }
    length
}

#[test]
fn a_shape_inside_another_is_cut_first_however_near_the_outer_one_is() {
    // The outer square starts at the origin, where the head is; the hole is far from it.
    let paths = [square(0.0, 0.0, 100.0), square(80.0, 80.0, 10.0)];

    let toolpath = plan(&paths, &[cut("a")]).unwrap();

    assert_eq!(starts(&toolpath), [(80.0, 80.0), (0.0, 0.0)]);
}

#[test]
fn shapes_inside_shapes_are_cut_from_the_innermost_out() {
    let paths = [
        square(0.0, 0.0, 100.0),
        square(10.0, 10.0, 50.0),
        square(20.0, 20.0, 5.0),
    ];

    let toolpath = plan(&paths, &[cut("a")]).unwrap();

    assert_eq!(starts(&toolpath), [(20.0, 20.0), (10.0, 10.0), (0.0, 0.0)]);
}

#[test]
fn an_open_path_inside_a_shape_is_cut_before_it_too() {
    let paths = [
        square(0.0, 0.0, 100.0),
        path("a", &[[40.0, 40.0], [60.0, 60.0]], false),
    ];

    let toolpath = plan(&paths, &[cut("a")]).unwrap();

    assert_eq!(starts(&toolpath), [(40.0, 40.0), (0.0, 0.0)]);
}

#[test]
fn the_nearest_shape_comes_next() {
    // In the drawing: far, near, middle.
    let paths = [
        square(200.0, 0.0, 10.0),
        square(0.0, 0.0, 10.0),
        square(100.0, 0.0, 10.0),
    ];

    let toolpath = plan(&paths, &[cut("a")]).unwrap();

    assert_eq!(starts(&toolpath), [(0.0, 0.0), (100.0, 0.0), (200.0, 0.0)]);
}

#[test]
fn an_open_path_is_cut_from_its_nearer_end() {
    let paths = [path("a", &[[50.0, 0.0], [30.0, 5.0], [10.0, 0.0]], false)];

    let toolpath = plan(&paths, &[cut("a")]).unwrap();

    let ends: Vec<(f64, f64)> = toolpath
        .ops
        .iter()
        .map(|op| match op {
            Op::Rapid(p) | Op::Feed { to: p, .. } => (p.x, p.y),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(ends, [(10.0, 0.0), (30.0, 5.0), (50.0, 0.0)]);
}

#[test]
fn the_next_layer_goes_on_from_where_the_head_is() {
    let mut far = square(200.0, 0.0, 10.0);
    far.layer = "b".to_string();
    let mut near = square(0.0, 0.0, 10.0);
    near.layer = "b".to_string();
    let paths = [square(190.0, 20.0, 5.0), far, near];

    let toolpath = plan(&paths, &[cut("a"), cut("b")]).unwrap();

    assert_eq!(
        starts(&toolpath),
        [(190.0, 20.0), (200.0, 0.0), (0.0, 0.0)],
        "the layers keep their order"
    );
}

#[test]
fn paths_at_the_same_distance_keep_the_order_of_the_drawing() {
    let paths = [square(10.0, 0.0, 1.0), square(0.0, 10.0, 1.0)];

    let toolpath = plan(&paths, &[cut("a")]).unwrap();

    assert_eq!(starts(&toolpath), [(10.0, 0.0), (0.0, 10.0)]);
}

/// The travel of a sample when its paths are cut in the order of the drawing, as before.
fn travel_in_drawing_order(paths: &[Path], operations: &[Operation]) -> f64 {
    let (mut head, mut length) = ([0.0_f64, 0.0], 0.0);
    for operation in operations {
        for path in paths.iter().filter(|path| path.layer == operation.layer) {
            let first = path.points[0];
            length += (first[0] - head[0]).hypot(first[1] - head[1]);
            head = if path.closed {
                first
            } else {
                *path.points.last().unwrap()
            };
        }
    }
    length
}

#[test]
fn no_sample_travels_further_than_in_the_order_of_its_drawing_and_some_travel_less() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/samples");
    let mut shorter = 0;
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    names.sort();
    for sample in names {
        let svg = std::fs::read_to_string(sample.join("input.svg")).unwrap();
        let operations: Vec<Operation> =
            serde_json::from_str(&std::fs::read_to_string(sample.join("operations.json")).unwrap())
                .unwrap();
        let paths = geom::svg::import(&svg).unwrap();
        let before = travel_in_drawing_order(&paths, &operations);
        let after = travel(&plan(&paths, &operations).unwrap());
        println!(
            "{}: {before:.1} mm before, {after:.1} mm now",
            sample.display()
        );
        assert!(
            after <= before + 1e-9,
            "{}: {after} > {before}",
            sample.display()
        );
        if after < before - 1e-9 {
            shorter += 1;
        }
    }
    assert!(shorter > 0, "the order of cutting made no sample shorter");
}

#[test]
fn near_is_measured_from_where_the_last_path_ended_not_from_the_origin() {
    // The line takes the head to (100, 0), where the far square is the near one.
    let paths = [
        path("a", &[[0.0, 0.0], [100.0, 0.0]], false),
        square(30.0, 5.0, 2.0),
        square(95.0, 5.0, 2.0),
    ];

    let toolpath = plan(&paths, &[cut("a")]).unwrap();

    assert_eq!(starts(&toolpath), [(0.0, 0.0), (95.0, 5.0), (30.0, 5.0)]);
}
