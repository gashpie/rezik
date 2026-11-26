use post::{Error, Profile, gcode};
use toolpath::{Op, Point, RasterLine, Toolpath};

fn at(x: f64, y: f64) -> Point {
    Point { x, y, z: 0.0 }
}

fn rapid(x: f64, y: f64) -> Op {
    Op::Rapid(at(x, y))
}

fn feed(x: f64, y: f64, power: u8, feed: f64) -> Op {
    Op::Feed {
        to: at(x, y),
        power,
        feed,
    }
}

fn run(ops: Vec<Op>) -> Vec<String> {
    gcode(&Toolpath { ops }, &Profile::default()).unwrap()
}

const HEADER: [&str; 4] = ["G21", "G90", "G54", "M4 S0"];
const FOOTER: [&str; 1] = ["M5"];

/// The lines between the header and the footer.
fn body(lines: &[String]) -> Vec<&str> {
    lines[HEADER.len()..lines.len() - FOOTER.len()]
        .iter()
        .map(String::as_str)
        .collect()
}

#[test]
fn an_empty_toolpath_is_the_header_and_the_footer() {
    assert_eq!(run(vec![]), [HEADER.as_slice(), FOOTER.as_slice()].concat());
}

#[test]
fn moves_are_absolute_and_power_and_feed_are_written_only_when_they_change() {
    let lines = run(vec![
        rapid(5.0, 5.0),
        feed(15.0, 5.0, 204, 600.0),
        feed(15.0, 15.0, 204, 600.0),
        feed(5.0, 15.0, 255, 600.0),
        rapid(0.0, 0.0),
    ]);

    assert_eq!(lines[..4], HEADER);
    assert_eq!(
        body(&lines),
        [
            "G0 X5 Y5",
            "G1 X15 S800 F600",
            "G1 Y15",
            "G1 X5 S1000",
            "G0 X0 Y0",
        ]
    );
    assert_eq!(lines[lines.len() - 1..], FOOTER);
}

#[test]
fn the_feed_rate_is_written_before_the_first_cut_and_whenever_it_changes() {
    let lines = run(vec![
        feed(10.0, 0.0, 255, 500.0),
        feed(20.0, 0.0, 255, 500.0),
        feed(30.0, 0.0, 255, 800.0),
    ]);

    // Nobody knows where the head is before the first move, so that one names both axes.
    assert_eq!(
        body(&lines),
        ["G1 X10 Y0 S1000 F500", "G1 X20", "G1 X30 F800"]
    );
}

#[test]
fn a_cut_with_no_power_does_not_write_a_power_that_is_already_zero() {
    let lines = run(vec![feed(10.0, 0.0, 0, 300.0)]);

    assert_eq!(body(&lines), ["G1 X10 Y0 F300"]);
}

#[test]
fn a_move_that_goes_nowhere_is_left_out() {
    let lines = run(vec![
        rapid(0.0, 0.0),
        feed(0.0, 0.0, 255, 500.0),
        feed(0.0001, -0.0002, 255, 500.0),
        rapid(1.0, 0.0),
    ]);

    // The first move is written even to the origin: the head may be anywhere.
    assert_eq!(body(&lines), ["G0 X0 Y0", "G0 X1"]);
}

#[test]
fn every_position_is_rounded_on_its_own_so_no_error_adds_up() {
    // 100 steps of 0.4 micrometres: a step alone rounds to nothing, together they are 40.
    let ops = (1..=100)
        .map(|i| feed(f64::from(i) * 0.0004, 0.0, 255, 100.0))
        .collect();
    let lines = run(ops);

    let body = body(&lines);
    assert_eq!(
        body.len(),
        41,
        "the first move, and a line for every micrometre"
    );
    assert!(body.last().unwrap().starts_with("G1 X0.04"), "{body:?}");
}

#[test]
fn numbers_have_no_needless_zeros_and_go_down_to_a_micrometre() {
    let lines = run(vec![
        rapid(0.001, -0.002),
        rapid(-2.5, 0.0),
        rapid(100.0, 12.345),
    ]);

    assert_eq!(
        body(&lines),
        ["G0 X0.001 Y-0.002", "G0 X-2.5 Y0", "G0 X100 Y12.345"]
    );
}

#[test]
fn the_axes_are_swapped_then_inverted_then_scaled() {
    let toolpath = Toolpath {
        ops: vec![rapid(10.0, 4.0)],
    };
    let line = |profile: Profile| body(&gcode(&toolpath, &profile).unwrap())[0].to_string();
    let identity = Profile::default();

    assert_eq!(
        line(Profile {
            swap_xy: true,
            ..identity.clone()
        }),
        "G0 X4 Y10"
    );
    // Inverting after the swap: the new x, which was y, is the one that changes its sign.
    assert_eq!(
        line(Profile {
            swap_xy: true,
            invert_x: true,
            ..identity.clone()
        }),
        "G0 X-4 Y10"
    );
    assert_eq!(
        line(Profile {
            invert_y: true,
            ..identity.clone()
        }),
        "G0 X10 Y-4"
    );
    assert_eq!(
        line(Profile {
            swap_xy: true,
            invert_y: true,
            scale_x: 2.0,
            scale_y: 0.5,
            ..identity
        }),
        "G0 X8 Y-5"
    );
}

#[test]
fn power_is_scaled_to_the_range_of_the_machine() {
    let s = |power_max, power| {
        let profile = Profile {
            power_max,
            ..Profile::default()
        };
        let lines = gcode(
            &Toolpath {
                ops: vec![feed(1.0, 0.0, power, 100.0)],
            },
            &profile,
        )
        .unwrap();
        body(&lines)[0]
            .split_whitespace()
            .find(|w| w.starts_with('S'))
            .unwrap()
            .to_string()
    };

    assert_eq!(s(1000, 204), "S800");
    assert_eq!(s(1000, 255), "S1000");
    assert_eq!(s(1000, 128), "S502");
    assert_eq!(s(255, 204), "S204");
}

#[test]
fn what_a_laser_cannot_do_is_an_error() {
    let profile = Profile::default();

    assert_eq!(
        gcode(
            &Toolpath {
                ops: vec![Op::Tool(2)]
            },
            &profile
        ),
        Err(Error::Unsupported("tool change"))
    );
    let high = Op::Rapid(Point {
        x: 0.0,
        y: 0.0,
        z: 5.0,
    });
    assert_eq!(
        gcode(
            &Toolpath {
                ops: vec![rapid(1.0, 1.0), high]
            },
            &profile
        ),
        Err(Error::NotFlat { op: 1 })
    );
}

#[test]
fn no_line_is_longer_than_grbl_takes() {
    let lines = run(vec![
        feed(123456.789, -123456.789, 255, 99999.5),
        rapid(-654321.123, 654321.123),
    ]);

    assert!(lines.iter().all(|line| line.len() <= 80), "{lines:?}");
}

#[test]
fn a_profile_is_read_from_json_and_what_is_missing_is_the_identity() {
    let profile: Profile = serde_json::from_str(r#"{"swap_xy": true, "scale_x": 1.01}"#).unwrap();

    assert_eq!(
        profile,
        Profile {
            swap_xy: true,
            scale_x: 1.01,
            ..Profile::default()
        }
    );
    assert_eq!(Profile::default().scale_y, 1.0);
    assert_eq!(Profile::default().power_max, 1000);
}

fn raster(start: (f64, f64), end: (f64, f64), step: f64, power: &[u8]) -> Op {
    Op::Raster(RasterLine {
        start: at(start.0, start.1),
        end: at(end.0, end.1),
        step,
        feed: 3000.0,
        power: power.to_vec(),
    })
}

fn raster_body(ops: Vec<Op>, profile: &Profile) -> Vec<String> {
    let lines = gcode(&Toolpath { ops }, profile).unwrap();
    assert_eq!(lines[..4], HEADER);
    assert_eq!(lines[lines.len() - 1..], FOOTER);
    lines[4..lines.len() - 1].to_vec()
}

#[test]
fn a_raster_line_is_one_move_for_every_run_of_equal_power() {
    // Six pixels of 0.5 mm from (10, 5): two dark, two at full power, one at half, one dark.
    let line = raster((10.0, 5.0), (13.0, 5.0), 0.5, &[0, 0, 255, 255, 128, 0]);

    assert_eq!(
        raster_body(vec![line], &Profile::default()),
        [
            "G0 X10 Y5",
            "G1 X11 F3000",
            "G1 X12 S1000",
            "G1 X12.5 S502",
            "G1 X13 S0"
        ]
    );
}

#[test]
fn a_raster_line_runs_in_its_own_direction_and_follows_the_profile() {
    // From right to left.
    let back = raster((3.0, 0.0), (1.0, 0.0), 1.0, &[255, 0]);
    assert_eq!(
        raster_body(vec![back.clone()], &Profile::default()),
        ["G0 X3 Y0", "G1 X2 S1000 F3000", "G1 X1 S0"]
    );

    let mirrored = Profile {
        invert_x: true,
        swap_xy: true,
        ..Profile::default()
    };
    assert_eq!(
        raster_body(vec![back], &mirrored),
        ["G0 X0 Y3", "G1 Y2 S1000 F3000", "G1 Y1 S0"],
        "x of the drawing is y of the machine after the swap"
    );
}

#[test]
fn a_raster_line_that_starts_where_the_head_is_needs_no_rapid() {
    let ops = vec![
        Op::Feed {
            to: at(2.0, 0.0),
            power: 0,
            feed: 3000.0,
        },
        raster((2.0, 0.0), (4.0, 0.0), 1.0, &[255, 255]),
        Op::Feed {
            to: at(6.0, 0.0),
            power: 0,
            feed: 3000.0,
        },
    ];

    assert_eq!(
        raster_body(ops, &Profile::default()),
        ["G1 X2 Y0 F3000", "G1 X4 S1000", "G1 X6 S0"]
    );
}

#[test]
fn the_ends_of_the_runs_of_a_long_raster_line_do_not_drift() {
    // A third of a millimetre cannot be written exactly: 300 pixels, every other one on.
    let power: Vec<u8> = (0..300).map(|i| if i % 2 == 0 { 255 } else { 0 }).collect();
    let lines = raster_body(
        vec![raster((0.0, 0.0), (100.0, 0.0), 1.0 / 3.0, &power)],
        &Profile::default(),
    );

    // The rapid to the start, and a move for every pixel.
    assert_eq!(lines.len(), 301);
    assert_eq!(lines[1], "G1 X0.333 S1000 F3000");
    assert_eq!(lines[2], "G1 X0.667 S0");
    assert_eq!(lines[300], "G1 X100 S0", "the end of the line is exact");
}

#[test]
fn a_raster_line_that_does_not_fit_its_pixels_or_leaves_the_plane_is_an_error() {
    let profile = Profile::default();
    let short = raster((0.0, 0.0), (1.0, 0.0), 0.5, &[1, 2, 3]);
    assert_eq!(
        gcode(&Toolpath { ops: vec![short] }, &profile),
        Err(Error::BadRaster { op: 0 })
    );

    let no_step = raster((0.0, 0.0), (0.0, 0.0), 0.0, &[1]);
    assert_eq!(
        gcode(&Toolpath { ops: vec![no_step] }, &profile),
        Err(Error::BadRaster { op: 0 })
    );

    let high = Op::Raster(RasterLine {
        start: Point {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        },
        end: Point {
            x: 1.0,
            y: 0.0,
            z: 1.0,
        },
        step: 1.0,
        feed: 3000.0,
        power: vec![255],
    });
    assert_eq!(
        gcode(&Toolpath { ops: vec![high] }, &profile),
        Err(Error::NotFlat { op: 0 })
    );

    // A line with no pixels is nothing.
    assert!(raster_body(vec![raster((5.0, 5.0), (5.0, 5.0), 0.1, &[])], &profile).is_empty());
}

#[test]
fn the_outline_runs_around_what_burns_with_the_laser_off() {
    let ops = vec![
        rapid(-50.0, -50.0),
        // A dark move, as an overscan is: it burns nothing and is not in the outline.
        feed(5.0, 10.0, 0, 600.0),
        feed(30.0, 10.0, 255, 600.0),
        rapid(100.0, 100.0),
        raster((12.0, 40.0), (8.0, 40.0), 1.0, &[9, 9, 9, 9]),
    ];

    let lines = post::outline(&Toolpath { ops }, &Profile::default()).unwrap();

    assert_eq!(
        lines.unwrap(),
        [
            "G21",
            "G90",
            "G54",
            "M5",
            "G0 X5 Y10",
            "G0 X30",
            "G0 Y40",
            "G0 X5",
            "G0 Y10"
        ]
    );
}

#[test]
fn the_outline_follows_the_profile_and_nothing_to_burn_has_none() {
    let ops = vec![rapid(0.0, 0.0), feed(10.0, 4.0, 255, 600.0)];
    let turned = Profile {
        swap_xy: true,
        invert_y: true,
        ..Profile::default()
    };

    let lines = post::outline(&Toolpath { ops }, &turned).unwrap().unwrap();

    // (10, 4) is (4, -10) on the machine.
    assert_eq!(
        lines[4..],
        ["G0 X0 Y-10", "G0 X4", "G0 Y0", "G0 X0", "G0 Y-10"]
    );
    let dark = vec![rapid(5.0, 5.0), feed(9.0, 9.0, 0, 600.0)];
    assert_eq!(
        post::outline(&Toolpath { ops: dark }, &Profile::default()),
        Ok(None)
    );
}

#[test]
fn a_jog_in_the_drawing_is_a_jog_of_the_machine_after_the_profile() {
    assert_eq!(post::jog(1.0, -2.0, &Profile::default()), (1.0, -2.0));
    let turned = Profile {
        swap_xy: true,
        invert_y: true,
        scale_x: 2.0,
        ..Profile::default()
    };
    assert_eq!(post::jog(1.0, -2.0, &turned), (-4.0, -1.0));
}
