use geom::svg::{FLATTEN_TOLERANCE_MM, import};

/// A drawing of 100 x 100 mm in which one user unit is one millimetre.
fn mm(body: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">{body}</svg>"#
    )
}

fn close(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
}

#[test]
fn a_square_is_four_points_in_millimetres_and_closed() {
    let paths = import(&mm(r#"<g id="cut"><path d="M 0 0 H 10 V 10 H 0 Z"/></g>"#)).unwrap();

    assert_eq!(paths.len(), 1);
    assert_eq!(paths[0].layer, "cut");
    assert!(paths[0].closed);
    let expected = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
    assert_eq!(paths[0].points.len(), 4, "{:?}", paths[0].points);
    for (point, expected) in paths[0].points.iter().zip(expected) {
        assert!(close(*point, expected), "{point:?} against {expected:?}");
    }
}

#[test]
fn a_pixel_is_one_96th_of_an_inch() {
    // 96 px are 25.4 mm.
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96"><path d="M 0 0 L 96 48"/></svg>"#;

    let paths = import(svg).unwrap();

    assert!(
        close(paths[0].points[1], [25.4, 12.7]),
        "{:?}",
        paths[0].points
    );
}

#[test]
fn an_open_path_stays_open() {
    let paths = import(&mm(r#"<path d="M 1 1 L 5 1 L 5 5"/>"#)).unwrap();

    assert!(!paths[0].closed);
    assert_eq!(paths[0].points.len(), 3);
}

#[test]
fn every_subpath_is_a_path_of_its_own() {
    let paths = import(&mm(r#"<path d="M 0 0 L 4 0 M 10 10 L 14 10 L 14 14 Z"/>"#)).unwrap();

    assert_eq!(paths.len(), 2);
    assert!(!paths[0].closed && paths[1].closed);
    assert_eq!(paths[1].points.len(), 3);
}

#[test]
fn transforms_of_the_path_and_of_its_groups_are_applied() {
    let svg = mm(
        r#"<g id="a" transform="translate(10 20)"><path d="M 0 0 L 5 0" transform="scale(2)"/>
        <path d="M 0 0 L 5 0" transform="rotate(90)"/></g>"#,
    );

    let paths = import(&svg).unwrap();

    assert!(
        close(paths[0].points[1], [20.0, 20.0]),
        "{:?}",
        paths[0].points
    );
    assert!(
        close(paths[1].points[1], [10.0, 25.0]),
        "{:?}",
        paths[1].points
    );
}

#[test]
fn a_layer_is_the_outermost_group_with_an_id() {
    let svg = mm(r#"<path id="loose" d="M 0 0 L 1 0"/>
        <g id="outer"><g id="inner"><path d="M 0 1 L 1 1"/></g><path d="M 0 2 L 1 2"/></g>
        <g><path d="M 0 3 L 1 3"/></g>"#);

    let paths = import(&svg).unwrap();
    let names: Vec<&str> = paths.iter().map(|p| p.layer.as_str()).collect();

    assert_eq!(names, ["", "outer", "outer", ""]);
}

#[test]
fn paths_come_in_the_order_of_the_file() {
    let svg = mm(r#"<path d="M 0 0 L 1 0"/><path d="M 0 5 L 1 5"/><path d="M 0 9 L 1 9"/>"#);

    let ys: Vec<f64> = import(&svg)
        .unwrap()
        .iter()
        .map(|p| p.points[0][1])
        .collect();

    assert_eq!(
        ys.iter().map(|y| y.round()).collect::<Vec<_>>(),
        [0.0, 5.0, 9.0]
    );
}

#[test]
fn a_circle_is_flattened_within_the_tolerance() {
    let paths = import(&mm(r#"<circle cx="50" cy="50" r="20"/>"#)).unwrap();
    let points = &paths[0].points;
    let distance = |p: [f64; 2]| ((p[0] - 50.0).powi(2) + (p[1] - 50.0).powi(2)).sqrt();

    assert!(paths[0].closed);
    assert!(points.len() > 30, "{} points", points.len());
    // The corners of the polygon lie on the circle (the circle of usvg is four Bézier arcs, which
    // is off by 0.03 %) and the middle of every side is not further inside than the tolerance.
    for point in points {
        assert!(
            (distance(*point) - 20.0).abs() < FLATTEN_TOLERANCE_MM,
            "{point:?}"
        );
    }
    for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
        let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        assert!(
            20.0 - distance(middle) < 2.0 * FLATTEN_TOLERANCE_MM,
            "{a:?} {b:?}"
        );
    }
}

#[test]
fn a_path_without_a_visible_shape_is_left_out() {
    let paths = import(&mm(
        r#"<path d="M 0 0 L 1 0" display="none"/><path d="M 0 1"/>"#,
    ))
    .unwrap();

    assert!(paths.is_empty(), "{paths:?}");
}

#[test]
fn text_is_not_read() {
    let paths = import(&mm(
        r#"<text x="1" y="10">cut</text><path d="M 0 0 L 1 0"/>"#,
    ))
    .unwrap();

    assert_eq!(paths.len(), 1);
}

#[test]
fn something_that_is_not_an_svg_is_an_error() {
    assert!(import("this is not an svg").is_err());
}
