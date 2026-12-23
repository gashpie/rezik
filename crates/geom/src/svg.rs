//! Reading an SVG file into paths.

use crate::Path;
use kurbo::{BezPath, Point};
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

/// A path of an SVG as curves, in millimetres, with all the transforms of the drawing applied.
#[derive(Debug, Clone, PartialEq)]
pub struct Curve {
    /// The id of the outermost group that has one, or `""`.
    pub layer: String,
    /// All the subpaths of the element.
    pub path: BezPath,
}

/// Reads the paths of an SVG, in the order of the file, in millimetres, with the axes of the
/// drawing (y points down).
///
/// A layer is the id of the outermost group that has one, and a path outside of any such group
/// is on the layer `""`. Curves are cut into straight pieces within [`FLATTEN_TOLERANCE_MM`].
/// Every subpath is a path of its own. Text and images are left out, and so is what is not
/// visible. (Text needs fonts, which differ from machine to machine.)
pub fn import(text: &str) -> Result<Vec<Path>, SvgError> {
    Ok(import_curves(text)?
        .iter()
        .flat_map(|curve| crate::flatten(&curve.path, &curve.layer))
        .collect())
}

/// Like [`import`], but the curves are kept: one [`Curve`] for every visible path element.
pub fn import_curves(text: &str) -> Result<Vec<Curve>, SvgError> {
    let tree =
        Tree::from_str(text, &Options::default()).map_err(|e| SvgError::Parse(e.to_string()))?;
    let mut curves = Vec::new();
    walk(tree.root(), "", &mut curves);
    Ok(curves)
}

/// The width and the height of the page of the drawing in mm, from its attributes or its `viewBox`. usvg keeps it in
/// single precision, so it is rounded to a micrometre: 100 mm stays 100 and not 100.0000008.
pub fn page_size_mm(text: &str) -> Result<(f64, f64), SvgError> {
    let tree =
        Tree::from_str(text, &Options::default()).map_err(|e| SvgError::Parse(e.to_string()))?;
    let mm = |px: f32| (f64::from(px) * MM_PER_PX * 1000.0).round() / 1000.0;
    Ok((mm(tree.size().width()), mm(tree.size().height())))
}

fn walk(group: &Group, layer: &str, out: &mut Vec<Curve>) {
    for node in group.children() {
        match node {
            Node::Group(inner) => {
                // The first group with an id names the layer, the ones inside it do not.
                let layer = if layer.is_empty() { inner.id() } else { layer };
                walk(inner, layer, out);
            }
            Node::Path(path) if path.is_visible() => out.push(Curve {
                layer: layer.to_string(),
                path: in_millimetres(path),
            }),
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
