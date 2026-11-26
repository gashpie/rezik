//! Regression tests of the toolpath: every directory of `samples/` holds a drawing
//! (`input.svg`), the operations of its layers (`operations.json`) and the toolpath that
//! they must give, as text (`expected.txt`). A change of the output fails the test.
//!
//! Do not make `expected.txt` pass by rewriting it: look at the difference and decide whether
//! the new output is right. Only then, `UPDATE_SNAPSHOTS=1 cargo test -p cam --test regression`
//! writes the new files (never in CI), and the test fails once more to say what it did.

use std::fs;
use std::path::{Path, PathBuf};
use testkit::Snapshots;

const FILES: [&str; 4] = [
    "input.svg",
    "operations.json",
    "expected.txt",
    "project.vojeto",
];

fn samples() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/samples");
    let mut samples: Vec<PathBuf> = fs::read_dir(dir)
        .expect("tests/samples")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .collect();
    samples.sort();
    samples
}

fn name(sample: &Path) -> String {
    sample.file_name().unwrap().to_string_lossy().into_owned()
}

/// The toolpath that the code makes of a sample, as text.
fn render(sample: &Path) -> String {
    let svg = fs::read_to_string(sample.join("input.svg")).expect("input.svg");
    let operations = fs::read_to_string(sample.join("operations.json")).expect("operations.json");
    let operations: Vec<cam::Operation> =
        serde_json::from_str(&operations).expect("operations.json is not valid");
    let paths = geom::svg::import(&svg).expect("the drawing cannot be read");
    toolpath::to_text(
        &cam::plan(&paths, &operations).expect("the operations do not fit the drawing"),
    )
}

#[test]
fn every_sample_gives_the_toolpath_that_is_expected() {
    let mut snapshots = Snapshots::new();
    for sample in samples() {
        snapshots.check(
            &name(&sample),
            &sample.join("expected.txt"),
            &render(&sample),
        );
    }
    snapshots.finish("UPDATE_SNAPSHOTS=1 cargo test -p cam --test regression");
}

#[test]
fn there_are_samples_and_each_has_all_its_files() {
    let samples = samples();

    assert!(samples.len() >= 5, "only {} samples", samples.len());
    for sample in samples {
        for file in FILES {
            assert!(
                sample.join(file).is_file(),
                "{} has no {file}",
                name(&sample)
            );
        }
    }
}
