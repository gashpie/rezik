//! Laser, plotter and mill operations, nesting. For now: the operations of the laser and of the
//! plotter.

pub mod frame;
pub mod knife;
mod order;
pub mod raster;

use geom::Path;
use serde::Deserialize;
use std::fmt;
use toolpath::{Op, Point, Toolpath};

/// A layer is an operation: it names the layer of the drawing and says what is done with it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Operation {
    pub layer: String,
    #[serde(flatten)]
    pub kind: Kind,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case")]
pub enum Kind {
    /// Follow every path of the layer with the laser on.
    Cut {
        /// 0 to 100, of the full power of the machine.
        power_percent: f64,
        /// In mm/min.
        feed: f64,
        passes: u32,
    },
}

#[derive(Debug, PartialEq)]
pub enum PlanError {
    /// An operation names a layer that has no path in the drawing, most likely a typo.
    UnknownLayer(String),
    /// The settings of a layer that engraves cannot be used, and why.
    BadEngraving(String),
    /// The settings of a layer that fills cannot be used, and why.
    BadFill(String),
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlanError::UnknownLayer(name) => write!(f, "no path on the layer {name:?}"),
            PlanError::BadEngraving(why) => write!(f, "cannot engrave: {why}"),
            PlanError::BadFill(why) => write!(f, "cannot fill: {why}"),
        }
    }
}

impl std::error::Error for PlanError {}

/// The laser power of a percentage, as the toolpath has it: 0 to 255, rounded.
fn power(percent: f64) -> u8 {
    (percent / 100.0 * 255.0).round().clamp(0.0, 255.0) as u8
}

fn at(point: [f64; 2]) -> Point {
    Point {
        x: point[0],
        y: point[1],
        z: 0.0,
    }
}

/// Where the head is after the moves: the end of the last one, or the origin.
fn head(ops: &[Op]) -> [f64; 2] {
    ops.iter()
        .rev()
        .find_map(|op| match op {
            Op::Rapid(to) | Op::Feed { to, .. } => Some([to.x, to.y]),
            Op::Raster(line) => Some([line.end.x, line.end.y]),
            Op::Tool(_) => None,
        })
        .unwrap_or([0.0, 0.0])
}

/// Adds the cut of the paths of one layer, in the order of [`order::order`], from where the head
/// is. A pass is a rapid move to the start of the path (laser off) and a cut through its other
/// points, and back to the first one if the path is closed.
fn cut(ops: &mut Vec<Op>, paths: &[&Path], power: u8, feed: f64, passes: u32) {
    for (index, reversed) in order::order(paths, head(ops)) {
        let path = paths[index];
        let mut points = path.points.clone();
        if reversed {
            points.reverse();
        }
        for _ in 0..passes {
            ops.push(Op::Rapid(at(points[0])));
            let back = path.closed.then_some(&points[0]);
            for point in points[1..].iter().chain(back) {
                ops.push(Op::Feed {
                    to: at(*point),
                    power,
                    feed,
                });
            }
        }
    }
}

/// Makes the toolpath of the drawing.
///
/// Algorithm: the operations run in the order given, and each cuts the paths of its layer, inner
/// shapes before the ones around them and otherwise the nearest next (see [`order::order`]). Layers
/// with no operation are not cut.
pub fn plan(paths: &[Path], operations: &[Operation]) -> Result<Toolpath, PlanError> {
    let mut ops = Vec::new();
    for operation in operations {
        let own: Vec<&Path> = paths
            .iter()
            .filter(|path| path.layer == operation.layer)
            .collect();
        if own.is_empty() {
            return Err(PlanError::UnknownLayer(operation.layer.clone()));
        }
        let Kind::Cut {
            power_percent,
            feed,
            passes,
        } = operation.kind;
        cut(&mut ops, &own, power(power_percent), feed, passes);
    }
    Ok(Toolpath { ops })
}

/// Makes the toolpath of a document: the layers that are switched on, in the order of the layers,
/// with the matrix of every object. A layer that cuts follows its curves in the order of cutting,
/// which are divided after the matrix, so the tolerance holds at any size, and leaves its images
/// out. A layer that engraves does its images and leaves its curves out. A layer with nothing to
/// do is left out.
pub fn plan_document(document: &doc::Document) -> Result<Toolpath, PlanError> {
    let mut ops = Vec::new();
    for layer in document.layers.iter().filter(|layer| layer.cut.enabled) {
        let own = document
            .objects
            .iter()
            .filter(|object| object.layer == layer.id);
        let doc::Cut {
            power_percent,
            feed,
            passes,
            ..
        } = layer.cut;
        match &layer.cut.kind {
            doc::Kind::Cut => {
                let paths = curves(document, layer.id);
                let paths: Vec<&Path> = paths.iter().collect();
                cut(&mut ops, &paths, power(power_percent), feed, passes);
            }
            doc::Kind::Engrave(settings) => {
                for object in own {
                    let Some(image) = &object.image else { continue };
                    let once = raster::engrave(
                        image,
                        object.transform,
                        settings,
                        power(power_percent),
                        feed,
                    )?;
                    for _ in 0..passes {
                        ops.extend(once.iter().cloned());
                    }
                }
            }
            doc::Kind::Fill(fill) => {
                for object in own {
                    let once = filled(object, fill, power(power_percent), feed)?;
                    for _ in 0..passes {
                        ops.extend(once.iter().cloned());
                    }
                }
            }
        }
    }
    Ok(Toolpath { ops })
}

/// The power that stands for "the tool is down" in the toolpath of a plotter, which has no power.
const DOWN: u8 = 255;

/// The curves of the objects of a layer as lines, after the matrix of each object.
fn curves(document: &doc::Document, layer: doc::LayerId) -> Vec<Path> {
    document
        .objects
        .iter()
        .filter(|object| object.layer == layer)
        .flat_map(|object| {
            object
                .paths
                .iter()
                .flat_map(|path| geom::flatten_transformed(path, object.transform, ""))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Makes the toolpath of a document for a plotter: the layers that are switched on for it, in the
/// order of the layers. A move with the tool down is a `Feed` with a power above zero and no
/// speed, because the speed and the force are set on the plotter.
///
/// A layer of the knife cuts its curves in the order of cutting (holes before what is around
/// them), and the way of the holder is compensated for the blade (see [`knife::compensate`]);
/// the direction of the blade is carried from one cut to the next. A layer of the pen draws its
/// curves as they are, and then fills the closed shapes with lines if it is told to. Images are
/// left out: a plotter cannot engrave.
///
/// With a frame, the knife cuts a rectangle around everything that it cut, and the dividing lines
/// (see [`frame::cuts`]), after all the layers: the foil holds together until the shapes are done.
pub fn plan_plot(
    document: &doc::Document,
    knife: &knife::Knife,
    frame: Option<&frame::Frame>,
) -> Result<Toolpath, PlanError> {
    let mut ops = Vec::new();
    let mut heading = None;
    // The bounds of every shape that the knife cuts, for the frame.
    let mut shapes: Vec<[f64; 4]> = Vec::new();
    let mut slice = |ops: &mut Vec<Op>, points: &[[f64; 2]], closed: bool| {
        let holder = knife::compensate(points, closed, knife, &mut heading);
        if let Some((first, rest)) = holder.split_first() {
            ops.push(Op::Rapid(at(*first)));
            ops.extend(rest.iter().map(|&to| Op::Feed {
                to: at(to),
                power: DOWN,
                feed: 0.0,
            }));
        }
    };
    for layer in document.layers.iter().filter(|layer| layer.plot.enabled) {
        let paths = curves(document, layer.id);
        let paths: Vec<&Path> = paths.iter().collect();
        match layer.plot.tool {
            doc::Tool::Pen => {
                cut(&mut ops, &paths, DOWN, 0.0, layer.plot.passes);
                let Some(fill) = &layer.plot.fill else {
                    continue;
                };
                for object in document.objects.iter().filter(|o| o.layer == layer.id) {
                    let once = filled(object, fill, DOWN, 0.0)?;
                    for _ in 0..layer.plot.passes {
                        ops.extend(once.iter().cloned());
                    }
                }
            }
            doc::Tool::Knife => {
                for (index, reversed) in order::order(&paths, head(&ops)) {
                    let path = paths[index];
                    let mut points = path.points.clone();
                    if reversed {
                        points.reverse();
                    }
                    for _ in 0..layer.plot.passes {
                        slice(&mut ops, &points, path.closed);
                    }
                    let bounds = points.iter().fold(
                        [
                            f64::INFINITY,
                            f64::INFINITY,
                            f64::NEG_INFINITY,
                            f64::NEG_INFINITY,
                        ],
                        |b, p| {
                            [
                                b[0].min(p[0]),
                                b[1].min(p[1]),
                                b[2].max(p[0]),
                                b[3].max(p[1]),
                            ]
                        },
                    );
                    shapes.push(bounds);
                }
            }
        }
    }
    if let Some(frame) = frame {
        for (points, closed) in frame::cuts(&shapes, frame) {
            slice(&mut ops, &points, closed);
        }
    }
    Ok(Toolpath { ops })
}

/// The moves that fill the closed shapes of one object: a rapid to every line and a cut along it.
/// The curves are divided after the matrix, so the gap is in mm of the drawing at any size.
fn filled(
    object: &doc::Object,
    fill: &doc::Fill,
    power: u8,
    feed: f64,
) -> Result<Vec<Op>, PlanError> {
    let bad = |why: &str| PlanError::BadFill(why.to_string());
    if !fill.gap.is_finite() || fill.gap <= 0.0 || !fill.angle.is_finite() {
        return Err(bad(
            "the gap must be a length above zero, and the angle a number",
        ));
    }
    let paths: Vec<Path> = object
        .paths
        .iter()
        .flat_map(|path| geom::flatten_transformed(path, object.transform, ""))
        .collect();
    // No line count can be more than the diagonal of the object over the gap.
    let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for point in paths.iter().flat_map(|path| &path.points) {
        for k in 0..2 {
            low[k] = low[k].min(point[k]);
            high[k] = high[k].max(point[k]);
        }
    }
    if (high[0] - low[0]).hypot(high[1] - low[1]) / fill.gap > 1_000_000.0 {
        return Err(bad("the gap is too small for the size of the shape"));
    }
    let at = |p: [f64; 2]| Point {
        x: p[0],
        y: p[1],
        z: 0.0,
    };
    Ok(geom::hatch::hatch(&paths, fill.gap, fill.angle)
        .into_iter()
        .flat_map(|line| {
            [
                Op::Rapid(at(line[0])),
                Op::Feed {
                    to: at(line[1]),
                    power,
                    feed,
                },
            ]
        })
        .collect())
}

/// Why a drawing and its operations are not a document.
#[derive(Debug)]
pub enum DocumentError {
    Svg(geom::svg::SvgError),
    /// An operation names a layer that the drawing does not have.
    UnknownLayer(String),
}

impl fmt::Display for DocumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DocumentError::Svg(error) => error.fmt(f),
            DocumentError::UnknownLayer(name) => write!(f, "the drawing has no layer {name:?}"),
        }
    }
}

impl std::error::Error for DocumentError {}

/// The document of a drawing and its operations (`operations.json`, as the samples have it): the
/// drawing imported, the layers of the operations switched on with their settings and put first,
/// in the order of the operations, and the other layers after them, off.
pub fn document_from(svg: &str, operations: &[Operation]) -> Result<doc::Document, DocumentError> {
    let mut editor = doc::Editor::new(doc::Document::default());
    let import = doc::import_svg(&mut editor, svg).map_err(DocumentError::Svg)?;
    editor
        .apply(import)
        .expect("an import fits an empty document");
    for (k, operation) in operations.iter().enumerate() {
        let mut layer = editor
            .document()
            .layers
            .iter()
            .find(|layer| layer.name == operation.layer)
            .ok_or_else(|| DocumentError::UnknownLayer(operation.layer.clone()))?
            .clone();
        let Kind::Cut {
            power_percent,
            feed,
            passes,
        } = operation.kind;
        layer.cut = doc::Cut {
            enabled: true,
            power_percent,
            feed,
            passes,
            kind: doc::Kind::Cut,
        };
        let id = layer.id;
        editor
            .apply(doc::Command::UpdateLayer(layer))
            .expect("the layer is there");
        editor
            .apply(doc::Command::MoveLayer { id, to: k })
            .expect("there are at least k + 1 layers");
    }
    Ok(editor.document().clone())
}
