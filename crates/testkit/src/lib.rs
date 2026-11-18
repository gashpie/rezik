//! Helpers for tests that compare an output with an expected file (a snapshot).
//!
//! One policy for all of them: a snapshot is never rewritten by accident. It is only rewritten
//! when `UPDATE_SNAPSHOTS` is set, never in CI, and then the test still fails once, to say what
//! it did and to make the person read the difference before committing it.

pub mod sim;

use std::fs;
use std::path::Path;

/// The comparisons of one test, made together so that every difference is shown at once.
pub struct Snapshots {
    update: bool,
    wrong: Vec<String>,
    written: Vec<String>,
}

impl Snapshots {
    /// Reads `UPDATE_SNAPSHOTS`, and refuses it in CI (`CI` is set there): the expected files are
    /// changed by a person, in a commit.
    pub fn new() -> Self {
        let update = std::env::var_os("UPDATE_SNAPSHOTS").is_some();
        if update && std::env::var_os("CI").is_some() {
            panic!(
                "UPDATE_SNAPSHOTS is not allowed in CI: the expected files are changed by a person, in a commit"
            );
        }
        Snapshots::with(update)
    }

    /// With the update decided by the caller, which is what the tests of this crate need.
    pub fn with(update: bool) -> Self {
        Snapshots {
            update,
            wrong: Vec::new(),
            written: Vec::new(),
        }
    }

    /// Compares `actual` with the text in `file`. `name` says in the message which sample it is.
    pub fn check(&mut self, name: &str, file: &Path, actual: &str) {
        let expected = fs::read_to_string(file)
            .ok()
            .map(|text| unix_endings(&text));
        if expected.as_deref() == Some(actual) {
            return;
        }
        if self.update {
            fs::write(file, actual).expect("cannot write the expected file");
            self.written.push(name.to_string());
            return;
        }
        let detail = match expected {
            Some(expected) => difference(&expected, actual),
            None => format!(
                "there is no expected file {}, the output is:\n{actual}",
                file.display()
            ),
        };
        self.wrong.push(format!("{name}: {detail}"));
    }

    /// Fails if anything differed or was rewritten. `update_command` is what to run to accept
    /// a new output.
    pub fn finish(self, update_command: &str) {
        assert!(
            self.written.is_empty(),
            "UPDATE_SNAPSHOTS rewrote the expected files of: {}. Read them (git diff) before you commit them, \
             and say why the output changed. Run the test again without UPDATE_SNAPSHOTS.",
            self.written.join(", ")
        );
        assert!(
            self.wrong.is_empty(),
            "the output is not what is expected:\n{}\nIf the new output is right: {update_command}",
            self.wrong.join("\n")
        );
    }
}

impl Default for Snapshots {
    fn default() -> Self {
        Snapshots::new()
    }
}

/// A file read on Windows may have `\r\n` where it was committed with `\n`.
pub fn unix_endings(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// What differs, for a person to read.
pub fn difference(expected: &str, actual: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own for one test.
    fn dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("testkit-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn message(result: std::thread::Result<()>) -> String {
        let reason = result.expect_err("it should have failed");
        reason
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| reason.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default()
    }

    #[test]
    fn an_output_that_is_the_expected_file_passes() {
        let dir = dir("same");
        fs::write(dir.join("a.txt"), "one\ntwo\n").unwrap();
        let mut snapshots = Snapshots::with(false);

        snapshots.check("a", &dir.join("a.txt"), "one\ntwo\n");

        snapshots.finish("cmd");
    }

    #[test]
    fn windows_line_endings_in_the_file_do_not_matter() {
        let dir = dir("crlf");
        fs::write(dir.join("a.txt"), "one\r\ntwo\r\n").unwrap();
        let mut snapshots = Snapshots::with(false);

        snapshots.check("a", &dir.join("a.txt"), "one\ntwo\n");

        snapshots.finish("cmd");
    }

    #[test]
    fn a_different_output_fails_and_says_where_and_how_to_update() {
        let dir = dir("different");
        fs::write(dir.join("a.txt"), "one\ntwo\nthree\n").unwrap();
        let mut snapshots = Snapshots::with(false);

        snapshots.check("a", &dir.join("a.txt"), "one\nTWO\nthree\n");

        let text = message(std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || snapshots.finish("the-command"),
        )));
        assert!(text.contains("a:"), "{text}");
        assert!(text.contains("line 2"), "{text}");
        assert!(text.contains("two") && text.contains("TWO"), "{text}");
        assert!(text.contains("the-command"), "{text}");
    }

    #[test]
    fn a_missing_file_fails_and_shows_the_output() {
        let dir = dir("missing");
        let mut snapshots = Snapshots::with(false);

        snapshots.check("a", &dir.join("nothing.txt"), "new output\n");

        let text = message(std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || snapshots.finish("cmd"),
        )));
        assert!(
            text.contains("no expected file") && text.contains("new output"),
            "{text}"
        );
        assert!(
            !dir.join("nothing.txt").exists(),
            "nothing may be written without an update"
        );
    }

    #[test]
    fn an_update_writes_the_file_and_still_fails_once() {
        let dir = dir("update");
        fs::write(dir.join("a.txt"), "old\n").unwrap();
        let mut snapshots = Snapshots::with(true);

        snapshots.check("a", &dir.join("a.txt"), "new\n");

        let text = message(std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || snapshots.finish("cmd"),
        )));
        assert!(text.contains("rewrote") && text.contains('a'), "{text}");
        assert_eq!(fs::read_to_string(dir.join("a.txt")).unwrap(), "new\n");
    }

    #[test]
    fn lines_that_are_the_same_but_not_the_files_are_said_so() {
        // Only the end of the last line differs.
        assert!(difference("a\nb", "a\nb\n").contains("only in the end"));
    }
}
