//! The way of a drag knife.
//!
//! The blade of a drag knife turns freely in its holder, and its tip is not on the axis of the
//! holder but a little behind it (the offset), so that the tip follows where the holder is
//! dragged. A holder that goes along the drawn path therefore cuts corners round and ends every
//! cut short. To make the tip go along the path, the holder goes ahead of it by the offset: it
//! runs past every corner, and there it swings around the corner in an arc, which turns the blade
//! while its tip stays in the corner.

/// What is particular to the blade: settings of the machine, not of the drawing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Knife {
    /// From the axis of the holder to the tip of the blade, in mm. 0 is no compensation.
    pub offset: f64,
    /// How far a closed path is cut past its start, in mm, so that it is cut through there.
    pub overcut: f64,
}

/// The arc that turns the blade is drawn as lines that stay this close to it, in mm.
const TOLERANCE: f64 = 0.01;

fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn ahead(point: [f64; 2], direction: [f64; 2], by: f64) -> [f64; 2] {
    [point[0] + direction[0] * by, point[1] + direction[1] * by]
}

/// The path as the tip of the blade goes: with no point twice in a row, closed back to its start,
/// and for a closed path on along its start by the overcut.
fn tip_path(points: &[[f64; 2]], closed: bool, overcut: f64) -> Vec<[f64; 2]> {
    let mut tip: Vec<[f64; 2]> = Vec::with_capacity(points.len() + 2);
    for &point in points {
        if tip.last() != Some(&point) {
            tip.push(point);
        }
    }
    if !closed || tip.len() < 2 {
        return tip;
    }
    if tip.last() != tip.first() {
        tip.push(tip[0]);
    }
    let mut left = overcut;
    let mut k = 0;
    // Around the path again, at most once.
    while left > 1e-9 && k + 1 < tip.len() {
        let (from, to) = (tip[k], tip[k + 1]);
        let step = sub(to, from);
        let length = step[0].hypot(step[1]);
        if length >= left {
            tip.push(ahead(from, [step[0] / length, step[1] / length], left));
            break;
        }
        tip.push(to);
        left -= length;
        k += 1;
    }
    tip
}

/// Where the holder of the knife goes so that the tip of the blade cuts along `points`.
///
/// Algorithm: on a straight piece the holder is ahead of the tip by the offset, so it ends every
/// piece that far past its end. At a corner it then goes around the corner in an arc of the
/// radius of the offset, to the direction of the next piece; the tip stands in the corner
/// meanwhile and the blade turns. The arc is made of lines within [`TOLERANCE`], and a turn that is
/// smaller than that (as between the pieces of a curve) is left out. `heading` is the direction
/// in which the blade points when the cut begins, as the cut before left it: the knife comes down
/// with its tip on the first point and turns there first. When it is not known, the blade is
/// taken to point along the first piece. It is set to the direction of the last piece.
pub fn compensate(
    points: &[[f64; 2]],
    closed: bool,
    knife: &Knife,
    heading: &mut Option<[f64; 2]>,
) -> Vec<[f64; 2]> {
    let tip = tip_path(points, closed, knife.overcut.max(0.0));
    let offset = knife.offset;
    if tip.len() < 2 || offset <= 0.0 {
        return tip;
    }
    let directions: Vec<[f64; 2]> = tip
        .windows(2)
        .map(|pair| {
            let step = sub(pair[1], pair[0]);
            let length = step[0].hypot(step[1]);
            [step[0] / length, step[1] / length]
        })
        .collect();
    // The largest angle of one line of an arc, from the tolerance.
    let step = 2.0 * (1.0 - (TOLERANCE / offset).min(1.0)).acos();
    let mut holder = Vec::with_capacity(tip.len() * 2);
    let turn = |holder: &mut Vec<[f64; 2]>, corner: [f64; 2], from: [f64; 2], to: [f64; 2]| {
        let angle = (from[0] * to[1] - from[1] * to[0]).atan2(from[0] * to[0] + from[1] * to[1]);
        if angle.abs() * offset < TOLERANCE {
            return;
        }
        let count = (angle.abs() / step).ceil().max(1.0) as usize;
        for k in 1..=count {
            let (sin, cos) = (angle * k as f64 / count as f64).sin_cos();
            let direction = [from[0] * cos - from[1] * sin, from[0] * sin + from[1] * cos];
            holder.push(ahead(corner, direction, offset));
        }
    };
    let start = heading.unwrap_or(directions[0]);
    holder.push(ahead(tip[0], start, offset));
    turn(&mut holder, tip[0], start, directions[0]);
    for (k, &direction) in directions.iter().enumerate() {
        holder.push(ahead(tip[k + 1], direction, offset));
        if let Some(&next) = directions.get(k + 1) {
            turn(&mut holder, tip[k + 1], direction, next);
        }
    }
    *heading = directions.last().copied();
    holder
}
