//! The drawings of the acceptance checklist (`docs/acceptance/m2-first-cut.md`) and what a machine
//! profile does to them. The checklist tells the maintainer what to expect on the real laser, and
//! these tests are what the expectations stand on.

use post::Profile;
use std::path::Path;

/// The G-code of a drawing of `docs/acceptance/samples`, cut on `layer` with this power (percent).
fn gcode(file: &str, layer: &str, power_percent: f64, profile: &Profile) -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/acceptance/samples")
        .join(file);
    let svg = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let operations: Vec<cam::Operation> = serde_json::from_value(serde_json::json!([
        { "layer": layer, "operation": "cut", "power_percent": power_percent, "feed": 600, "passes": 1 }
    ]))
    .unwrap();
    let paths = geom::svg::import(&svg).expect("the drawing cannot be read");
    let toolpath = cam::plan(&paths, &operations).expect("the layer is not in the drawing");
    post::gcode(&toolpath, profile).expect("the drawing is not G-code for a laser")
}

/// Where the head is after every move, from the work zero (0, 0), where it starts. The positions
/// are absolute.
fn positions(lines: &[String]) -> Vec<(f64, f64)> {
    assert!(
        lines.iter().any(|l| l == "G90") && !lines.iter().any(|l| l == "G91"),
        "the positions are not absolute"
    );
    let (mut x, mut y) = (0.0, 0.0);
    let mut all = vec![(x, y)];
    for line in lines
        .iter()
        .filter(|l| l.starts_with("G0 ") || l.starts_with("G1 "))
    {
        for word in line.split_whitespace() {
            match (word.chars().next(), word[1..].parse::<f64>()) {
                (Some('X'), Ok(value)) => x = value,
                (Some('Y'), Ok(value)) => y = value,
                _ => {}
            }
        }
        all.push((x, y));
    }
    all
}

/// The smallest and the largest x and y that the head reaches: ((min x, min y), (max x, max y)).
fn extent(lines: &[String]) -> ((f64, f64), (f64, f64)) {
    let points = positions(lines);
    let fold = |pick: fn(&(f64, f64)) -> f64| {
        points
            .iter()
            .map(pick)
            .fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
    };
    let (min_x, max_x) = fold(|p| p.0);
    let (min_y, max_y) = fold(|p| p.1);
    ((min_x, min_y), (max_x, max_y))
}

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() < 0.002
}

fn assert_extent(lines: &[String], min: (f64, f64), max: (f64, f64)) {
    let ((min_x, min_y), (max_x, max_y)) = extent(lines);
    assert!(
        close(min_x, min.0) && close(min_y, min.1) && close(max_x, max.0) && close(max_y, max.1),
        "the head reaches ({min_x}, {min_y}) to ({max_x}, {max_y}), expected {min:?} to {max:?}"
    );
}

#[test]
fn the_rectangle_is_100_mm_by_50_mm_and_the_head_comes_back_to_where_it_began() {
    let lines = gcode(
        "rectangle-100x50.svg",
        "rectangle",
        5.0,
        &Profile::default(),
    );

    assert_extent(&lines, (0.0, 0.0), (100.0, 50.0));
    let end = *positions(&lines).last().unwrap();
    assert!(
        close(end.0, 0.0) && close(end.1, 0.0),
        "the head ends at {end:?}"
    );
}

#[test]
fn the_f_is_30_mm_by_40_mm_and_goes_down_and_to_the_right_of_the_head() {
    let lines = gcode("orientation.svg", "orientation", 5.0, &Profile::default());

    assert_extent(&lines, (0.0, 0.0), (30.0, 40.0));
}

#[test]
fn inverting_y_turns_the_drawing_to_the_other_side_of_the_head() {
    let profile = Profile {
        invert_y: true,
        ..Profile::default()
    };

    assert_extent(
        &gcode("orientation.svg", "orientation", 5.0, &profile),
        (0.0, -40.0),
        (30.0, 0.0),
    );
    assert_extent(
        &gcode("rectangle-100x50.svg", "rectangle", 5.0, &profile),
        (0.0, -50.0),
        (100.0, 0.0),
    );
}

#[test]
fn inverting_x_turns_the_drawing_to_the_left_of_the_head() {
    let profile = Profile {
        invert_x: true,
        ..Profile::default()
    };

    assert_extent(
        &gcode("orientation.svg", "orientation", 5.0, &profile),
        (-30.0, 0.0),
        (0.0, 40.0),
    );
}

#[test]
fn swapping_the_axes_makes_the_rectangle_50_mm_in_x_and_100_mm_in_y() {
    let profile = Profile {
        swap_xy: true,
        ..Profile::default()
    };

    assert_extent(
        &gcode("rectangle-100x50.svg", "rectangle", 5.0, &profile),
        (0.0, 0.0),
        (50.0, 100.0),
    );
}

#[test]
fn the_scale_of_an_axis_makes_the_machine_go_further_by_that_much() {
    // 1 percent in X only: the machine goes 101 mm for 100 mm, and Y stays as it is.
    let profile = Profile {
        scale_x: 1.01,
        ..Profile::default()
    };

    assert_extent(
        &gcode("rectangle-100x50.svg", "rectangle", 5.0, &profile),
        (0.0, 0.0),
        (101.0, 50.0),
    );
}

/// The values of `S` that appear in the G-code.
fn spindle_values(lines: &[String]) -> Vec<f64> {
    lines
        .iter()
        .flat_map(|line| line.split_whitespace())
        .filter_map(|word| word.strip_prefix('S')?.parse::<f64>().ok())
        .collect()
}

#[test]
fn a_dark_run_has_no_power_anywhere_and_a_run_at_5_percent_has_some() {
    // The first step of the checklist stands on this: at 0 percent the laser does not light.
    let dark = gcode("orientation.svg", "orientation", 0.0, &Profile::default());
    assert!(!spindle_values(&dark).is_empty());
    assert!(spindle_values(&dark).iter().all(|&s| s == 0.0), "{dark:?}");

    let low = gcode("orientation.svg", "orientation", 5.0, &Profile::default());
    assert!(spindle_values(&low).iter().any(|&s| s > 0.0), "{low:?}");
    // 5 percent of $30=1000 is about 50, and in any case far from full power.
    assert!(spindle_values(&low).iter().all(|&s| s <= 100.0), "{low:?}");
}
