//! HPGL for the plotter: what it is made of, and the samples of `cam` as the plotter gets them
//! with a profile that changes nothing. A change of the output fails the test. See
//! `crates/cam/tests/regression.rs` for what to do when a change is right.

use post::{Error, Profile, hpgl, hpgl_outline};
use std::fs;
use std::path::{Path, PathBuf};
use testkit::Snapshots;
use toolpath::{Op, Point, RasterLine, Toolpath};

fn point(x: f64, y: f64) -> Point {
    Point { x, y, z: 0.0 }
}

fn cut(x: f64, y: f64) -> Op {
    Op::Feed {
        to: point(x, y),
        power: 255,
        feed: 600.0,
    }
}

/// A rectangle of 30 × 10 mm, 5 mm right of the origin and 2 mm below it.
fn rectangle() -> Toolpath {
    Toolpath {
        ops: vec![
            Op::Rapid(point(5.0, 2.0)),
            cut(35.0, 2.0),
            cut(35.0, 12.0),
            cut(5.0, 12.0),
            cut(5.0, 2.0),
        ],
    }
}

#[test]
fn a_job_is_in_and_one_command_for_every_move_in_units_of_a_fortieth_of_a_millimetre() {
    let lines = hpgl(&rectangle(), &Profile::default()).unwrap();

    assert_eq!(
        lines,
        [
            "IN;",
            "PU200,80;",
            "PD1400,80;",
            "PD1400,480;",
            "PD200,480;",
            "PD200,80;",
            // The tool is lifted where the job ends.
            "PU200,80;",
        ]
    );
}

#[test]
fn the_profile_swaps_and_scales_as_the_plotter_of_the_maintainer_needs() {
    let profile = Profile {
        swap_xy: true,
        scale_x: 0.5,
        scale_y: 2.0,
        ..Profile::default()
    };

    let lines = hpgl(&rectangle(), &profile).unwrap();

    // x of the plotter is y of the drawing, at half the size; y is x, doubled.
    assert_eq!(lines[1], "PU40,400;");
    assert_eq!(lines[2], "PD40,2800;");
    assert_eq!(lines[3], "PD240,2800;");
}

#[test]
fn an_inverted_axis_is_mirrored_within_the_job_and_nothing_lies_below_the_origin() {
    let profile = Profile {
        invert_x: true,
        ..Profile::default()
    };

    let lines = hpgl(&rectangle(), &profile).unwrap();

    // x went from 5 to 35 mm; mirrored it would be -35 to -5, so the job is moved by 35 mm.
    assert_eq!(
        lines,
        [
            "IN;",
            "PU1200,80;",
            "PD0,80;",
            "PD0,480;",
            "PD1200,480;",
            "PD1200,80;",
            "PU1200,80;",
        ]
    );
    assert!(lines.iter().all(|line| !line.contains('-')));
}

#[test]
fn a_move_with_no_power_is_made_with_the_tool_up_and_a_repeated_move_is_left_out() {
    let toolpath = Toolpath {
        ops: vec![
            Op::Rapid(point(1.0, 1.0)),
            Op::Rapid(point(1.0, 1.0)),
            Op::Feed {
                to: point(2.0, 1.0),
                power: 0,
                feed: 600.0,
            },
            cut(3.0, 1.0),
        ],
    };

    assert_eq!(
        hpgl(&toolpath, &Profile::default()).unwrap(),
        ["IN;", "PU40,40;", "PU80,40;", "PD120,40;", "PU120,40;"]
    );
}

#[test]
fn a_plotter_refuses_an_engraving_a_tool_change_and_a_move_off_the_plane() {
    let raster = Toolpath {
        ops: vec![Op::Raster(RasterLine {
            start: point(0.0, 0.0),
            end: point(1.0, 0.0),
            step: 0.1,
            feed: 600.0,
            power: vec![255; 10],
        })],
    };
    let tool = Toolpath {
        ops: vec![Op::Tool(2)],
    };
    let deep = Toolpath {
        ops: vec![Op::Rapid(Point {
            x: 0.0,
            y: 0.0,
            z: -1.0,
        })],
    };

    assert!(matches!(
        hpgl(&raster, &Profile::default()),
        Err(Error::Unsupported(_))
    ));
    assert!(matches!(
        hpgl(&tool, &Profile::default()),
        Err(Error::Unsupported(_))
    ));
    assert!(matches!(
        hpgl(&deep, &Profile::default()),
        Err(Error::NotFlat { op: 0 })
    ));
    assert!(hpgl_outline(&raster, &Profile::default()).is_err());
}

#[test]
fn the_outline_goes_around_what_is_cut_with_the_tool_up_and_ends_where_it_began() {
    let lines = hpgl_outline(&rectangle(), &Profile::default())
        .unwrap()
        .unwrap();

    assert_eq!(
        lines,
        [
            "IN;",
            "PU200,80;",
            "PU1400,80;",
            "PU1400,480;",
            "PU200,480;",
            "PU200,80;",
        ]
    );

    // The same place as the job when the job is moved for an inverted axis.
    let profile = Profile {
        invert_x: true,
        ..Profile::default()
    };
    let lines = hpgl_outline(&rectangle(), &profile).unwrap().unwrap();
    assert_eq!(lines[1], "PU0,80;");
    assert_eq!(lines[2], "PU1200,80;");

    let nothing = Toolpath {
        ops: vec![Op::Rapid(point(5.0, 5.0))],
    };
    assert_eq!(hpgl_outline(&nothing, &Profile::default()).unwrap(), None);
}

#[test]
fn the_feed_test_is_a_job_that_the_plotter_takes() {
    let lines = hpgl(&cam::feed_test(500.0, cam::Axis::X, 2), &Profile::default()).unwrap();

    assert_eq!(
        lines,
        [
            "IN;",
            "PU0,0;",
            "PD0,400;",
            "PU20000,0;",
            "PD20000,400;",
            "PU0,480;",
            "PD0,880;",
            "PU20000,0;",
            "PU0,960;",
            "PD0,1360;",
            "PU0,1360;",
        ]
    );
}

/// The drawings that the check of milestone 6 uses on the real plotter are drawings that the
/// program reads, of the size that the checklist says.
#[test]
fn the_drawings_of_the_plotter_check_can_be_read_and_have_their_size() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/acceptance/samples");
    for (file, paths, width, height) in [
        ("shapes-apart.svg", 5, 100.0, 60.0),
        ("long-1000.svg", 20, 95.0, 990.0),
    ] {
        let svg = fs::read_to_string(dir.join(file)).unwrap();
        let read = geom::svg::import(&svg).unwrap();
        assert_eq!(read.len(), paths, "{file}");
        let points: Vec<[f64; 2]> = read.iter().flat_map(|p| p.points.clone()).collect();
        let span = |k: usize| {
            let values = points.iter().map(|p| p[k]);
            values.clone().fold(f64::MIN, f64::max) - values.fold(f64::MAX, f64::min)
        };
        assert!((span(0) - width).abs() < 0.1, "{file}: {} wide", span(0));
        assert!((span(1) - height).abs() < 0.1, "{file}: {} high", span(1));
    }
}

fn samples() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../cam/tests/samples");
    let mut samples: Vec<PathBuf> = fs::read_dir(dir)
        .expect("the samples of cam")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .collect();
    samples.sort();
    samples
}

fn name(sample: &Path) -> String {
    sample.file_name().unwrap().to_string_lossy().into_owned()
}

#[test]
fn every_sample_gives_the_hpgl_that_is_expected() {
    let expected = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/expected-hpgl");
    let mut snapshots = Snapshots::new();
    for sample in samples() {
        let svg = fs::read_to_string(sample.join("input.svg")).expect("input.svg");
        let operations =
            fs::read_to_string(sample.join("operations.json")).expect("operations.json");
        let operations: Vec<cam::Operation> =
            serde_json::from_str(&operations).expect("operations.json");
        let paths = geom::svg::import(&svg).expect("the drawing cannot be read");
        let toolpath = cam::plan(&paths, &operations).expect("the operations fit the drawing");
        let lines = hpgl(&toolpath, &Profile::default()).expect("the toolpath is HPGL");
        let file = expected.join(format!("{}.hpgl", name(&sample)));
        snapshots.check(&name(&sample), &file, &(lines.join("\n") + "\n"));
    }
    snapshots.finish("UPDATE_SNAPSHOTS=1 cargo test -p post --test hpgl");
}

/// The window puts the material of such a plotter to the left of the origin and above it (`startCorner`).
#[test]
fn a_job_on_the_material_of_the_starting_corner_keeps_its_distance_from_it() {
    let profile = Profile {
        swap_xy: true,
        invert_x: true,
        invert_y: true,
        ..Profile::default()
    };
    let job = Toolpath {
        ops: vec![Op::Rapid(point(-5.0, -7.0)), cut(-105.0, -7.0)],
    };

    // 7 mm along the feed and 5 mm across it, then 100 mm further across.
    assert_eq!(
        hpgl(&job, &profile).unwrap(),
        ["IN;", "PU280,200;", "PD280,4200;", "PU280,4200;"]
    );
}
