//! Shapes that are drawn in the editor. Each starts at the origin; the matrix of its object
//! puts it in place.

use kurbo::{BezPath, Ellipse, PathEl, Rect, Shape};

/// Closed, from (0, 0) to (width, height).
pub fn rectangle(width: f64, height: f64) -> BezPath {
    Rect::new(0.0, 0.0, width, height).to_path(0.0)
}

/// Closed, in the rectangle from (0, 0) to (width, height), within 0.001 mm of a true ellipse.
pub fn ellipse(width: f64, height: f64) -> BezPath {
    let mut path = Ellipse::from_rect(Rect::new(0.0, 0.0, width, height)).to_path(0.001);
    // kurbo ends at the first point without closing, and an open path would have no inside and
    // would not be cut back to its start.
    if !matches!(path.elements().last(), Some(PathEl::ClosePath)) {
        path.close_path();
    }
    path
}

/// Open, from (0, 0) to (dx, dy).
pub fn line(dx: f64, dy: f64) -> BezPath {
    let mut path = BezPath::new();
    path.move_to((0.0, 0.0));
    path.line_to((dx, dy));
    path
}
