//! A job of a plotter laid on a sheet that was printed: the printer stretches a drawing a little and the sheet lies crooked,
//! so the job is turned, stretched and skewed as the marks on the sheet are.

use crate::PlanError;
use toolpath::{Op, Point, Toolpath};

/// The marks around a drawing, always as: left and right at the smaller y, left and right at the larger y.
type Marks = [[f64; 2]; 4];

#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    /// Where the marks are in the drawing: the corners of a rectangle.
    pub marks: Marks,
    /// Where the head found them on the sheet, in mm from the origin of the plotter, turned as the drawing is.
    pub found: Marks,
}

/// The most that the found marks may differ from a stretched and skewed rectangle, in mm: more is a mark that was missed.
const MOST_OFF: f64 = 1.0;
/// The most that a printer stretches, and that a sheet is skewed, as a part of the length.
const MOST_STRETCH: f64 = 0.1;

fn combined(marks: &Marks, signs: [f64; 4]) -> [f64; 2] {
    [0, 1].map(|k| (0..4).map(|n| marks[n][k] * signs[n]).sum::<f64>() / 4.0)
}

/// Turns a job into the one for the sheet, with the place of the origin of the plotter before it.
///
/// Algorithm: the middle of the rectangle and the halves of its sides go to those of the marks that were found, each the mean of
/// all four, which is the closest fit of the marks. What does not fit is the same at every mark: how far the fourth one is
/// from where the other three say, divided by four.
pub fn lay(toolpath: Toolpath, sheet: &Sheet) -> Result<Toolpath, PlanError> {
    let bad = |why: &str| Err(PlanError::BadSheet(why.to_string()));
    const MIDDLE: [f64; 4] = [1.0; 4];
    const ALONG_X: [f64; 4] = [-1.0, 1.0, -1.0, 1.0];
    const ALONG_Y: [f64; 4] = [-1.0, -1.0, 1.0, 1.0];
    const OFF: [f64; 4] = [1.0, -1.0, -1.0, 1.0];
    let [from, to] = [&sheet.marks, &sheet.found].map(|m| combined(m, MIDDLE));
    let half = [
        combined(&sheet.marks, ALONG_X)[0],
        combined(&sheet.marks, ALONG_Y)[1],
    ];
    // Also what is no number is not above 0.
    let sound = sheet.marks.iter().chain(&sheet.found).flatten();
    if !sound.clone().all(|v| v.is_finite()) || !half.iter().all(|&h| h > 0.0) {
        return bad("there are no marks");
    }
    let x = combined(&sheet.found, ALONG_X).map(|v| v / half[0]);
    let y = combined(&sheet.found, ALONG_Y).map(|v| v / half[1]);
    let off = combined(&sheet.found, OFF);
    let stretched = |v: [f64; 2]| (v[0].hypot(v[1]) - 1.0).abs() > MOST_STRETCH;
    let upright = x[0] * y[1] - x[1] * y[0] > 0.0;
    if stretched(x)
        || stretched(y)
        || !upright
        || (x[0] * y[0] + x[1] * y[1]).abs() > MOST_STRETCH
        || off[0].hypot(off[1]) > MOST_OFF
    {
        return bad(
            "the marks were not found where they can be on a printed sheet: find them again",
        );
    }
    let origin = [from[0] - to[0], from[1] - to[1]];
    let inside = |p: &Point| {
        (p.x - from[0]).abs() <= half[0] + 1e-6 && (p.y - from[1]).abs() <= half[1] + 1e-6
    };
    let place = |p: &Point| Point {
        x: from[0] + x[0] * (p.x - from[0]) + y[0] * (p.y - from[1]),
        y: from[1] + x[1] * (p.x - from[0]) + y[1] * (p.y - from[1]),
        z: p.z,
    };
    let mut ops = vec![Op::Origin(Point {
        x: origin[0],
        y: origin[1],
        z: 0.0,
    })];
    for op in toolpath.ops {
        ops.push(match op {
            Op::Rapid(p) | Op::Feed { to: p, .. } if !inside(&p) => {
                return bad("the job reaches past the marks: they need a larger margin");
            }
            Op::Rapid(p) => Op::Rapid(place(&p)),
            Op::Feed { to, power, feed } => Op::Feed {
                to: place(&to),
                power,
                feed,
            },
            // A plotter has nothing else, and its postprocessor says so.
            other => other,
        });
    }
    Ok(Toolpath { ops })
}
