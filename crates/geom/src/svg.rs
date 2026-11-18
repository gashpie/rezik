//! Reading an SVG file into paths.

use crate::Path;
use kurbo::{BezPath, PathEl, Point};
use std::fmt;
use usvg::tiny_skia_path::PathSegment;
use usvg::{Group, Node, Options, Tree};

/// How far a flattened curve may lie from the real one, in millimetres.
pub const FLATTEN_TOLERANCE_MM: f64 = 0.01;

/// One SVG user unit is a pixel of 1/96 inch, as usvg reads it.
const MM_PER_PX: f64 = 25.4 / 96.0;

#[derive(Debug)]
pub enum SvgError {
    /// The text is not a drawing that usvg understands.
    Parse(String),
}

impl fmt::Display for SvgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SvgError::Parse(reason) => write!(f, "cannot read the SVG: {reason}"),
        }
    }
}

impl std::error::Error for SvgError {}

/// Reads the paths of an SVG, in the order of the file, in millimetres, with the axes of the
/// drawing (y points down).
///
/// A layer is the id of the outermost group that has one, and a path outside of any such group
/// is on the layer `""`. Curves are cut into straight pieces within [`FLATTEN_TOLERANCE_MM`].
/// Every subpath is a path of its own. Text and images are left out, and so is what is not
/// visible. (Text needs fonts, which differ from machine to machine.)
pub fn import(text: &str) -> Result<Vec<Path>, SvgError> {
    let tree =
        Tree::from_str(text, &Options::default()).map_err(|e| SvgError::Parse(e.to_string()))?;
    let mut paths = Vec::new();
    walk(tree.root(), "", &mut paths);
    Ok(paths)
}

fn walk(group: &Group, layer: &str, out: &mut Vec<Path>) {
    for node in group.children() {
        match node {
            Node::Group(inner) => {
                // The first group with an id names the layer, the ones inside it do not.
                let layer = if layer.is_empty() { inner.id() } else { layer };
                walk(inner, layer, out);
            }
            Node::Path(path) if path.is_visible() => add(path, layer, out),
            _ => {}
        }
    }
}

/// The path in millimetres, as a Bézier path, with the transform of the drawing applied. It
/// is done in double precision, the points of usvg are single.
fn in_millimetres(path: &usvg::Path) -> BezPath {
    let t = path.abs_transform();
    let map = |p: usvg::tiny_skia_path::Point| {
        let (x, y) = (f64::from(p.x), f64::from(p.y));
        Point::new(
            (f64::from(t.sx) * x + f64::from(t.kx) * y + f64::from(t.tx)) * MM_PER_PX,
            (f64::from(t.ky) * x + f64::from(t.sy) * y + f64::from(t.ty)) * MM_PER_PX,
        )
    };
    let mut bez = BezPath::new();
    for segment in path.data().segments() {
        match segment {
            PathSegment::MoveTo(p) => bez.move_to(map(p)),
            PathSegment::LineTo(p) => bez.line_to(map(p)),
            PathSegment::QuadTo(a, b) => bez.quad_to(map(a), map(b)),
            PathSegment::CubicTo(a, b, c) => bez.curve_to(map(a), map(b), map(c)),
            PathSegment::Close => bez.close_path(),
        }
    }
    bez
}

fn add(path: &usvg::Path, layer: &str, out: &mut Vec<Path>) {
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
    kurbo::flatten(
        in_millimetres(path),
        FLATTEN_TOLERANCE_MM,
        |element| match element {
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
            // `flatten` only gives lines.
            PathEl::QuadTo(..) | PathEl::CurveTo(..) => unreachable!("flatten gives only lines"),
        },
    );
    finish(&mut points, false);
}
