use geom::Path;
use geom::hatch::hatch;

fn closed(points: &[[f64; 2]]) -> Path {
    Path {
        layer: String::new(),
        points: points.to_vec(),
        closed: true,
    }
}

fn square(x: f64, y: f64, size: f64) -> Path {
    closed(&[[x, y], [x + size, y], [x + size, y + size], [x, y + size]])
}

fn close(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
}

fn assert_lines(actual: &[[[f64; 2]; 2]], expected: &[[[f64; 2]; 2]]) {
    assert_eq!(actual.len(), expected.len(), "{actual:?}");
    for (k, (a, e)) in actual.iter().zip(expected).enumerate() {
        assert!(
            close(a[0], e[0]) && close(a[1], e[1]),
            "line {k}: {a:?}, expected {e:?}"
        );
    }
}

#[test]
fn a_square_is_filled_with_lines_a_gap_apart_that_run_back_and_forth() {
    // 10 mm with a gap of 2: lines at y = 1, 3, 5, 7, 9, on a grid that starts half a gap from 0.
    let lines = hatch(&[square(0.0, 0.0, 10.0)], 2.0, 0.0);

    assert_lines(
        &lines,
        &[
            [[0.0, 1.0], [10.0, 1.0]],
            [[10.0, 3.0], [0.0, 3.0]],
            [[0.0, 5.0], [10.0, 5.0]],
            [[10.0, 7.0], [0.0, 7.0]],
            [[0.0, 9.0], [10.0, 9.0]],
        ],
    );
}

#[test]
fn a_hole_is_left_out() {
    // A square of 10 with a square hole from 4 to 6: only the line at y = 5 crosses the hole.
    let lines = hatch(&[square(0.0, 0.0, 10.0), square(4.0, 4.0, 2.0)], 2.0, 0.0);

    assert_eq!(lines.len(), 6);
    assert_lines(
        &lines[2..4],
        &[[[0.0, 5.0], [4.0, 5.0]], [[6.0, 5.0], [10.0, 5.0]]],
    );
    assert_lines(&lines[4..5], &[[[10.0, 7.0], [0.0, 7.0]]]);
}

#[test]
fn a_line_that_runs_back_takes_its_pieces_from_the_right() {
    // Two squares side by side: the second line starts at the right one.
    let lines = hatch(&[square(0.0, 0.0, 4.0), square(6.0, 0.0, 4.0)], 2.0, 0.0);

    assert_lines(
        &lines,
        &[
            [[0.0, 1.0], [4.0, 1.0]],
            [[6.0, 1.0], [10.0, 1.0]],
            [[10.0, 3.0], [6.0, 3.0]],
            [[4.0, 3.0], [0.0, 3.0]],
        ],
    );
}

#[test]
fn the_angle_turns_the_lines() {
    // At 90 degrees the lines run along y, at x = 1, 3, 5, 7, 9.
    let lines = hatch(&[square(0.0, 0.0, 10.0)], 2.0, 90.0);

    assert_eq!(lines.len(), 5);
    let mut xs: Vec<f64> = lines.iter().map(|l| l[0][0]).collect();
    xs.sort_by(f64::total_cmp);
    for (x, want) in xs.iter().zip([1.0, 3.0, 5.0, 7.0, 9.0]) {
        assert!((x - want).abs() < 1e-9, "{xs:?}");
    }
    for line in &lines {
        assert!(
            (line[0][0] - line[1][0]).abs() < 1e-9,
            "not along y: {line:?}"
        );
        assert!(
            ((line[0][1] - line[1][1]).abs() - 10.0).abs() < 1e-9,
            "{line:?}"
        );
    }
}

#[test]
fn slanted_lines_keep_their_gap_and_fill_the_area() {
    let gap = 0.5;
    let lines = hatch(&[square(0.0, 0.0, 10.0)], gap, 45.0);

    // Every line runs at 45 degrees, and ends on the edge of the square.
    let on_edge = |p: [f64; 2]| {
        [p[0], p[1], 10.0 - p[0], 10.0 - p[1]]
            .iter()
            .any(|d| d.abs() < 1e-9)
    };
    let mut offsets = Vec::new();
    let mut length = 0.0_f64;
    for line in &lines {
        let (dx, dy) = (line[1][0] - line[0][0], line[1][1] - line[0][1]);
        assert!(
            (dx.abs() - dy.abs()).abs() < 1e-9 && dx * dy > 0.0,
            "{line:?}"
        );
        assert!(on_edge(line[0]) && on_edge(line[1]), "{line:?}");
        length += dx.hypot(dy);
        // How far the line is from the origin, across the lines.
        offsets.push((line[0][1] - line[0][0]) / 2f64.sqrt());
    }
    offsets.sort_by(f64::total_cmp);
    assert!(
        offsets.windows(2).all(|w| (w[1] - w[0] - gap).abs() < 1e-9),
        "the gap is not {gap}"
    );
    // The lines, each a gap wide, cover the 100 square millimetres.
    assert!((length * gap - 100.0).abs() < 1.0, "{}", length * gap);
}

#[test]
fn the_lines_of_two_shapes_are_on_the_same_grid() {
    // Wherever a shape is, its lines are at whole gaps and a half from zero, so that shapes that
    // touch are filled as one.
    let lines = hatch(&[square(3.3, 7.1, 5.0)], 2.0, 0.0);

    assert_eq!(
        lines.iter().map(|l| l[0][1]).collect::<Vec<_>>(),
        [9.0, 11.0]
    );
}

/// A polygon of n corners on a circle.
fn circle(cx: f64, cy: f64, r: f64, n: usize) -> Path {
    let points: Vec<[f64; 2]> = (0..n)
        .map(|k| {
            let a = k as f64 / n as f64 * std::f64::consts::TAU;
            [cx + r * a.cos(), cy + r * a.sin()]
        })
        .collect();
    closed(&points)
}

#[test]
fn every_line_of_a_ring_lies_in_the_ring() {
    // The letter O: a circle of 10 with a hole of 6, at an angle that fits no edge.
    let lines = hatch(
        &[circle(0.0, 0.0, 10.0, 90), circle(0.0, 0.0, 6.0, 60)],
        0.3,
        30.0,
    );

    assert!(lines.len() > 80, "only {} lines", lines.len());
    for line in &lines {
        for t in [0.02, 0.5, 0.98] {
            let x = line[0][0] + t * (line[1][0] - line[0][0]);
            let y = line[0][1] + t * (line[1][1] - line[0][1]);
            let r = x.hypot(y);
            // The polygons lie a little inside of their circles.
            assert!(
                r < 10.0 + 1e-9 && r > 6.0 * (std::f64::consts::PI / 60.0).cos() - 1e-9,
                "({x}, {y}) is at {r}"
            );
        }
    }
}

#[test]
fn what_has_no_area_is_not_filled() {
    let open = Path {
        layer: String::new(),
        points: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]],
        closed: false,
    };

    assert!(hatch(&[open], 1.0, 0.0).is_empty());
    assert!(hatch(&[], 1.0, 0.0).is_empty());
    assert!(hatch(&[closed(&[[0.0, 0.0], [5.0, 5.0]])], 1.0, 0.0).is_empty());
    // A gap that is not a length above zero fills nothing.
    for gap in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(
            hatch(&[square(0.0, 0.0, 10.0)], gap, 0.0).is_empty(),
            "{gap}"
        );
    }
}

#[test]
fn a_line_through_a_corner_is_cut_once() {
    // A diamond whose left and right corners are exactly on the line at y = 1.
    let diamond = closed(&[[0.0, 1.0], [5.0, -4.0], [10.0, 1.0], [5.0, 6.0]]);

    let lines = hatch(&[diamond], 2.0, 0.0);

    let middle: Vec<_> = lines
        .iter()
        .filter(|l| (l[0][1] - 1.0).abs() < 1e-9)
        .collect();
    assert_eq!(middle.len(), 1, "{lines:?}");
    assert!(((middle[0][0][0] - middle[0][1][0]).abs() - 10.0).abs() < 1e-9);
}
