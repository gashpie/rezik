//! The play of the axes of a plotter.
//!
//! An axis with play does not move at once when it turns back: the motor first turns through the
//! play, and only then the head moves. So everything after a turn back lies short by the play,
//! and a drag knife, whose blade turns in a small arc at a corner, cuts that corner round. The
//! play is taken up by moving that much further after every turn back.

use toolpath::{Op, Point, Toolpath};

/// The play along x and y of the drawing, in mm.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Play {
    pub x: f64,
    pub y: f64,
}

/// A move along an axis shorter than this does not turn it back.
const STILL: f64 = 1e-6;

/// The toolpath with the play of the axes taken up.
///
/// Algorithm: for each axis the direction of its last move is kept. While an axis last moved
/// towards smaller numbers, every point is moved by the play towards smaller numbers too; so the
/// move that turns the axis back goes the play further, and the moves after it are where they
/// should be once the play is taken. Before the job the axes are taken to have moved towards
/// larger numbers. Ops that are not moves stay as they are.
pub fn take_up(toolpath: &Toolpath, play: &Play) -> Toolpath {
    let mut last: Option<Point> = None;
    let mut back = [false, false];
    let mut moved = |to: &Point| {
        if let Some(from) = last {
            for (axis, step) in [to.x - from.x, to.y - from.y].into_iter().enumerate() {
                if step.abs() > STILL {
                    back[axis] = step < 0.0;
                }
            }
        }
        last = Some(*to);
        Point {
            x: to.x - if back[0] { play.x } else { 0.0 },
            y: to.y - if back[1] { play.y } else { 0.0 },
            z: to.z,
        }
    };
    let ops = toolpath
        .ops
        .iter()
        .map(|op| match op {
            Op::Rapid(to) => Op::Rapid(moved(to)),
            Op::Feed { to, power, feed } => Op::Feed {
                to: moved(to),
                power: *power,
                feed: *feed,
            },
            other => other.clone(),
        })
        .collect();
    Toolpath { ops }
}

/// How many pairs of lines the test of the play draws along each axis, and the play that one
/// pair more makes up for, in mm.
pub const TEST_PAIRS: u32 = 11;
pub const TEST_STEP: f64 = 0.05;

/// A job with a pen that shows the play of each axis, with no play taken up.
///
/// For x, a row of [`TEST_PAIRS`] pairs of upright lines, 6 mm apart. The lower line of a pair is
/// reached moving to the right, the upper one moving to the left and `k` × [`TEST_STEP`] further,
/// where `k` counts the pairs from 0. With no play the first pair is one straight line; with play
/// the pair whose extra way matches it is. For y the same in a column of lying lines, reached
/// moving down and up. The first line of each row is longer, to show where the counting begins.
pub fn test() -> Toolpath {
    const APART: f64 = 6.0;
    const RUN: f64 = 3.0;
    const HALF: f64 = 5.0;
    const LONGER: f64 = 4.0;
    // The column of y lies below the row of x.
    const COLUMN: f64 = 20.0;
    let mut ops = Vec::new();
    let point = |x: f64, y: f64| Point { x, y, z: 0.0 };
    let line = |ops: &mut Vec<Op>, run_from: Point, from: Point, to: Point| {
        ops.push(Op::Rapid(run_from));
        ops.push(Op::Rapid(from));
        ops.push(Op::Feed {
            to,
            power: 255,
            feed: 0.0,
        });
    };
    for k in 0..TEST_PAIRS {
        let at = k as f64 * APART;
        let extra = k as f64 * TEST_STEP;
        let start = if k == 0 { -LONGER } else { 0.0 };
        // Across x: reached moving right, then moving left.
        line(
            &mut ops,
            point(at - RUN, start),
            point(at, start),
            point(at, HALF),
        );
        let x = at - extra;
        line(
            &mut ops,
            point(at + RUN, HALF),
            point(x, HALF),
            point(x, 2.0 * HALF),
        );
    }
    for k in 0..TEST_PAIRS {
        let at = COLUMN + k as f64 * APART;
        let extra = k as f64 * TEST_STEP;
        let start = if k == 0 { -LONGER } else { 0.0 };
        // Across y: reached moving to larger y, then to smaller y.
        line(
            &mut ops,
            point(start, at - RUN),
            point(start, at),
            point(HALF, at),
        );
        let y = at - extra;
        line(
            &mut ops,
            point(HALF, at + RUN),
            point(HALF, y),
            point(2.0 * HALF, y),
        );
    }
    Toolpath { ops }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where a head with this play stands after each point: an axis that turns back stays where
    /// it is until the play is taken.
    fn with_play(points: &[Point], play: &Play) -> Vec<[f64; 2]> {
        let mut head: Option<[f64; 2]> = None;
        let mut motor = [0.0, 0.0];
        let mut stands = Vec::new();
        for p in points {
            let target = [p.x, p.y];
            // Before the job the axes last moved towards larger numbers.
            let h = head.get_or_insert([target[0] - play.x, target[1] - play.y]);
            for axis in 0..2 {
                let size = [play.x, play.y][axis];
                motor[axis] = target[axis];
                // The head is within the play behind the motor.
                if motor[axis] > h[axis] {
                    h[axis] = h[axis].max(motor[axis] - size);
                } else {
                    h[axis] = h[axis].min(motor[axis]);
                }
            }
            stands.push(*h);
        }
        stands
    }

    fn points(toolpath: &Toolpath) -> Vec<Point> {
        toolpath
            .ops
            .iter()
            .filter_map(|op| match op {
                Op::Rapid(to) | Op::Feed { to, .. } => Some(*to),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_square_with_its_play_taken_up_is_cut_where_it_is_drawn() {
        let play = Play { x: 0.2, y: 0.3 };
        let square = Toolpath {
            ops: [
                [0.0, 0.0],
                [10.0, 0.0],
                [10.0, 10.0],
                [0.0, 10.0],
                [0.0, 0.0],
                [10.0, 0.0],
            ]
            .iter()
            .map(|&[x, y]| Op::Rapid(Point { x, y, z: 0.0 }))
            .collect(),
        };

        let wanted: Vec<[f64; 2]> = points(&square).iter().map(|p| [p.x, p.y]).collect();
        let raw = with_play(&points(&square), &play);
        let taken = with_play(&points(&take_up(&square, &play)), &play);

        // Without it the corners after a turn back are off by the play; with it they are not,
        // up to where the head stands, which with play is a constant shift.
        assert!(
            raw.iter()
                .zip(&wanted)
                .any(|(a, b)| (a[0] - b[0]).abs() > 0.1)
        );
        let shift = [taken[0][0] - wanted[0][0], taken[0][1] - wanted[0][1]];
        for (a, b) in taken.iter().zip(&wanted) {
            assert!((a[0] - b[0] - shift[0]).abs() < 1e-9, "{taken:?}");
            assert!((a[1] - b[1] - shift[1]).abs() < 1e-9, "{taken:?}");
        }
        assert_eq!(take_up(&square, &Play::default()), square);
    }

    #[test]
    fn in_the_test_the_pair_that_matches_the_play_is_one_straight_line() {
        let play = Play { x: 0.15, y: 0.3 };
        let stands = with_play(&points(&test()), &play);
        // Every pair is six points: run, start and end of each of its two lines.
        let pairs: Vec<&[[f64; 2]]> = stands.chunks(6).collect();
        let off = |pair: &[[f64; 2]], axis: usize| (pair[5][axis] - pair[2][axis]).abs();
        let straight = |axis: usize, from: usize| {
            (0..TEST_PAIRS as usize)
                .min_by(|&a, &b| off(pairs[from + a], axis).total_cmp(&off(pairs[from + b], axis)))
                .unwrap()
        };
        // The pair k whose extra way, k × 0.05 mm, is the play.
        assert_eq!(straight(0, 0), 3);
        assert_eq!(straight(1, TEST_PAIRS as usize), 6);
        assert!(off(pairs[3], 0) < 1e-9);
    }
}
