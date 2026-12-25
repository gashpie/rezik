//! Tabs: the bridges that hold a part in the sheet, where they are along the way of the tool. A mill
//! rises over them, a laser goes dark.

use crate::mill::{distance, nearest};
use doc::{Layer, Object};
use geom::Path;

/// The closed curves of a layer, each with the object that it is of.
pub(crate) fn outlines<'a>(document: &'a doc::Document, layer: &Layer) -> Vec<(&'a Object, Path)> {
    document
        .objects
        .iter()
        .filter(|object| object.layer == layer.id)
        .flat_map(|object| {
            object
                .paths
                .iter()
                .flat_map(|path| geom::flatten_transformed(path, object.transform, ""))
                .filter(|path| path.closed)
                .map(move |path| (object, path))
        })
        .collect()
}

/// Which of the closed paths comes nearest to a point, and the point on it.
pub(crate) fn nearest_path<'a>(
    paths: impl Iterator<Item = &'a Path>,
    to: [f64; 2],
) -> Option<(usize, [f64; 2])> {
    paths
        .enumerate()
        .filter(|(_, path)| path.closed)
        .map(|(k, path)| (k, nearest(&path.points, to).1))
        .min_by(|a, b| distance(a.1, to).total_cmp(&distance(b.1, to)))
}

/// From where to where along a way a bridge stays.
pub(crate) type Bridges = Vec<(f64, f64)>;

/// The places along every way (by their length from its start) where a bridge stays, each `gap`
/// long, and whether they were placed
/// by hand.
///
/// A tab by hand is on the way that comes nearest to it. A way with such tabs, or around an object
/// that has its own, gets no others. Every other closed way gets as many as the layer says,
/// evenly, or none when they do not fit on it.
pub(crate) fn bridges(
    ways: &[Path],
    outlines: &[(&Object, Path)],
    count: u32,
    gap: f64,
) -> Vec<(bool, Bridges)> {
    let mut objects: Vec<&Object> = outlines.iter().map(|(object, _)| *object).collect();
    objects.dedup_by_key(|object| object.id);
    let mut by_hand: Vec<Vec<[f64; 2]>> = vec![Vec::new(); ways.len()];
    for object in &objects {
        for &tab in object.tabs.iter().flatten() {
            let tab = object.transform * tab;
            if let Some((k, at)) = nearest_path(ways.iter(), [tab.x, tab.y]) {
                by_hand[k].push(at);
            }
        }
    }
    let any = objects.iter().any(|object| object.tabs.is_some());
    ways.iter()
        .zip(by_hand)
        .map(|(way, by_hand)| {
            if !way.closed {
                return (false, Vec::new());
            }
            let length = along_to(&way.points, way.points.len());
            let own = any
                && (!by_hand.is_empty()
                    || nearest_path(outlines.iter().map(|(_, path)| path), way.points[0])
                        .is_some_and(|(k, _)| outlines[k].0.tabs.is_some()));
            if own {
                let marks = by_hand
                    .into_iter()
                    .flat_map(|at| {
                        let (k, at) = nearest(&way.points, at);
                        let middle = along_to(&way.points, k) + distance(way.points[k], at);
                        let (from, to) = (middle - gap / 2.0, middle + gap / 2.0);
                        // Over the start of the way it goes on at the other end.
                        [
                            (from, to),
                            (from + length, to + length),
                            (from - length, to - length),
                        ]
                    })
                    .filter(|&(from, to)| to > 0.0 && from < length)
                    .collect();
                return (true, marks);
            }
            let many = count as f64;
            // ponytail: a shape too small for its tabs gets none; the drawing shows none on it.
            if gap * many >= length {
                return (false, Vec::new());
            }
            let marks = (0..count)
                .map(|k| {
                    let middle = (k as f64 + 0.5) * length / many;
                    (middle - gap / 2.0, middle + gap / 2.0)
                })
                .collect();
            (false, marks)
        })
        .collect()
}

/// The length of a closed way from its start to its point `k`; all of it for the number of points.
pub(crate) fn along_to(way: &[[f64; 2]], k: usize) -> f64 {
    (0..k)
        .map(|j| distance(way[j], way[(j + 1) % way.len()]))
        .sum()
}

/// The point of a closed way at a length from its start.
pub(crate) fn along(way: &[[f64; 2]], mut length: f64) -> [f64; 2] {
    for (k, &a) in way.iter().enumerate() {
        let b = way[(k + 1) % way.len()];
        let piece = distance(a, b);
        if length <= piece && piece > 0.0 {
            let t = length / piece;
            return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        }
        length -= piece;
    }
    way[0]
}

/// A straight piece of a way, up to `to`, and whether it is over a bridge.
pub(crate) struct Piece {
    pub to: [f64; 2],
    pub over: bool,
}

/// The way through the points, divided where a bridge begins or ends.
pub(crate) fn pieces(points: &[[f64; 2]], bridges: &[(f64, f64)]) -> Vec<Piece> {
    let mut pieces = Vec::with_capacity(points.len());
    let mut along = 0.0;
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let length = distance(a, b);
        let mut ends: Vec<f64> = bridges
            .iter()
            .flat_map(|&(from, to)| [from, to])
            .filter(|&end| end > along && end < along + length)
            .collect();
        ends.sort_by(f64::total_cmp);
        ends.push(along + length);
        let mut from = along;
        for end in ends {
            let middle = (from + end) / 2.0;
            let t = (end - along) / length;
            pieces.push(Piece {
                to: if end == along + length {
                    b
                } else {
                    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
                },
                over: bridges
                    .iter()
                    .any(|&(from, to)| middle > from && middle < to),
            });
            from = end;
        }
        along += length;
    }
    pieces
}
