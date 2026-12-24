//! The way of a beam that has a width, so that what is cut comes out in the size that was drawn.

use crate::mill::flatten;
use crate::order;
use crate::rings::thinned;
use cavalier_contours::polyline::{PlineOffsetOptions, PlineSource, PlineSourceMut, Polyline};
use geom::Path;

/// For every path of a layer, how far from its curve the beam goes: half of its width, away from
/// what is to keep its size. That is the part, so the beam goes around a shape outside it and
/// around a hole in the shape inside it, or with `inside` the material around, the other way. An
/// open path has no side, and the beam stays on it.
pub(crate) fn sides(paths: &[&Path], kerf: f64, inside: bool) -> Vec<f64> {
    if kerf == 0.0 {
        return vec![0.0; paths.len()];
    }
    let around = order::around(paths);
    let side = |(path, around): (&&Path, Vec<usize>)| match path.closed {
        false => 0.0,
        true if (around.len() % 2 == 1) == inside => kerf / 2.0,
        true => -kerf / 2.0,
    };
    paths.iter().zip(around).map(side).collect()
}

/// The closed path made larger by a distance, or smaller by a negative one. It may fall apart; a
/// shape that is too small for the beam, of which nothing would be left, is cut as it is drawn.
///
/// Every path is moved on its own: two that touch are still two cuts.
pub(crate) fn moved(path: Path, by: f64) -> Vec<Path> {
    let mut pline = Polyline::new_closed();
    for p in &path.points {
        pline.add(p[0], p[1], 0.0);
    }
    if by == 0.0 || pline.vertex_count() < 3 {
        return vec![path];
    }
    // To the left of the way, which is into the shape when it goes counter clockwise.
    let left = if pline.area() > 0.0 { -by } else { by };
    let options = PlineOffsetOptions {
        handle_self_intersects: true,
        ..Default::default()
    };
    let moved: Vec<Path> = pline
        .parallel_offset_opt(left, &options)
        .iter()
        .filter_map(|pline| {
            let mut points = flatten(pline);
            points.push(*points.first()?);
            let mut points = thinned(&points);
            points.pop();
            (points.len() > 2).then(|| Path {
                points,
                ..path.clone()
            })
        })
        .collect();
    if moved.is_empty() { vec![path] } else { moved }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odd_shapes_are_still_cut() {
        let way = |points: &[[f64; 2]]| Path {
            layer: String::new(),
            points: points.to_vec(),
            closed: true,
        };
        let star: Vec<[f64; 2]> = (0..5)
            .map(|k| (f64::from(k) * 144.0_f64).to_radians())
            .map(|a| [10.0 * a.cos(), 10.0 * a.sin()])
            .collect();
        let twice = [[0.0, 0.0], [0.0, 0.0], [9.0, 0.0], [9.0, 9.0], [9.0, 9.0]];
        let flat = [[0.0, 0.0], [5.0, 0.0], [9.0, 0.0]];
        let bow = [[0.0, 0.0], [9.0, 9.0], [9.0, 0.0], [0.0, 9.0]];
        for points in [&star[..], &twice, &flat, &bow] {
            for by in [0.1, -0.1] {
                let moved = moved(way(points), by);
                assert!(!moved.is_empty());
                for p in moved.iter().flat_map(|path| &path.points) {
                    let far = crate::mill::distance(crate::mill::nearest(points, *p).1, *p);
                    assert!(far < 0.12, "{p:?} is {far} mm from {points:?}");
                }
            }
        }
    }
}
