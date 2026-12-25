//! The calibration guide: its test pattern as a job, and the profile from what the user saw.
//! The computation is `post::calibrate`.

use post::calibrate::{self, LONG, PATTERN_LAYER, PATTERN_PATH, SHORT, Seen};
use serde::Deserialize;
use serde_json::{Value, json};

/// What the UI draws: the pattern, its size, and the eight ways in which it can lie on the table.
pub fn pattern() -> Value {
    let pictures: Vec<Value> = calibrate::pictures()
        .into_iter()
        .map(|(seen, matrix)| json!({ "seen": seen, "matrix": matrix }))
        .collect();
    json!({ "path": PATTERN_PATH, "long": LONG, "short": SHORT, "pictures": pictures })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Solve {
    /// The profile that the pattern was cut with.
    profile: post::Profile,
    seen: Seen,
    long: f64,
    short: f64,
    /// The long side of the pattern that was cut, in mm.
    #[serde(default = "default_long")]
    drawn: f64,
}

fn default_long() -> f64 {
    LONG
}

/// The long side of a pattern that can be cut, in mm.
const SIZES: std::ops::RangeInclusive<f64> = 50.0..=2000.0;

fn check_size(long: f64) -> Result<(), String> {
    if SIZES.contains(&long) {
        Ok(())
    } else {
        Err(format!(
            "the long side of the pattern must be from 50 to 2000 mm, it is {long}"
        ))
    }
}

/// The profile with which the table shows the screen.
pub fn solve(args: Value) -> Result<Value, String> {
    let args: Solve = serde_json::from_value(args).map_err(|e| format!("bad arguments: {e}"))?;
    check_size(args.drawn)?;
    // A scale is a ratio, so the measures of a larger pattern are those of the pattern of 100 mm
    // made smaller by the same factor.
    let to_usual = LONG / args.drawn;
    let profile = calibrate::calibrate(
        &args.profile,
        args.seen,
        args.long * to_usual,
        args.short * to_usual,
    )
    .map_err(|e| e.to_string())?;
    Ok(json!(profile))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    power_percent: f64,
    feed: f64,
    /// The long side of the pattern, in mm; the short one is half of it.
    #[serde(default = "default_long")]
    long: f64,
}

/// The pattern as the bytes of a toolpath, cut once with this power and speed.
pub fn toolpath(args: Value) -> Result<Vec<u8>, String> {
    let Cut {
        power_percent,
        feed,
        long,
    } = serde_json::from_value(args).map_err(|e| format!("bad arguments: {e}"))?;
    check_size(long)?;
    if !(power_percent > 0.0 && power_percent <= 100.0) {
        return Err(format!(
            "the power must be more than 0 and at most 100 %, it is {power_percent}"
        ));
    }
    if !(feed.is_finite() && feed > 0.0) {
        return Err(format!("the speed must be more than 0, it is {feed}"));
    }
    let paths = geom::svg::import(&calibrate::pattern_svg(long)).map_err(|e| e.to_string())?;
    let operation = cam::Operation {
        layer: PATTERN_LAYER.to_string(),
        kind: cam::Kind::Cut {
            power_percent,
            feed,
            passes: 1,
        },
    };
    let toolpath = cam::plan(&paths, &[operation]).map_err(|e| e.to_string())?;
    toolpath::to_bytes(&toolpath).map_err(|e| e.to_string())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Engraving {
    #[serde(default = "default_long")]
    long: f64,
    /// Below the top of the material, in mm: only deep enough to be seen.
    depth: f64,
    safe_z: f64,
    tool: crate::session::MillToolArgs,
}

/// The deepest engraving of the pattern, in mm: it is a mark, not a cut.
const DEEPEST_MARK: f64 = 2.0;

/// The pattern as the bytes of the toolpath of a mill, engraved with one tool along its lines.
pub fn mill_toolpath(args: Value) -> Result<Vec<u8>, String> {
    let Engraving {
        long,
        depth,
        safe_z,
        tool,
    } = serde_json::from_value(args).map_err(|e| format!("bad arguments: {e}"))?;
    check_size(long)?;
    if !(depth > 0.0 && depth <= DEEPEST_MARK) {
        return Err(format!(
            "the depth must be more than 0 and at most {DEEPEST_MARK} mm, it is {depth}"
        ));
    }
    let mut document =
        cam::document_from(&calibrate::pattern_svg(long), &[]).map_err(|e| e.to_string())?;
    for layer in document
        .layers
        .iter_mut()
        .filter(|l| l.name == PATTERN_LAYER)
    {
        layer.mill = doc::Mill {
            own: false,
            through: false,
            dogbones: false,
            climb: false,
            ramp: 0.0,
            finish: 0.0,
            cutting: None,
            enabled: true,
            operation: doc::MillOperation::Engrave,
            tool: tool.number,
            depth,
            tabs: doc::Tabs::default(),
        };
    }
    let mill = crate::session::mill_of(crate::session::MillJobArgs {
        safe_z,
        // Along a line there is no direction to choose.
        mirrored: false,
        tools: vec![tool],
    });
    let toolpath = cam::mill::plan_mill(&document, &mill).map_err(|e| e.to_string())?;
    toolpath::to_bytes(&toolpath).map_err(|e| e.to_string())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FeedTest {
    /// How far the material is fed, in mm.
    length: f64,
    /// The axis of the drawing along which the plotter feeds its material.
    along: crate::session::FeedAxisArg,
}

/// How many times the feed test runs the length there and back.
const FEED_ROUNDS: u32 = 3;

/// The test of the feed of a plotter as the bytes of a toolpath: see `cam::feed_test`.
pub fn feed_test(args: Value) -> Result<Vec<u8>, String> {
    let FeedTest { length, along } =
        serde_json::from_value(args).map_err(|e| format!("bad arguments: {e}"))?;
    if !(50.0..=5000.0).contains(&length) {
        return Err(format!(
            "the length must be from 50 to 5000 mm, it is {length}"
        ));
    }
    let toolpath = cam::feed_test(length, along.into(), FEED_ROUNDS);
    toolpath::to_bytes(&toolpath).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pattern_is_engraved_by_a_mill_with_its_tool_at_the_depth_given() {
        let tool = json!({ "number": 3, "name": "V 60", "shape": "v", "diameter": 6.0, "angle": 60.0,
                           "feed": 400.0, "plunge": 100.0, "rpm": 12000, "pass_depth": 0.5 });
        let args = json!({ "long": 100, "depth": 0.2, "safe_z": 5.0, "tool": tool });
        let toolpath = toolpath::from_bytes(&mill_toolpath(args.clone()).unwrap()).unwrap();

        assert_eq!(toolpath.ops[0], toolpath::Op::Tool(3));
        let lowest = toolpath
            .ops
            .iter()
            .filter_map(|op| match op {
                toolpath::Op::Feed { to, .. } => Some(to.z),
                _ => None,
            })
            .fold(0.0, f64::min);
        assert!((lowest + 0.2).abs() < 1e-9, "{lowest}");
        let mut deep = args;
        deep["depth"] = json!(5.0);
        assert!(mill_toolpath(deep).unwrap_err().contains("depth"));
    }

    #[test]
    fn the_feed_test_is_the_job_of_the_core_and_refuses_a_length_that_cannot_be() {
        let bytes = feed_test(json!({ "length": 500, "along": "y" })).unwrap();
        assert_eq!(
            toolpath::from_bytes(&bytes).unwrap(),
            cam::feed_test(500.0, cam::Axis::Y, FEED_ROUNDS)
        );
        assert!(feed_test(json!({ "length": 10, "along": "x" })).is_err());
        assert!(feed_test(json!({ "length": 500, "along": "z" })).is_err());
    }

    #[test]
    fn the_pattern_is_a_job_of_the_size_that_the_user_is_asked_to_measure() {
        let bytes = toolpath(json!({ "power_percent": 10, "feed": 600 })).unwrap();
        let toolpath = toolpath::from_bytes(&bytes).unwrap();
        let lines = post::gcode(&toolpath, &post::Profile::default()).unwrap();

        // Every coordinate of the G-code, which is in mm from the origin.
        let mut x = Vec::new();
        let mut y = Vec::new();
        for word in lines.iter().flat_map(|line| line.split_whitespace()) {
            match word.split_at(1) {
                ("X", value) => x.push(value.parse::<f64>().unwrap()),
                ("Y", value) => y.push(value.parse::<f64>().unwrap()),
                _ => {}
            }
        }
        let range = |v: &[f64]| {
            (
                v.iter().copied().fold(f64::MAX, f64::min),
                v.iter().copied().fold(f64::MIN, f64::max),
            )
        };
        assert_eq!(range(&x), (0.0, LONG));
        // The bottom-left corner of the pattern is at the origin, and y of SVG grows down.
        assert_eq!(range(&y), (-SHORT, 0.0));
        // One pass at the power that was asked for: a toolpath has 256 steps of power, so 10 % is
        // step 26, which is S102 of S1000.
        assert!(lines.iter().any(|line| line.contains("S102")), "{lines:?}");
        assert!(lines.iter().any(|line| line.contains("F600")), "{lines:?}");
    }

    #[test]
    fn a_larger_pattern_is_the_same_pattern_and_its_measures_give_the_same_scale() {
        let bytes = toolpath(json!({ "power_percent": 10, "feed": 600, "long": 400 })).unwrap();
        let lines = post::gcode(
            &toolpath::from_bytes(&bytes).unwrap(),
            &post::Profile::default(),
        )
        .unwrap();
        // The rectangle is 400 by 200 mm, and the letter F in it is four times as large too.
        for line in ["G1 X400", "G1 Y-200", "G1 X100", "G0 X84 Y-124"] {
            assert!(lines.iter().any(|l| l == line), "{line}: {lines:?}");
        }

        let seen = json!({ "swapped": false, "mirrored_x": false, "mirrored_y": false });
        let large = solve(
            json!({ "profile": {}, "seen": seen, "long": 396.0, "short": 201.0, "drawn": 400.0 }),
        );
        let usual = solve(json!({ "profile": {}, "seen": seen, "long": 99.0, "short": 50.25 }));
        assert_eq!(large, usual);
        assert_eq!(large.unwrap()["scale_x"], 1.0101);

        for long in [49.0, 2001.0, -100.0] {
            assert!(toolpath(json!({ "power_percent": 10, "feed": 600, "long": long })).is_err());
            assert!(solve(json!({ "profile": {}, "seen": seen, "long": 99.0, "short": 50.0, "drawn": long })).is_err());
        }
    }

    #[test]
    fn a_power_or_a_speed_that_cannot_be_cut_is_refused() {
        for (power, feed) in [
            (0.0, 600.0),
            (101.0, 600.0),
            (-5.0, 600.0),
            (10.0, 0.0),
            (10.0, -1.0),
        ] {
            assert!(
                toolpath(json!({ "power_percent": power, "feed": feed })).is_err(),
                "{power} {feed}"
            );
        }
        assert!(toolpath(json!({ "power_percent": 10 })).is_err());
    }

    #[test]
    fn the_ui_gets_the_pattern_and_eight_pictures_of_it() {
        let pattern = pattern();

        assert_eq!(pattern["long"], 100.0);
        assert_eq!(pattern["short"], 50.0);
        assert!(pattern["path"].as_str().unwrap().starts_with("M 0 -50"));
        let pictures = pattern["pictures"].as_array().unwrap();
        assert_eq!(pictures.len(), 8);
        assert_eq!(
            pictures[0],
            json!({ "seen": { "swapped": false, "mirrored_x": false, "mirrored_y": false }, "matrix": [1, 0, 0, 1] })
        );
    }

    #[test]
    fn an_upside_down_pattern_gives_a_profile_with_y_inverted() {
        let profile = solve(json!({
            "profile": { "power_max": 255 },
            "seen": { "swapped": false, "mirrored_x": false, "mirrored_y": true },
            "long": 100.0, "short": 50.0,
        }))
        .unwrap();

        assert_eq!(
            profile,
            json!({ "swap_xy": false, "invert_x": false, "invert_y": true, "scale_x": 1.0, "scale_y": 1.0, "power_max": 255 })
        );
    }

    #[test]
    fn a_measure_that_is_no_length_is_an_error_that_names_the_side() {
        let error = solve(json!({
            "profile": {},
            "seen": { "swapped": false, "mirrored_x": false, "mirrored_y": false },
            "long": 100.0, "short": 0.0,
        }))
        .unwrap_err();

        assert!(error.contains("short side"), "{error}");
    }
}
