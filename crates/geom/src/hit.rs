//! Whether a point picks a path.

use kurbo::{Affine, BezPath, ParamCurveNearest, PathEl, Point, Shape};

/// The point is within `tolerance` of the outline of the path after the matrix, or inside one of
/// its closed subpaths. An open subpath has no inside.
pub fn near(path: &BezPath, transform: Affine, point: Point, tolerance: f64) -> bool {
    let placed = transform * path.clone();
    let on_outline = placed
        .segments()
        .any(|segment| segment.nearest(point, 1e-6).distance_sq <= tolerance * tolerance);
    on_outline || closed_part(&placed).contains(point)
}

/// Only the closed subpaths.
fn closed_part(path: &BezPath) -> BezPath {
    let mut closed = Vec::new();
    let mut current = Vec::new();
    for element in path.elements() {
        if matches!(element, PathEl::MoveTo(_)) {
            current.clear();
        }
        current.push(*element);
        if matches!(element, PathEl::ClosePath) {
            closed.append(&mut current);
        }
    }
    BezPath::from_vec(closed)
}
