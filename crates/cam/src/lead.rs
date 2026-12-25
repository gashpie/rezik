//! Where the beam begins a closed cut: beside it, in the waste, so that the mark of the start is not on the part.

use crate::mill::{distance, nearest, rotated};
use crate::order::{bounds, inside};
use geom::Path;

/// The curves of all that is cut, which no lead-in may come near.
pub(crate) struct Kept {
    outlines: Vec<([f64; 4], Path)>,
}

/// The most places on a way where a start is tried.
const TRIES: usize = 64;

impl Kept {
    pub(crate) fn new(outlines: Vec<Path>) -> Self {
        let outlines = outlines.into_iter().map(|path| (bounds(&path), path));
        Kept {
            outlines: outlines.collect(),
        }
    }

    /// Whether every point of the line is `gap` or more from all the curves.
    fn is_clear(&self, a: [f64; 2], b: [f64; 2], gap: f64) -> bool {
        let low = [a[0].min(b[0]) - gap, a[1].min(b[1]) - gap];
        let high = [a[0].max(b[0]) + gap, a[1].max(b[1]) + gap];
        self.outlines
            .iter()
            .filter(|([x0, y0, x1, y1], _)| {
                *x0 <= high[0] && *x1 >= low[0] && *y0 <= high[1] && *y1 >= low[1]
            })
            .all(|(_, path)| {
                let pieces = if path.closed {
                    path.points.len()
                } else {
                    path.points.len() - 1
                };
                (0..pieces).all(|k| {
                    let (c, d) = (path.points[k], path.points[(k + 1) % path.points.len()]);
                    !crosses(a, b, c, d)
                        && [nearest(&[c, d], a).1, nearest(&[c, d], b).1]
                            .iter()
                            .zip([a, b])
                            .chain(
                                [nearest(&[a, b], c).1, nearest(&[a, b], d).1]
                                    .iter()
                                    .zip([c, d]),
                            )
                            .all(|(on, p)| distance(*on, p) >= gap)
                })
            })
    }
}

fn crosses(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let side = |a: [f64; 2], b: [f64; 2], p: [f64; 2]| {
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
    };
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

/// The closed way from the place where a lead-in of this length fits, and where the lead-in begins. It comes
/// straight at the way from the waste, which is around the shape when `outward`.
///
/// Algorithm: the corners of the way are tried in their order, and then the middles of its pieces, so the start is
/// where it was drawn if there is room. The beam keeps half its width from all that is cut, and ends up at least
/// two thirds of the length away; a start is not on a tab placed by hand (`tabs`, each `gap` long). `None` when
/// there is no such place.
pub(crate) fn begin(
    way: &Path,
    outward: bool,
    length: f64,
    kerf: f64,
    kept: &Kept,
    (tabs, gap): (&[[f64; 2]], f64),
) -> Option<(Path, [f64; 2])> {
    let points = &way.points;
    let count = points.len();
    let area: f64 = (0..count)
        .map(|k| {
            let (a, b) = (points[k], points[(k + 1) % count]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    // Into the waste: to the right of the way when it goes counter clockwise around a part.
    let turn = if (area > 0.0) == outward { 1.0 } else { -1.0 };
    let across = |k: usize| {
        let (a, b) = (points[k % count], points[(k + 1) % count]);
        let length = distance(a, b);
        [
            turn * (b[1] - a[1]) / length,
            -turn * (b[0] - a[0]) / length,
        ]
    };
    let step = count.div_ceil(TRIES);
    let corners = (0..count).step_by(step).map(|k| {
        let (before, after) = (across(k + count - 1), across(k));
        ((k, points[k]), [before[0] + after[0], before[1] + after[1]])
    });
    let middles = (0..count).step_by(step).map(|k| {
        let (a, b) = (points[k], points[(k + 1) % count]);
        ((k, [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]), across(k))
    });
    corners.chain(middles).find_map(|((k, at), to)| {
        let far = to[0].hypot(to[1]);
        // The way turns right back here, or a point is there twice.
        if far.is_nan() || far < 0.1 {
            return None;
        }
        let along = |by: f64| [at[0] + to[0] / far * by, at[1] + to[1] / far * by];
        let from = along(length);
        let fits = tabs.iter().all(|&tab| distance(tab, at) > gap)
            && inside(points, from) != outward
            && kept.is_clear(along(length * 0.05), from, kerf / 2.0)
            && kept.is_clear(from, from, kerf / 2.0 + length * 0.66);
        let start = || Path {
            points: rotated(points, (k, at)),
            ..way.clone()
        };
        fits.then(|| (start(), from))
    })
}
