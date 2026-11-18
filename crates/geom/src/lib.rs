//! Curves, offsets, booleans and the spatial index. For now: paths read from SVG.

pub mod svg;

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
