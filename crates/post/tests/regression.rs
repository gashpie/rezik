//! The G-code of the samples of `cam` (a drawing and its operations), as the laser gets it with
//! a profile that changes nothing. A change of the output fails the test. See
//! `crates/cam/tests/regression.rs` for what to do when a change is right.

use post::Profile;
use std::fs;
use std::path::{Path, PathBuf};
use testkit::Snapshots;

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

fn expected(sample: &Path) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/expected")
        .join(format!("{}.gcode", name(sample)))
}

/// The G-code that the code makes of a sample.
fn render(sample: &Path) -> String {
    let svg = fs::read_to_string(sample.join("input.svg")).expect("input.svg");
    let operations = fs::read_to_string(sample.join("operations.json")).expect("operations.json");
    let operations: Vec<cam::Operation> =
        serde_json::from_str(&operations).expect("operations.json");
    let paths = geom::svg::import(&svg).expect("the drawing cannot be read");
    let toolpath = cam::plan(&paths, &operations).expect("the operations do not fit the drawing");
    let lines = post::gcode(&toolpath, &Profile::default())
        .expect("the toolpath is not G-code for a laser");
    lines.join("\n") + "\n"
}

#[test]
fn every_sample_gives_the_gcode_that_is_expected() {
    let mut snapshots = Snapshots::new();
    for sample in samples() {
        snapshots.check(&name(&sample), &expected(&sample), &render(&sample));
    }
    snapshots.finish("UPDATE_SNAPSHOTS=1 cargo test -p post --test regression");
}

#[test]
fn there_is_no_expected_file_without_a_sample() {
    let names: Vec<String> = samples().iter().map(|sample| name(sample)).collect();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/expected");

    for entry in fs::read_dir(dir).unwrap() {
        let file = entry.unwrap().file_name().to_string_lossy().into_owned();
        let stem = file.trim_end_matches(".gcode").to_string();
        assert!(names.contains(&stem), "{file} has no sample");
    }
    assert!(names.len() >= 5, "only {} samples", names.len());
}
