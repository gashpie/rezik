//! A job laid on a printed sheet; that the cut meets the print is tried on the fake plotter in `crates/server/tests/plotter.rs`.

use cam::sheet::{Sheet, lay};
use toolpath::{Op, Point, Toolpath};

const MARKS: [[f64; 2]; 4] = [[0.0, 0.0], [100.0, 0.0], [0.0, 50.0], [100.0, 50.0]];

fn job(x: f64) -> Toolpath {
    let to = Point { x, y: 10.0, z: 0.0 };
    Toolpath {
        ops: vec![Op::Rapid(to)],
    }
}

fn why(x: f64, found: [[f64; 2]; 4]) -> String {
    let sheet = Sheet {
        marks: MARKS,
        found,
    };
    lay(job(x), &sheet).unwrap_err().to_string()
}

#[test]
fn a_sheet_that_lies_as_it_was_drawn_leaves_the_job_and_says_where_the_origin_is() {
    let found = MARKS.map(|[x, y]| [x + 3.0, y + 2.0]);
    let laid = lay(
        job(20.0),
        &Sheet {
            marks: MARKS,
            found,
        },
    )
    .unwrap();
    let origin = Point {
        x: -3.0,
        y: -2.0,
        z: 0.0,
    };
    assert_eq!(laid.ops, [Op::Origin(origin), job(20.0).ops[0].clone()]);
}

#[test]
fn a_mark_that_was_missed_and_a_job_past_the_marks_are_refused() {
    let mut missed = MARKS;
    missed[3] = [100.0, 56.0];
    assert!(why(20.0, missed).contains("find them again"));
    // All at one place, mirrored, no number.
    assert!(why(20.0, [[5.0, 5.0]; 4]).contains("find them again"));
    let mirrored = [MARKS[1], MARKS[0], MARKS[3], MARKS[2]];
    assert!(why(20.0, mirrored).contains("find them again"));
    assert!(why(20.0, [[f64::NAN; 2]; 4]).contains("no marks"));
    assert!(why(101.0, MARKS).contains("larger margin"));
}
