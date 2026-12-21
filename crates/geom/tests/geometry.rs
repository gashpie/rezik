use geom::align::{Align, Axis, distribute, offsets};
use geom::svg::{FLATTEN_TOLERANCE_MM, import, import_curves};
use geom::{bounds, flatten, flatten_transformed, hit, shapes};
use kurbo::{Affine, BezPath, Circle, ParamCurveNearest, PathEl, Point, Rect, Shape, Vec2};
use std::path::Path;

fn samples() -> Vec<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../cam/tests/samples");
    let mut texts: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| std::fs::read_to_string(entry.unwrap().path().join("input.svg")).unwrap())
        .collect();
    texts.sort();
    texts
}

#[test]
fn import_is_exactly_the_curves_divided_for_every_sample() {
    for text in samples() {
        let divided: Vec<geom::Path> = import_curves(&text)
            .unwrap()
            .iter()
            .flat_map(|curve| flatten(&curve.path, &curve.layer))
            .collect();

        assert_eq!(import(&text).unwrap(), divided);
    }
}

#[test]
fn a_curve_stays_a_curve_and_one_element_is_one_curve() {
    let text = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
        <g id="a"><circle cx="50" cy="50" r="20"/><path d="M 0 0 H 10 M 20 0 H 30"/></g></svg>"#;

    let curves = import_curves(text).unwrap();

    assert_eq!(curves.len(), 2, "one per element, with all its subpaths");
    assert!(
        curves[0]
            .path
            .elements()
            .iter()
            .any(|e| matches!(e, PathEl::CurveTo(..)))
    );
    assert_eq!(
        curves[1]
            .path
            .elements()
            .iter()
            .filter(|e| matches!(e, PathEl::MoveTo(_)))
            .count(),
        2
    );
    assert!(curves.iter().all(|curve| curve.layer == "a"));
}

/// The largest distance from the divided path to the curve, looked at in the middle and at the
/// quarters of every segment.
fn largest_distance(curve: &BezPath, divided: &[geom::Path]) -> f64 {
    let segments: Vec<_> = curve.segments().collect();
    let distance = |p: Point| {
        segments
            .iter()
            .map(|s| s.nearest(p, 1e-9).distance_sq)
            .fold(f64::MAX, f64::min)
            .sqrt()
    };
    let mut largest: f64 = 0.0;
    for path in divided {
        let mut points = path.points.clone();
        if path.closed {
            points.push(points[0]);
        }
        for pair in points.windows(2) {
            for t in [0.25, 0.5, 0.75] {
                let p = Point::new(
                    pair[0][0] + t * (pair[1][0] - pair[0][0]),
                    pair[0][1] + t * (pair[1][1] - pair[0][1]),
                );
                largest = largest.max(distance(p));
            }
        }
    }
    largest
}

#[test]
fn a_curve_made_ten_times_larger_is_divided_within_the_tolerance() {
    let circle = Circle::new((0.0, 0.0), 10.0).to_path(1e-6);
    let larger = Affine::scale(10.0);

    let divided = flatten_transformed(&circle, larger, "x");

    let largest = largest_distance(&(larger * circle.clone()), &divided);
    assert!(
        largest <= FLATTEN_TOLERANCE_MM + 1e-9,
        "{largest} mm from the curve"
    );
    assert!(
        largest > FLATTEN_TOLERANCE_MM / 10.0,
        "{largest}: the test would not see a coarse division"
    );
}

#[test]
fn the_bounds_are_the_ones_of_the_curves_after_the_matrix() {
    let circle = Circle::new((0.0, 0.0), 10.0).to_path(1e-6);
    let b = bounds(std::slice::from_ref(&circle), Affine::translate((5.0, 0.0))).unwrap();
    assert!(
        (b.x0 + 5.0).abs() < 1e-6
            && (b.x1 - 15.0).abs() < 1e-6
            && (b.y0 + 10.0).abs() < 1e-6
            && (b.y1 - 10.0).abs() < 1e-6,
        "{b:?}"
    );

    // A square of 10 turned by 45 degrees is 14.14 wide.
    let square = shapes::rectangle(10.0, 10.0);
    let b = bounds(&[square], Affine::rotate(std::f64::consts::FRAC_PI_4)).unwrap();
    assert!((b.width() - 200f64.sqrt()).abs() < 1e-9, "{b:?}");

    assert_eq!(bounds(&[], Affine::IDENTITY), None);
}

#[test]
fn the_shapes_start_at_the_origin_and_have_the_size_asked_for() {
    let size = |path: &BezPath| {
        let b = path.bounding_box();
        (b.x0, b.y0, b.x1, b.y1)
    };
    let close = |a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)| {
        [a.0 - b.0, a.1 - b.1, a.2 - b.2, a.3 - b.3]
            .iter()
            .all(|d| d.abs() < 1e-3)
    };

    assert!(close(
        size(&shapes::rectangle(30.0, 20.0)),
        (0.0, 0.0, 30.0, 20.0)
    ));
    assert!(close(
        size(&shapes::ellipse(30.0, 20.0)),
        (0.0, 0.0, 30.0, 20.0)
    ));
    assert!(close(
        size(&shapes::line(30.0, -20.0)),
        (0.0, -20.0, 30.0, 0.0)
    ));
    assert!(matches!(
        shapes::rectangle(1.0, 1.0).elements().last(),
        Some(PathEl::ClosePath)
    ));
    assert!(matches!(
        shapes::ellipse(1.0, 1.0).elements().last(),
        Some(PathEl::ClosePath)
    ));
    assert!(!matches!(
        shapes::line(1.0, 1.0).elements().last(),
        Some(PathEl::ClosePath)
    ));
    // The ellipse is within 0.001 mm of a true one.
    let ellipse = shapes::ellipse(40.0, 40.0);
    for t in 0..64 {
        let a = t as f64 / 64.0 * std::f64::consts::TAU;
        let p = Point::new(20.0 + 20.0 * a.cos(), 20.0 + 20.0 * a.sin());
        let d = ellipse
            .segments()
            .map(|s| s.nearest(p, 1e-9).distance_sq)
            .fold(f64::MAX, f64::min)
            .sqrt();
        assert!(d < 1e-3, "{d}");
    }
}

#[test]
fn a_point_hits_the_outline_or_the_inside_of_a_closed_path() {
    let square = shapes::rectangle(10.0, 10.0);
    let line = shapes::line(10.0, 10.0);
    let same = Affine::IDENTITY;

    assert!(
        hit::near(&square, same, Point::new(10.2, 5.0), 0.5),
        "near the edge"
    );
    assert!(
        !hit::near(&square, same, Point::new(11.0, 5.0), 0.5),
        "too far"
    );
    assert!(
        hit::near(&square, same, Point::new(5.0, 5.0), 0.5),
        "inside a closed path"
    );
    assert!(
        hit::near(&line, same, Point::new(5.1, 5.0), 0.5),
        "near a line"
    );
    assert!(
        !hit::near(&line, same, Point::new(8.0, 2.0), 0.5),
        "an open path has no inside"
    );

    let moved = Affine::translate((100.0, 0.0)) * Affine::scale(2.0);
    assert!(hit::near(&square, moved, Point::new(110.0, 10.0), 0.1));
    assert!(!hit::near(&square, moved, Point::new(5.0, 5.0), 0.1));
}

fn three() -> Vec<Rect> {
    vec![
        Rect::new(0.0, 0.0, 10.0, 10.0),
        Rect::new(20.0, 5.0, 40.0, 15.0),
        Rect::new(60.0, -10.0, 65.0, 30.0),
    ]
}

#[test]
fn aligning_moves_every_object_to_the_edge_or_centre_of_them_all() {
    let all = three();
    let cases = [
        (Align::Left, [0.0, -20.0, -60.0], 'x'),
        (Align::Right, [55.0, 25.0, 0.0], 'x'),
        (Align::CenterX, [27.5, 2.5, -30.0], 'x'),
        (Align::Top, [-10.0, -15.0, 0.0], 'y'),
        (Align::Bottom, [20.0, 15.0, 0.0], 'y'),
        (Align::CenterY, [5.0, 0.0, 0.0], 'y'),
    ];
    for (how, expected, axis) in cases {
        let moves = offsets(&all, how);
        for (k, (moved, want)) in moves.iter().zip(expected).enumerate() {
            let (along, across) = if axis == 'x' {
                (moved.x, moved.y)
            } else {
                (moved.y, moved.x)
            };
            assert!(
                (along - want).abs() < 1e-9 && across == 0.0,
                "{how:?} object {k}: {moved:?}, want {want}"
            );
        }
    }
}

#[test]
fn distributing_leaves_equal_gaps_and_the_first_and_last_where_they_are() {
    let all = three();

    let moves = distribute(&all, Axis::Horizontal);

    let placed: Vec<Rect> = all.iter().zip(&moves).map(|(r, v)| *r + *v).collect();
    assert_eq!(moves[0], Vec2::ZERO);
    assert_eq!(moves[2], Vec2::ZERO);
    let gaps = [placed[1].x0 - placed[0].x1, placed[2].x0 - placed[1].x1];
    assert!((gaps[0] - gaps[1]).abs() < 1e-9, "{gaps:?}");
    assert!(moves.iter().all(|v| v.y == 0.0));
    // Fewer than three are left as they are.
    assert_eq!(distribute(&all[..2], Axis::Vertical), vec![Vec2::ZERO; 2]);
}

#[test]
fn the_height_of_the_page() {
    let mm = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="45mm" viewBox="0 0 100 45"/>"#;
    assert_eq!(geom::svg::page_height_mm(mm).unwrap(), 45.0);
    // Without units a user unit is a px of 96 per inch.
    let px = r#"<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96"/>"#;
    assert_eq!(geom::svg::page_height_mm(px).unwrap(), 25.4);
}
