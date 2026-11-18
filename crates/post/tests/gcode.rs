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

const HEADER: [&str; 3] = ["G21", "G91", "M4 S0"];
const FOOTER: [&str; 2] = ["M5", "G90"];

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
fn moves_are_relative_and_power_and_feed_are_written_only_when_they_change() {
    let lines = run(vec![
        rapid(5.0, 5.0),
        feed(15.0, 5.0, 204, 600.0),
        feed(15.0, 15.0, 204, 600.0),
        feed(5.0, 15.0, 255, 600.0),
        rapid(0.0, 0.0),
    ]);

    assert_eq!(lines[..3], HEADER);
    assert_eq!(
        body(&lines),
        [
            "G0 X5 Y5",
            "G1 X10 S800 F600",
            "G1 Y10",
            "G1 X-10 S1000",
            "G0 X-5 Y-15",
        ]
    );
    assert_eq!(lines[lines.len() - 2..], FOOTER);
}

#[test]
fn the_feed_rate_is_written_before_the_first_cut_and_whenever_it_changes() {
    let lines = run(vec![
        feed(10.0, 0.0, 255, 500.0),
        feed(20.0, 0.0, 255, 500.0),
        feed(30.0, 0.0, 255, 800.0),
    ]);

    assert_eq!(body(&lines), ["G1 X10 S1000 F500", "G1 X10", "G1 X10 F800"]);
}

#[test]
fn a_cut_with_no_power_does_not_write_a_power_that_is_already_zero() {
    let lines = run(vec![feed(10.0, 0.0, 0, 300.0)]);

    assert_eq!(body(&lines), ["G1 X10 F300"]);
}

#[test]
fn a_move_that_goes_nowhere_is_left_out() {
    let lines = run(vec![
        rapid(0.0, 0.0),
        feed(0.0, 0.0, 255, 500.0),
        feed(0.0001, -0.0002, 255, 500.0),
        rapid(1.0, 0.0),
    ]);

    assert_eq!(body(&lines), ["G0 X1"]);
}

#[test]
fn the_error_of_rounding_does_not_add_up() {
    // 100 steps of 0.4 micrometres: every step alone rounds to nothing, together they are 40.
    let ops = (1..=100)
        .map(|i| feed(f64::from(i) * 0.0004, 0.0, 255, 100.0))
        .collect();
    let lines = run(ops);

    let total: f64 = body(&lines)
        .iter()
        .map(|line| {
            let x = line
                .split_whitespace()
                .find(|w| w.starts_with('X'))
                .unwrap();
            x[1..].parse::<f64>().unwrap()
        })
        .sum();
    assert!(
        (total - 0.04).abs() < 1e-9,
        "the moves add up to {total} mm"
    );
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
        [
            "G0 X0.001 Y-0.002",
            "G0 X-2.501 Y0.002",
            "G0 X102.5 Y12.345"
        ]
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
    let raster = Op::Raster(RasterLine {
        start: at(0.0, 0.0),
        end: at(1.0, 0.0),
        step: 0.1,
        power: vec![1, 2],
    });
    let profile = Profile::default();

    assert_eq!(
        gcode(&Toolpath { ops: vec![raster] }, &profile),
        Err(Error::Unsupported("raster"))
    );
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
