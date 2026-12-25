//! Curves, offsets, booleans and the spatial index. For now: paths read from SVG, their bounds,
//! hitting them, simple shapes and aligning.

pub mod align;
pub mod dxf;
pub mod hatch;
pub mod hit;
pub mod shapes;
pub mod svg;

use kurbo::{Affine, BezPath, PathEl, Rect, Shape};
use svg::FLATTEN_TOLERANCE_MM;

/// A path of straight segments, in millimetres.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    /// The layer it belongs to, which is the name of an operation. See [`svg::import`].
    pub layer: String,
    /// The points in order. For a closed path the first point is not repeated at the end.
    pub points: Vec<[f64; 2]>,
    /// Whether the last point is joined to the first.
    pub closed: bool,
}

/// Cuts curves into straight pieces within [`FLATTEN_TOLERANCE_MM`]. Every subpath is a path of
/// its own, and a subpath of fewer than two points is left out.
pub fn flatten(path: &BezPath, layer: &str) -> Vec<Path> {
    let mut out = Vec::new();
    let mut points: Vec<[f64; 2]> = Vec::new();
    let mut start = [0.0, 0.0];
    let mut finish = |points: &mut Vec<[f64; 2]>, closed: bool| {
        // A closed path does not repeat its first point.
        if closed && points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        if points.len() > 1 {
            out.push(Path {
                layer: layer.to_string(),
                points: std::mem::take(points),
                closed,
            });
        }
        points.clear();
    };
    kurbo::flatten(path, FLATTEN_TOLERANCE_MM, |element| match element {
        PathEl::MoveTo(p) => {
            finish(&mut points, false);
            start = [p.x, p.y];
            points.push(start);
        }
        PathEl::LineTo(p) => {
            // After a close, a line starts a new subpath where the last one began.
            if points.is_empty() {
                points.push(start);
            }
            points.push([p.x, p.y]);
        }
        PathEl::ClosePath => finish(&mut points, true),
        PathEl::QuadTo(..) | PathEl::CurveTo(..) => unreachable!("flatten gives only lines"),
    });
    finish(&mut points, false);
    out
}

/// The matrix first and the cutting into pieces after it, so that the tolerance holds in
/// millimetres of the result, at any size.
pub fn flatten_transformed(path: &BezPath, transform: Affine, layer: &str) -> Vec<Path> {
    flatten(&(transform * path.clone()), layer)
}

/// The smallest rectangle around the curves after the matrix, or `None` without a curve.
pub fn bounds(paths: &[BezPath], transform: Affine) -> Option<Rect> {
    paths
        .iter()
        .filter(|path| !path.elements().is_empty())
        .map(|path| (transform * path.clone()).bounding_box())
        .reduce(|a, b| a.union(b))
}
