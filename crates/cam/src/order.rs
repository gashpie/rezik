//! The order in which the paths of a layer are cut.

use geom::Path;

/// Whether the point is inside the closed polygon, by the even-odd rule.
pub(crate) fn inside(polygon: &[[f64; 2]], point: [f64; 2]) -> bool {
    let mut odd = false;
    for (k, a) in polygon.iter().enumerate() {
        let b = polygon[(k + 1) % polygon.len()];
        if (a[1] > point[1]) != (b[1] > point[1])
            && point[0] < a[0] + (point[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        {
            odd = !odd;
        }
    }
    odd
}

/// The smallest and the largest x and y of a path.
pub(crate) fn bounds(path: &Path) -> [f64; 4] {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for p in &path.points {
        b = [
            b[0].min(p[0]),
            b[1].min(p[1]),
            b[2].max(p[0]),
            b[3].max(p[1]),
        ];
    }
    b
}

/// For every path the closed paths around it.
///
/// Algorithm: a path lies inside a closed one when its bounds lie within the bounds of that one
/// and its first point is inside it (paths of a drawing do not cross).
pub(crate) fn around(paths: &[&Path]) -> Vec<Vec<usize>> {
    let boxes: Vec<[f64; 4]> = paths.iter().map(|path| bounds(path)).collect();
    let mut around: Vec<Vec<usize>> = vec![Vec::new(); paths.len()];
    for (outer, path) in paths.iter().enumerate().filter(|(_, path)| path.closed) {
        let o = boxes[outer];
        for inner in (0..paths.len()).filter(|&inner| inner != outer) {
            let i = boxes[inner];
            let within = i[0] >= o[0] && i[1] >= o[1] && i[2] <= o[2] && i[3] <= o[3] && i != o;
            if within && inside(&path.points, paths[inner].points[0]) {
                around[inner].push(outer);
            }
        }
    }
    around
}

/// The order of cutting from where the head is: the index of every path, and whether it is cut
/// from its last point to its first.
///
/// Algorithm: a path is free when nothing that is not cut yet lies inside it (see [`around`]), so
/// an inner shape is always cut before the one around it, while the sheet still holds it. Of the
/// free paths the one that starts nearest to the head comes next, the earlier of the drawing if two
/// are as near; an open path may start from either end, a closed one starts at its first point.
// ponytail: O(n²) in the number of paths of a layer, fine for thousands; a grid of the starts
// when a drawing has tens of thousands.
pub fn order(paths: &[&Path], mut head: [f64; 2]) -> Vec<(usize, bool)> {
    let around = around(paths);
    // How many paths not cut yet every path holds.
    let mut holds = vec![0_usize; paths.len()];
    for &outer in around.iter().flatten() {
        holds[outer] += 1;
    }
    let far = |p: [f64; 2], head: [f64; 2]| (p[0] - head[0]).hypot(p[1] - head[1]);
    let mut cut = vec![false; paths.len()];
    let mut order = Vec::with_capacity(paths.len());
    for _ in 0..paths.len() {
        let mut best: Option<(f64, usize, bool)> = None;
        for (k, path) in paths.iter().enumerate() {
            if cut[k] || holds[k] > 0 {
                continue;
            }
            let (first, last) = (path.points[0], path.points[path.points.len() - 1]);
            let mut choice = (far(first, head), k, false);
            if !path.closed && far(last, head) < choice.0 {
                choice = (far(last, head), k, true);
            }
            if best.is_none_or(|b| choice.0 < b.0) {
                best = Some(choice);
            }
        }
        let (_, k, reversed) = best.expect("the innermost path that is not cut is always free");
        cut[k] = true;
        for &outer in &around[k] {
            holds[outer] -= 1;
        }
        let path = paths[k];
        head = if path.closed || reversed {
            path.points[0]
        } else {
            path.points[path.points.len() - 1]
        };
        order.push((k, reversed));
    }
    order
}
