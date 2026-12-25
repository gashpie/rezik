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

/// The samples of the checklist of milestone 4 (`docs/acceptance/m4-laser.md`), with the numbers
/// that the checklist tells the maintainer to expect.
mod milestone_4 {
    use doc::{Command, Cut, Document, Editor, Engrave, Fill, Kind, Shading};
    use post::Profile;
    use std::path::Path;

    fn sample(file: &str) -> Vec<u8> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/acceptance/samples")
            .join(file);
        std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    /// The document of a sample with its first layer switched on to do this.
    fn document(file: &str, kind: Kind) -> Document {
        let bytes = sample(file);
        let mut editor = Editor::new(Document::default());
        let command = if file.ends_with(".svg") {
            doc::import_svg(&mut editor, std::str::from_utf8(&bytes).unwrap()).unwrap()
        } else {
            doc::import_image(&mut editor, &bytes).unwrap()
        };
        editor.apply(command).unwrap();
        let mut layer = editor.document().layers[0].clone();
        layer.cut = Cut {
            kerf: 0.0,
            inside: false,
            lead: 0.0,
            air: false,
            tabs: Default::default(),
            own: false,
            enabled: true,
            power_percent: 20.0,
            feed: 600.0,
            passes: 1,
            kind,
        };
        editor.apply(Command::UpdateLayer(layer)).unwrap();
        editor.document().clone()
    }

    #[test]
    fn the_spiral_is_a_job_of_many_lines_that_does_not_fit_into_the_machine() {
        let toolpath = cam::plan_document(&document("spiral-long.svg", Kind::Cut)).unwrap();
        let lines = post::gcode(&toolpath, &Profile::default()).unwrap();

        assert!(lines.len() > 700, "only {} lines", lines.len());
        // It stays within its 60 mm square, about 2 mm from its edges.
        let outline = post::outline(&toolpath, &Profile::default())
            .unwrap()
            .unwrap();
        let number = |line: &str, axis: char| -> f64 {
            let word = line.split_whitespace().find(|w| w.starts_with(axis));
            word.unwrap_or_else(|| panic!("no {axis} in {line}"))[1..]
                .parse()
                .unwrap()
        };
        let (left, top) = (number(&outline[4], 'X'), number(&outline[4], 'Y'));
        let (right, bottom) = (number(&outline[5], 'X'), number(&outline[6], 'Y'));
        for near_edge in [left, top, 60.0 - right, 60.0 - bottom] {
            assert!((1.5..4.5).contains(&near_edge), "{outline:?}");
        }
    }

    #[test]
    fn the_image_is_40_by_20_mm_and_its_outline_is_the_frame_of_what_burns() {
        let engrave = Engrave {
            lines_per_mm: 10.0,
            shading: Shading::Dither,
            overscan: 2.5,
        };
        let document = document("shades-40x20.png", Kind::Engrave(engrave));
        let image = document.objects[0].image.as_ref().unwrap();
        assert_eq!((image.width_mm, image.height_mm), (40.0, 20.0));

        let toolpath = cam::plan_document(&document).unwrap();
        let outline = post::outline(&toolpath, &Profile::default())
            .unwrap()
            .unwrap();

        // The left half is a ramp from black, the right half is dark at its edges: the engraving
        // reaches from the left edge to the right one, and from the first line to the last.
        assert_eq!(
            outline[4..],
            ["G0 X0 Y0.05", "G0 X40", "G0 Y19.95", "G0 X0", "G0 Y0.05"]
        );
        // 200 lines, each with its overscan.
        let rapids = post::gcode(&toolpath, &Profile::default())
            .unwrap()
            .iter()
            .filter(|line| line.starts_with("G0"))
            .count();
        assert_eq!(rapids, 200);
    }

    #[test]
    fn the_letters_are_filled_and_their_holes_are_not() {
        let fill = Kind::Fill(Fill {
            gap: 0.2,
            angle: 0.0,
            rings: false,
        });
        let toolpath = cam::plan_document(&document("letters.svg", fill)).unwrap();
        let lines = post::gcode(&toolpath, &Profile::default()).unwrap();

        // No cut crosses the middle of the hole of the O, at (7, 7).
        let mut at = (0.0_f64, 0.0_f64);
        for line in lines
            .iter()
            .filter(|l| l.starts_with("G0") || l.starts_with("G1"))
        {
            let from = at;
            for word in line.split_whitespace() {
                match (word.chars().next(), word[1..].parse::<f64>()) {
                    (Some('X'), Ok(v)) => at.0 = v,
                    (Some('Y'), Ok(v)) => at.1 = v,
                    _ => {}
                }
            }
            let through = line.starts_with("G1")
                && (at.1 - 7.0).abs() < 2.0
                && from.0.min(at.0) < 7.0
                && from.0.max(at.0) > 7.0;
            assert!(!through, "{line} from {from:?} burns the hole of the O");
        }
        assert!(lines.len() > 150, "only {} lines", lines.len());
    }
}

/// Part 8 of the checklist of milestone 4: when the letters are cut, each hole comes before the
/// letter around it.
#[test]
fn the_holes_of_the_letters_are_cut_before_the_letters() {
    let lines = gcode("letters.svg", "text", 10.0, &Profile::default());

    // Every path starts with a rapid: the hole of the O at (7, 4.5) and then the O at (7, 2), where
    // only y changes; the hole of the A at (18.8, 8) and then the A at (15, 12); and the I.
    let starts: Vec<&str> = lines
        .iter()
        .filter(|l| l.starts_with("G0"))
        .map(String::as_str)
        .collect();
    assert_eq!(
        starts,
        [
            "G0 X7 Y4.5",
            "G0 Y2",
            "G0 X18.8 Y8",
            "G0 X15 Y12",
            "G0 X28 Y2"
        ]
    );
}
