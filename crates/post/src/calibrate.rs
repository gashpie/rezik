//! The profile of a machine from what a test cut looks like on its table.
//!
//! The test pattern is cut with the profile that the machine has. The user says how it lies on
//! the table next to how it is on the screen, and what its two sides measure; from that comes the
//! profile with which the table shows what the screen shows, at the right size.

use crate::Profile;
use serde::{Deserialize, Serialize};
use std::fmt;

/// The test pattern, as the `d` of an SVG path in mm: a rectangle of [`LONG`] by [`SHORT`] with its
/// bottom-left corner at the origin (y grows down in SVG, so the rectangle is at negative y), and
/// a letter F in it, which is not symmetric, so that every way of lying is told apart.
pub const PATTERN_PATH: &str = "M 0 -50 H 100 V 0 H 0 Z M 10 -20 V -40 H 25 M 10 -31 H 21";

/// The pattern as a drawing, on the layer [`PATTERN_LAYER`], with its long side `long` mm and
/// its short side half of that: the same pattern, made larger or smaller as a whole. A larger
/// pattern shows a small error of the scale that a ruler cannot see on 100 mm.
pub fn pattern_svg(long: f64) -> String {
    let short = long * SHORT / LONG;
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{long}mm" height="{short}mm" viewBox="0 0 {LONG} {SHORT}"><g id="{PATTERN_LAYER}"><path d="{PATTERN_PATH}" fill="none" stroke="black"/></g></svg>"#
    )
}
/// The layer of the pattern in [`pattern_svg`].
pub const PATTERN_LAYER: &str = "pattern";
/// The sides of the rectangle of the pattern as [`PATTERN_PATH`] has it, in mm. They differ, so that the user can tell
/// which side is which whichever way the pattern lies.
pub const LONG: f64 = 100.0;
pub const SHORT: f64 = 50.0;

/// A measured side may differ from the drawn one by this factor at most, in both directions.
/// More is a slip of the finger or the wrong side, and not a calibration.
const MOST: f64 = 2.0;

/// How the pattern lies on the table, as the user sees it standing at the machine: x to the
/// right, y towards the user, as on the screen. It is made of the screen like a profile makes
/// the machine of the drawing: `(a, b)` is `(y, x)` if `swapped`, else `(x, y)`, and the table
/// shows `(±a, ±b)`. All `false` is the pattern as on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub struct Seen {
    pub swapped: bool,
    pub mirrored_x: bool,
    pub mirrored_y: bool,
}

#[derive(Debug, PartialEq)]
pub enum Error {
    /// A side that is not a length, or that is too far from the drawn one. It is its name.
    Measure(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Measure(side) => write!(
                f,
                "the {side} side is not a length between half and twice of what was drawn"
            ),
        }
    }
}

impl std::error::Error for Error {}

/// A turn or a mirror of the plane as a matrix: the rows are the output x and y.
type Matrix = [[i8; 2]; 2];

fn matrix(swap: bool, invert_x: bool, invert_y: bool) -> Matrix {
    let x = if invert_x { -1 } else { 1 };
    let y = if invert_y { -1 } else { 1 };
    if swap {
        [[0, x], [y, 0]]
    } else {
        [[x, 0], [0, y]]
    }
}

fn times(a: Matrix, b: Matrix) -> Matrix {
    let cell = |r: usize, c: usize| a[r][0] * b[0][c] + a[r][1] * b[1][c];
    [[cell(0, 0), cell(0, 1)], [cell(1, 0), cell(1, 1)]]
}

/// These matrices undo themselves when their rows and columns change places.
fn inverse(m: Matrix) -> Matrix {
    [[m[0][0], m[1][0]], [m[0][1], m[1][1]]]
}

/// The eight ways in which the pattern can lie, each with the matrix `[a, b, c, d]` that draws
/// it: a point `(x, y)` of the screen is at `(a x + b y, c x + d y)`. The first is "as on the screen".
pub fn pictures() -> Vec<(Seen, [i8; 4])> {
    let mut all = Vec::new();
    for swapped in [false, true] {
        for mirrored_y in [false, true] {
            for mirrored_x in [false, true] {
                let seen = Seen {
                    swapped,
                    mirrored_x,
                    mirrored_y,
                };
                let m = matrix(swapped, mirrored_x, mirrored_y);
                all.push((seen, [m[0][0], m[0][1], m[1][0], m[1][1]]));
            }
        }
    }
    all
}

/// The profile that makes the table show the screen, from a pattern that was cut with `current`,
/// lies as `seen`, and whose rectangle measures `long` by `short` mm. The measures are those of a
/// pattern of [`LONG`] by [`SHORT`]; for one of another size, scale them first.
pub fn calibrate(current: &Profile, seen: Seen, long: f64, short: f64) -> Result<Profile, Error> {
    let factor = |side: &'static str, drawn: f64, measured: f64| {
        let factor = drawn / measured;
        if measured.is_finite() && measured > 0.0 && (1.0 / MOST..=MOST).contains(&factor) {
            Ok(factor)
        } else {
            Err(Error::Measure(side))
        }
    };
    // The long side lies along x of the drawing and the short one along y.
    let along_x = factor("long", LONG, long)?;
    let along_y = factor("short", SHORT, short)?;

    // What the machine does to its own coordinates is `seen` after the profile undone, and the new
    // profile undoes that: profile · seen⁻¹.
    let now = matrix(current.swap_xy, current.invert_x, current.invert_y);
    let new = times(
        now,
        inverse(matrix(seen.swapped, seen.mirrored_x, seen.mirrored_y)),
    );

    // A scale belongs to an axis of the machine, and the pattern was cut with the old directions:
    // with the axes swapped, x of the drawing was cut by the y axis of the machine.
    let (for_x, for_y) = if current.swap_xy {
        (along_y, along_x)
    } else {
        (along_x, along_y)
    };
    let neat = |scale: f64| (scale * 10_000.0).round() / 10_000.0;
    Ok(Profile {
        swap_xy: new[0][0] == 0,
        invert_x: new[0][0] + new[0][1] < 0,
        invert_y: new[1][0] + new[1][1] < 0,
        scale_x: neat(current.scale_x * for_x),
        scale_y: neat(current.scale_y * for_y),
        power_max: current.power_max,
    })
}
