use cam::{Kind, Operation, PlanError, plan};
use geom::Path;
use toolpath::{Op, Point};

fn path(layer: &str, points: &[[f64; 2]], closed: bool) -> Path {
    Path {
        layer: layer.to_string(),
        points: points.to_vec(),
        closed,
    }
}

fn cut(layer: &str, power_percent: f64, feed: f64, passes: u32) -> Operation {
    Operation {
        layer: layer.to_string(),
        kind: Kind::Cut {
            power_percent,
            feed,
            passes,
        },
    }
}

fn at(x: f64, y: f64) -> Point {
    Point { x, y, z: 0.0 }
}

fn feed(x: f64, y: f64, power: u8, feed: f64) -> Op {
    Op::Feed {
        to: at(x, y),
        power,
        feed,
    }
}

#[test]
fn an_open_path_is_one_rapid_move_and_a_cut_along_it() {
    let paths = [path("a", &[[0.0, 0.0], [10.0, 0.0], [10.0, 5.0]], false)];

    let toolpath = plan(&paths, &[cut("a", 80.0, 600.0, 1)]).unwrap();

    assert_eq!(
        toolpath.ops,
        [
            Op::Rapid(at(0.0, 0.0)),
            feed(10.0, 0.0, 204, 600.0),
            feed(10.0, 5.0, 204, 600.0),
        ]
    );
}

#[test]
fn a_closed_path_returns_to_where_it_began() {
    let paths = [path("a", &[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]], true)];

    let toolpath = plan(&paths, &[cut("a", 100.0, 1000.0, 1)]).unwrap();

    assert_eq!(toolpath.ops.len(), 4);
    assert_eq!(toolpath.ops[3], feed(0.0, 0.0, 255, 1000.0));
}

#[test]
fn every_pass_goes_over_the_path_again_from_a_rapid_move() {
    let paths = [path("a", &[[0.0, 0.0], [10.0, 0.0]], false)];

    let toolpath = plan(&paths, &[cut("a", 50.0, 500.0, 3)]).unwrap();

    assert_eq!(toolpath.ops.len(), 6);
    assert_eq!(toolpath.ops[0], Op::Rapid(at(0.0, 0.0)));
    assert_eq!(toolpath.ops[2], Op::Rapid(at(0.0, 0.0)));
    assert_eq!(toolpath.ops[4], Op::Rapid(at(0.0, 0.0)));
}

#[test]
fn power_is_a_percentage_of_255_rounded() {
    let paths = [path("a", &[[0.0, 0.0], [1.0, 0.0]], false)];
    let power = |percent| match plan(&paths, &[cut("a", percent, 1.0, 1)]).unwrap().ops[1] {
        Op::Feed { power, .. } => power,
        _ => panic!("not a cut"),
    };

    assert_eq!(power(0.0), 0);
    assert_eq!(power(50.0), 128);
    assert_eq!(power(100.0), 255);
    assert_eq!(power(120.0), 255, "more than 100 % is 100 %");
    assert_eq!(power(-5.0), 0, "less than 0 % is 0 %");
}

#[test]
fn operations_run_in_the_order_given_each_over_the_paths_of_its_layer() {
    let paths = [
        path("first", &[[0.0, 0.0], [1.0, 0.0]], false),
        path("second", &[[5.0, 5.0], [6.0, 5.0]], false),
        path("first", &[[2.0, 2.0], [3.0, 2.0]], false),
    ];

    let toolpath = plan(
        &paths,
        &[cut("second", 10.0, 100.0, 1), cut("first", 20.0, 200.0, 1)],
    )
    .unwrap();

    let starts: Vec<Point> = toolpath
        .ops
        .iter()
        .filter_map(|op| match op {
            Op::Rapid(to) => Some(*to),
            _ => None,
        })
        .collect();
    // The layer `second` first; then the paths of `first`, the nearer one first and each from
    // its nearer end (see `tests/order.rs`).
    assert_eq!(starts, [at(5.0, 5.0), at(3.0, 2.0), at(1.0, 0.0)]);
}

#[test]
fn a_layer_without_an_operation_is_not_cut() {
    let paths = [
        path("cut", &[[0.0, 0.0], [1.0, 0.0]], false),
        path("sketch", &[[9.0, 9.0], [8.0, 9.0]], false),
    ];

    let toolpath = plan(&paths, &[cut("cut", 10.0, 100.0, 1)]).unwrap();

    assert_eq!(toolpath.ops.len(), 2);
}

#[test]
fn an_operation_for_a_layer_that_does_not_exist_is_an_error() {
    let paths = [path("cut", &[[0.0, 0.0], [1.0, 0.0]], false)];

    let result = plan(&paths, &[cut("kut", 10.0, 100.0, 1)]);

    assert!(matches!(result, Err(PlanError::UnknownLayer(name)) if name == "kut"));
}

#[test]
fn an_operation_is_read_from_json() {
    let operations: Vec<Operation> = serde_json::from_str(
        r#"[{"layer": "outline", "operation": "cut", "power_percent": 80, "feed": 600, "passes": 2}]"#,
    )
    .unwrap();

    assert_eq!(operations, [cut("outline", 80.0, 600.0, 2)]);
}
