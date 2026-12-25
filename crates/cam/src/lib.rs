//! The operations of the laser, of the
//! plotter and of the mill.

pub mod frame;
mod kerf;
pub mod knife;
mod lead;
pub mod mill;
mod order;
pub mod raster;
mod rings;
pub mod sheet;
mod tabs;
mod vcarve;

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
    /// The settings of a layer or of the mill cannot be used for a job of the mill, and why.
    BadMill(String),
    /// The job cannot be laid on the printed sheet, and why.
    BadSheet(String),
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlanError::UnknownLayer(name) => write!(f, "no path on the layer {name:?}"),
            PlanError::BadEngraving(why) => write!(f, "cannot engrave: {why}"),
            PlanError::BadFill(why) => write!(f, "cannot fill: {why}"),
            PlanError::BadMill(why) => write!(f, "cannot mill: {why}"),
            PlanError::BadSheet(why) => write!(f, "cannot cut around the print: {why}"),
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
            Op::Tool(_) | Op::Spindle(_) | Op::Air(_) | Op::Origin(_) => None,
        })
        .unwrap_or([0.0, 0.0])
}

/// Adds the cut of the paths of one layer, in the order of [`order::order`], from where the head
/// is. A pass is a rapid move to the start of the path (laser off) and a cut through its other
/// points, and back to the first one if the path is closed. Over the bridges of a path, if it has
/// any, the laser is dark and the head goes on at the same speed. A path with a lead-in begins there.
fn cut(
    ops: &mut Vec<Op>,
    paths: &[&Path],
    bridges: &[tabs::Bridges],
    leads: &[Option<[f64; 2]>],
    power: u8,
    feed: f64,
    passes: u32,
) {
    for (index, reversed) in order::order(paths, head(ops)) {
        let path = paths[index];
        let mut points = path.points.clone();
        if reversed {
            points.reverse();
        }
        if path.closed {
            points.push(points[0]);
        }
        let way = tabs::pieces(&points, bridges.get(index).map_or(&[], |b| b));
        for _ in 0..passes {
            let lead = leads.get(index).copied().flatten();
            ops.push(Op::Rapid(at(lead.unwrap_or(points[0]))));
            ops.extend(lead.map(|_| Op::Feed {
                to: at(points[0]),
                power,
                feed,
            }));
            ops.extend(way.iter().map(|piece| Op::Feed {
                to: at(piece.to),
                power: if piece.over { 0 } else { power },
                feed,
            }));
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
        cut(&mut ops, &own, &[], &[], power(power_percent), feed, passes);
    }
    Ok(Toolpath { ops })
}

/// Makes the toolpath of a document: the layers that are switched on, in the order of the layers,
/// with the matrix of every object. A layer that cuts follows its curves in the order of cutting,
/// which are divided after the matrix, so the tolerance holds at any size, and leaves its images
/// out. A layer that engraves does its images and leaves its curves out. A layer with nothing to
/// do is left out.
pub fn plan_document(document: &doc::Document) -> Result<Toolpath, PlanError> {
    plan_only(document, None)
}

/// Whether an object is cut, when only some of a drawing are. The others are not cut but they are still there: they say what is
/// a hole and what a part, and a lead-in keeps away from them.
fn is_chosen(only: Option<&[doc::ObjectId]>, id: doc::ObjectId) -> bool {
    only.is_none_or(|only| only.contains(&id))
}

/// As [`plan_document`], but only of these objects, each cut as it is in the job of the whole drawing.
pub fn plan_only(
    document: &doc::Document,
    only: Option<&[doc::ObjectId]>,
) -> Result<Toolpath, PlanError> {
    let mut ops = Vec::new();
    let mut air = false;
    for layer in document.layers.iter().filter(|layer| layer.cut.enabled) {
        let before = ops.len();
        let own = document
            .objects
            .iter()
            .filter(|object| object.layer == layer.id && is_chosen(only, object.id));
        let doc::Cut {
            power_percent,
            feed,
            passes,
            ..
        } = layer.cut;
        match &layer.cut.kind {
            doc::Kind::Cut => {
                let mut ways = laser_ways(document, layer);
                ways.retain(|way| is_chosen(only, way.object));
                let paths: Vec<&Path> = ways.iter().map(|way| &way.path).collect();
                let bridges: Vec<_> = ways.iter().map(|way| way.bridges.clone()).collect();
                let leads: Vec<_> = ways.iter().map(|way| way.lead).collect();
                cut(
                    &mut ops,
                    &paths,
                    &bridges,
                    &leads,
                    power(power_percent),
                    feed,
                    passes,
                );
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
        // It changes only for a layer that does something.
        if layer.cut.air != air && ops.len() > before {
            air = layer.cut.air;
            ops.insert(before, Op::Air(air));
        }
    }
    Ok(Toolpath { ops })
}

/// A way of the beam around a curve, with its tabs.
struct LaserWay {
    object: doc::ObjectId,
    path: Path,
    /// Where its lead-in begins, if it has one.
    lead: Option<[f64; 2]>,
    bridges: tabs::Bridges,
    /// Where the layer placed tabs on its own, on the curve as it is drawn.
    automatic: Vec<[f64; 2]>,
}

/// The ways of the beam for a layer that cuts, in the order of the drawing: along the curves (see
/// [`curves`]), or beside the closed ones by half the width of the beam (see [`kerf::sides`]).
fn laser_ways(document: &doc::Document, layer: &doc::Layer) -> Vec<LaserWay> {
    let doc::Cut {
        tabs: settings,
        kerf,
        inside,
        lead,
        ..
    } = layer.cut;
    let kerf = if kerf.is_finite() { kerf.max(0.0) } else { 0.0 };
    let drawn: Vec<(&doc::Object, Vec<Path>)> = document
        .objects
        .iter()
        .filter(|object| object.layer == layer.id)
        .map(|object| {
            let flat = |path| geom::flatten_transformed(path, object.transform, "");
            (object, object.paths.iter().flat_map(flat).collect())
        })
        .collect();
    // A hole may be another object than the shape around it.
    let all: Vec<&Path> = drawn.iter().flat_map(|(_, paths)| paths).collect();
    let mut outwards = if kerf > 0.0 || lead > 0.0 {
        kerf::outwards(&all, inside)
    } else {
        vec![None; all.len()]
    }
    .into_iter();
    let kept = lead::Kept::new(if lead > 0.0 {
        cut_curves(document)
    } else {
        Vec::new()
    });
    let mut ways = Vec::new();
    for (object, paths) in &drawn {
        let gap = settings.width + kerf;
        let by_hand = object.tabs.iter().flatten().map(|&tab| {
            let tab = object.transform * tab;
            [tab.x, tab.y]
        });
        let by_hand: Vec<[f64; 2]> = by_hand.collect();
        let (moved, leads): (Vec<Path>, Vec<_>) = paths
            .iter()
            .zip(outwards.by_ref())
            .flat_map(|(path, outward)| {
                let side = outward.map_or(0.0, |outward| if outward { 0.5 } else { -0.5 });
                kerf::moved(path.clone(), side * kerf)
                    .into_iter()
                    .map(move |way| (way, outward))
            })
            .map(|(way, outward)| {
                let begun = outward.filter(|_| lead > 0.0).and_then(|outward| {
                    lead::begin(&way, outward, lead, kerf, &kept, (&by_hand, gap))
                });
                match begun {
                    Some((way, from)) => (way, Some(from)),
                    None => (way, None),
                }
            })
            .unzip();
        let outlines: Vec<_> = paths
            .iter()
            .filter(|path| path.closed)
            .map(|path| (*object, path.clone()))
            .collect();
        // The beam takes half its width from both ends of a tab.
        let bridges = tabs::bridges(&moved, &outlines, settings.count, gap);
        ways.extend(moved.into_iter().zip(leads).zip(bridges).map(
            |((path, lead), (own, bridges))| {
                let place = |&(from, to): &(f64, f64)| {
                    let at = tabs::along(&path.points, (from + to) / 2.0);
                    tabs::nearest_path(paths.iter(), at).map_or(at, |(_, at)| at)
                };
                let automatic = if own {
                    Vec::new()
                } else {
                    bridges.iter().map(place).collect()
                };
                LaserWay {
                    object: object.id,
                    path,
                    lead,
                    bridges,
                    automatic,
                }
            },
        ));
    }
    ways
}

/// The curves of the layers that cut with the laser.
fn cut_curves(document: &doc::Document) -> Vec<Path> {
    let layers = document.layers.iter();
    layers
        .filter(|layer| layer.cut.enabled && layer.cut.kind == doc::Kind::Cut)
        .flat_map(|layer| curves(document, layer.id))
        .collect()
}

/// The tabs that the layers of the laser place on their own, as [`mill::automatic_tabs`] for the
/// mill: the object, and the point on its outline.
pub fn automatic_tabs(document: &doc::Document) -> Vec<(doc::ObjectId, [f64; 2])> {
    document
        .layers
        .iter()
        .filter(|layer| {
            layer.cut.enabled && layer.cut.kind == doc::Kind::Cut && layer.cut.tabs.count > 0
        })
        .flat_map(|layer| laser_ways(document, layer))
        .flat_map(|way| way.automatic.into_iter().map(move |at| (way.object, at)))
        .collect()
}

/// A line that the beam burns, in mm of the drawing, and how wide it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Burned {
    pub kerf: f64,
    pub points: Vec<[f64; 2]>,
}

/// What the beam burns on the layers that say how wide it is or have a lead-in, to be shown on the drawing: the ways of
/// the job, broken where the laser is dark over a tab. Of all the objects, or `only` of these.
pub fn burned(document: &doc::Document, only: Option<&[doc::ObjectId]>) -> Vec<Burned> {
    let mut lines: Vec<Burned> = Vec::new();
    for layer in document.layers.iter().filter(|layer| {
        layer.cut.enabled
            && layer.cut.kind == doc::Kind::Cut
            && (layer.cut.kerf > 0.0 || layer.cut.lead > 0.0)
    }) {
        let kerf = layer.cut.kerf;
        let ways = laser_ways(document, layer).into_iter();
        for way in ways.filter(|way| is_chosen(only, way.object)) {
            let mut points = way.path.points;
            if way.path.closed {
                points.push(points[0]);
            }
            let mut line: Vec<[f64; 2]> = way.lead.into_iter().chain([points[0]]).collect();
            for piece in tabs::pieces(&points, &way.bridges) {
                if piece.over {
                    let points = std::mem::replace(&mut line, vec![piece.to]);
                    lines.push(Burned { kerf, points });
                } else {
                    line.push(piece.to);
                }
            }
            lines.push(Burned { kerf, points: line });
        }
    }
    lines.retain(|line| line.points.len() > 1);
    lines
}

/// What is particular to the plotter and to this job of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Plotter {
    pub knife: knife::Knife,
    pub frame: Option<frame::Frame>,
    pub panels: Option<Panels>,
}

/// An axis of the drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
}

/// A long job from a roll is done in panels: everything that begins in the first stretch of the
/// material, then everything in the next one, and so on. So the material is fed forwards most of
/// the time, and a slip of the rollers on the long way back and forth does not add up over the
/// whole length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Panels {
    /// The length of a panel, in mm.
    pub length: f64,
    /// The axis of the drawing along which the material is fed.
    pub along: Axis,
    /// The head starts at the end of the axis with the larger numbers, so the panels go from there.
    pub from_end: bool,
}

/// The paths in panels, from the first panel on; without panels they are one group.
///
/// Algorithm: a path belongs to the panel in which it begins along the feed. A path that lies
/// inside another (by their bounds) goes with the outermost one around it, so that a hole is
/// still cut before its shape. No path is divided, so one that is longer than a panel is done
/// whole in the panel where it begins.
fn panels<'a>(paths: &[&'a Path], panels: Option<&Panels>) -> Vec<Vec<&'a Path>> {
    let Some(panels) = panels.filter(|p| p.length.is_finite() && p.length > 0.0) else {
        return vec![paths.to_vec()];
    };
    let bounds: Vec<[f64; 4]> = paths
        .iter()
        .map(|path| {
            path.points.iter().fold(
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
            )
        })
        .collect();
    let holds = |outer: &[f64; 4], inner: &[f64; 4]| {
        outer[0] <= inner[0] && outer[1] <= inner[1] && outer[2] >= inner[2] && outer[3] >= inner[3]
    };
    let area = |b: &[f64; 4]| (b[2] - b[0]) * (b[3] - b[1]);
    let mut grouped: std::collections::BTreeMap<i64, Vec<&Path>> = Default::default();
    for (path, own) in paths.iter().zip(&bounds) {
        // The largest bounds that hold this path: its own, or those of a shape around it.
        let outermost = bounds
            .iter()
            .filter(|other| holds(other, own))
            .max_by(|a, b| area(a).total_cmp(&area(b)))
            .unwrap_or(own);
        let begins = match (panels.along, panels.from_end) {
            (Axis::X, false) => outermost[0],
            (Axis::Y, false) => outermost[1],
            (Axis::X, true) => -outermost[2],
            (Axis::Y, true) => -outermost[3],
        };
        let panel = (begins / panels.length).floor() as i64;
        grouped.entry(panel).or_default().push(path);
    }
    grouped.into_values().collect()
}

/// A job that shows how well the plotter feeds its material: a mark at the start, then `rounds`
/// times the whole length forwards and back with the tool up and another mark beside the first.
/// If the material does not slip, all the marks at the start lie in one line; how far one is off
/// is the error after that many rounds. A mark at the far end shows the length that was fed.
pub fn feed_test(length: f64, along: Axis, rounds: u32) -> Toolpath {
    /// The length of a mark and the gap between two, across the feed.
    const MARK: f64 = 10.0;
    const GAP: f64 = 2.0;
    let place = |fed: f64, across: f64| match along {
        Axis::X => at([fed, across]),
        Axis::Y => at([across, fed]),
    };
    let mut ops = Vec::new();
    let mark = |ops: &mut Vec<Op>, fed: f64, from: f64| {
        ops.push(Op::Rapid(place(fed, from)));
        ops.push(Op::Feed {
            to: place(fed, from + MARK),
            power: DOWN,
            feed: 0.0,
        });
    };
    mark(&mut ops, 0.0, 0.0);
    for round in 1..=rounds {
        if round == 1 {
            mark(&mut ops, length, 0.0);
        } else {
            ops.push(Op::Rapid(place(length, 0.0)));
        }
        mark(&mut ops, 0.0, round as f64 * (MARK + GAP));
    }
    Toolpath { ops }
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
///
/// With panels, the curves of a layer are done panel by panel along the feed of the material (see
/// [`Panels`]), and in the usual order within a panel.
pub fn plan_plot(document: &doc::Document, plotter: &Plotter) -> Result<Toolpath, PlanError> {
    let (knife, frame) = (&plotter.knife, plotter.frame.as_ref());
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
                for panel in panels(&paths, plotter.panels.as_ref()) {
                    cut(&mut ops, &panel, &[], &[], DOWN, 0.0, layer.plot.passes);
                }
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
                let panels = panels(&paths, plotter.panels.as_ref());
                let cuts: Vec<(&Path, bool)> = panels
                    .iter()
                    .scan(head(&ops), |from, panel| {
                        let order = order::order(panel, *from);
                        let cuts: Vec<(&Path, bool)> = order
                            .into_iter()
                            .map(|(index, reversed)| (panel[index], reversed))
                            .collect();
                        // The next panel begins where this one ends.
                        if let Some((path, reversed)) = cuts.last() {
                            let end = if *reversed || path.closed {
                                path.points[0]
                            } else {
                                path.points[path.points.len() - 1]
                            };
                            *from = end;
                        }
                        Some(cuts)
                    })
                    .flatten()
                    .collect();
                for (path, reversed) in cuts {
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

/// The most rings from the edge of an object to its middle. Each is an offset of the whole shape,
/// so a gap that is far too small would hold the application for minutes.
const MOST_RINGS: f64 = 2000.0;

/// The moves that fill the closed shapes of one object: a rapid to every line or ring and a cut
/// along it.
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
    if fill.rings {
        if (high[0] - low[0]).min(high[1] - low[1]) / 2.0 / fill.gap > MOST_RINGS {
            return Err(bad("the gap is too small for the size of the shape"));
        }
        let mut ops = Vec::new();
        for ring in rings::rings(&paths, fill.gap) {
            ops.push(Op::Rapid(at(ring[0])));
            ops.extend(ring[1..].iter().map(|&to| Op::Feed {
                to: at(to),
                power,
                feed,
            }));
        }
        return Ok(ops);
    }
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
            tabs: Default::default(),
            kerf: 0.0,
            inside: false,
            lead: 0.0,
            air: false,
            own: false,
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
