//! Whether a point picks a path.

use kurbo::{Affine, BezPath, ParamCurveNearest, PathEl, Point, Shape};

/// The point is within `tolerance` of the outline of the path after the matrix, or inside one of
/// its closed subpaths. An open subpath has no inside.
pub fn near(path: &BezPath, transform: Affine, point: Point, tolerance: f64) -> bool {
    on_outline(path, transform, point, tolerance) || inside(path, transform, point)
}

/// The point is within `tolerance` of the outline of the path after the matrix.
pub fn on_outline(path: &BezPath, transform: Affine, point: Point, tolerance: f64) -> bool {
    (transform * path.clone())
        .segments()
        .any(|segment| segment.nearest(point, 1e-6).distance_sq <= tolerance * tolerance)
}

/// The point is inside one of the closed subpaths of the path after the matrix.
pub fn inside(path: &BezPath, transform: Affine, point: Point) -> bool {
    closed_part(&(transform * path.clone())).contains(point)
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
