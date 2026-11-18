//! Regression tests of the toolpath: every directory of `samples/` holds a drawing
//! (`input.svg`), the operations of its layers (`operations.json`) and the toolpath that
//! they must give, as text (`expected.txt`). A change of the output fails the test.
//!
//! Do not make `expected.txt` pass by rewriting it: look at the difference and decide whether
//! the new output is right. Only then, `UPDATE_SNAPSHOTS=1 cargo test -p cam --test regression`
//! writes the new files (never in CI), and the test fails once more to say what it did.

use std::fs;
use std::path::{Path, PathBuf};

const FILES: [&str; 3] = ["input.svg", "operations.json", "expected.txt"];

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

/// A file read on Windows may have `\r\n` where it was committed with `\n`.
fn unix_endings(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// What differs, for a person to read.
fn difference(expected: &str, actual: &str) -> String {
    let (e, a): (Vec<&str>, Vec<&str>) = (expected.lines().collect(), actual.lines().collect());
    if e == a {
        return "the lines are the same, so the files differ only in the end of the last line\n"
            .to_string();
    }
    let first = (0..e.len().max(a.len()))
        .find(|&i| e.get(i) != a.get(i))
        .unwrap_or(0);
    let mut text = format!(
        "expected {} lines, got {}; the first difference is on line {}:\n",
        e.len(),
        a.len(),
        first + 1
    );
    for i in first.saturating_sub(1)..(first + 4).min(e.len().max(a.len())) {
        let mark = if e.get(i) == a.get(i) { " " } else { "!" };
        text.push_str(&format!(
            "  {mark} {:>3}  expected {:<60} got {}\n",
            i + 1,
            e.get(i).unwrap_or(&"(nothing)"),
            a.get(i).unwrap_or(&"(nothing)")
        ));
    }
    text
}

#[test]
fn every_sample_gives_the_toolpath_that_is_expected() {
    let update = std::env::var_os("UPDATE_SNAPSHOTS").is_some();
    if update && std::env::var_os("CI").is_some() {
        panic!(
            "UPDATE_SNAPSHOTS is not allowed in CI: the expected files are changed by a person, in a commit"
        );
    }

    let mut wrong = Vec::new();
    let mut written = Vec::new();
    for sample in samples() {
        let actual = render(&sample);
        let file = sample.join("expected.txt");
        let expected = fs::read_to_string(&file)
            .ok()
            .map(|text| unix_endings(&text));
        if expected.as_deref() == Some(actual.as_str()) {
            continue;
        }
        if update {
            fs::write(&file, &actual).unwrap();
            written.push(name(&sample));
        } else {
            let detail = match expected {
                Some(expected) => difference(&expected, &actual),
                None => format!("there is no expected.txt, the output is:\n{actual}"),
            };
            wrong.push(format!("{}: {detail}", name(&sample)));
        }
    }

    assert!(
        written.is_empty(),
        "UPDATE_SNAPSHOTS rewrote the expected files of: {}. Read them (git diff) before you commit them, \
         and say why the output changed. Run the test again without UPDATE_SNAPSHOTS.",
        written.join(", ")
    );
    assert!(
        wrong.is_empty(),
        "the toolpath is not what is expected:\n{}\nIf the new output is right: UPDATE_SNAPSHOTS=1 cargo test -p cam --test regression",
        wrong.join("\n")
    );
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

#[test]
fn a_file_with_windows_line_endings_is_the_same_file() {
    assert_eq!(unix_endings("a\r\nb\r\n"), "a\nb\n");
    assert_eq!(unix_endings("a\nb\n"), "a\nb\n");
}
