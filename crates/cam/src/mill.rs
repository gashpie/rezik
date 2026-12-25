//! The operations of a mill: outlines with the compensation of the tool, pockets, holes and
//! engraving, in passes down to their depth.
//!
//! Z is 0 at the top of the material and goes down into it. Every move with the tool in the
//! material is a `Feed` (its power is only "the spindle turns"); a move above it is a `Rapid` at
//! the safe height. The offsets are made by cavalier_contours (experiment E4) and then divided
//! into straight pieces within [`FLATTEN_TOLERANCE_MM`].

use crate::tabs::{Bridges, Piece, along, along_to, bridges, nearest_path, outlines, pieces};
use crate::vcarve::Area;
use crate::{PlanError, curves, order};
use cavalier_contours::core::math::Vector2;
use cavalier_contours::polyline::{
    BooleanOp, BooleanResultInfo, PlineSource, PlineSourceMut, Polyline, seg_arc_radius_and_center,
};
use cavalier_contours::shape_algorithms::{IndexedPolyline, Shape, ShapeOffsetOptions};
use doc::{Layer, LayerId, MillOperation, Object, ObjectId, Tabs};
use geom::Path;
use geom::svg::FLATTEN_TOLERANCE_MM;
use toolpath::{Op, Point, Toolpath};

/// The shape of the end of a cutter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ToolShape {
    Flat,
    Ball,
    /// A V bit with the whole angle of its point, in degrees.
    V(f64),
}

/// A cutter, as the settings of the mill have it.
#[derive(Debug, Clone, PartialEq)]
pub struct MillTool {
    pub number: u32,
    pub shape: ToolShape,
    /// In mm.
    pub diameter: f64,
    /// Along the material and down into it, in mm/min.
    pub feed: f64,
    pub plunge: f64,
    /// How deep it cuts in one pass, in mm.
    pub pass_depth: f64,
}

impl MillTool {
    /// The radius that cuts the wall at `depth`: of the cutter, or for a V bit of its point at
    /// that depth, at most the cutter.
    fn radius(&self, depth: f64) -> f64 {
        match self.shape {
            ToolShape::V(angle) => {
                (depth * (angle.to_radians() / 2.0).tan()).min(self.diameter / 2.0)
            }
            ToolShape::Flat | ToolShape::Ball => self.diameter / 2.0,
        }
    }
}

/// What is particular to the mill and to this job of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Mill {
    pub tools: Vec<MillTool>,
    /// Above the top of the material, in mm: every move between two cuts goes at this height.
    pub safe_z: f64,
    /// The axes of the machine turn the drawing over (one of them inverted, say, because y of a
    /// drawing goes down), so what goes clockwise in the toolpath goes the other way on the table.
    pub mirrored: bool,
}

impl Mill {
    /// The material must be on the right of the tool in the toolpath.
    ///
    /// With a spindle that turns clockwise (`M3`) the material is on the right of the tool on the
    /// table for climb milling and on the left for conventional milling.
    fn material_right(&self, climb: bool) -> bool {
        climb != self.mirrored
    }
}

/// The step of a pocket from one ring to the next, of the diameter of the tool.
const STEP: f64 = 0.4;
/// How far above the material the tool comes fast before it goes down into it, and a drill goes
/// out of its hole to clear the chips, in mm; and how far above the last depth a drill comes back
/// fast.
const CLEAR: f64 = 1.0;
const BACK: f64 = 0.2;
/// The spindle turns.
const ON: u8 = 255;

/// The moves, and where the tool is.
struct Moves {
    ops: Vec<Op>,
    at: Point,
    safe_z: f64,
    /// The tool that the next layer needs, and the one in the spindle. The change is written
    /// before the first move with it, so a layer that cuts nothing changes nothing.
    wanted: Option<u32>,
    held: Option<u32>,
    /// The same for the speed of the spindle; `None` is the one that the tool has in the settings.
    speed: Option<u32>,
    turning: Option<u32>,
    /// How steeply the tool of this layer goes down along its way, as a tangent; 0 is straight down.
    slope: f64,
    /// It went straight down on this layer, because there was no room for a slope.
    straight: bool,
}

impl Moves {
    fn change(&mut self) {
        if self.wanted != self.held {
            self.up();
            self.ops
                .push(Op::Tool(self.wanted.expect("a layer chose a tool")));
            self.held = self.wanted;
            self.turning = None;
        }
        if self.speed != self.turning {
            self.up();
            self.ops.push(Op::Spindle(self.speed));
            self.turning = self.speed;
        }
    }

    fn rapid(&mut self, to: Point) {
        self.change();
        self.ops.push(Op::Rapid(to));
        self.at = to;
    }

    fn feed(&mut self, to: Point, feed: f64) {
        self.change();
        self.ops.push(Op::Feed {
            to,
            power: ON,
            feed,
        });
        self.at = to;
    }

    /// Up to the safe height where the tool is.
    fn up(&mut self) {
        if self.at.z < self.safe_z {
            self.at.z = self.safe_z;
            self.ops.push(Op::Rapid(self.at));
        }
    }

    /// With a ramp, down to just above what is cut already, where the way down begins.
    fn lower(&mut self, at: [f64; 2], cut: f64, tool: &MillTool) {
        if self.slope > 0.0 && self.at.z > cut + BACK {
            self.feed(point(at, cut + BACK), tool.plunge);
        }
    }

    /// Down to `z` along the way through the points, which starts where the tool is, and back at that place: round and
    /// round when the way is closed (`round`), otherwise there and back. Nothing under `z` is cut.
    ///
    /// Algorithm: the way is as many whole rounds, or ways there and back, as the slope needs at least, so it is never
    /// steeper than asked. It goes no faster down than the tool plunges.
    fn sink(&mut self, points: &[[f64; 2]], round: bool, z: f64, tool: &MillTool) {
        let start = self.at;
        let drop = start.z - z;
        let total: f64 = points.windows(2).map(|w| distance(w[0], w[1])).sum();
        let room = total >= tool.diameter / 2.0;
        self.straight |= self.slope > 0.0 && drop > 0.0 && !room;
        if self.slope == 0.0 || drop <= 0.0 || !room {
            self.feed(point(points[0], z), tool.plunge);
            return;
        }
        let needed = drop / self.slope;
        let there = if round {
            points.to_vec()
        } else {
            first_part(points, needed / 2.0)
        };
        let mut way = there.clone();
        if !round {
            way.extend(there.iter().rev().skip(1));
        }
        let length: f64 = way.windows(2).map(|w| distance(w[0], w[1])).sum();
        let times = (needed / length - 1e-9).ceil().max(1.0);
        let slope = drop / (times * length);
        let feed = tool
            .feed
            .min(tool.plunge * (1.0 + slope * slope).sqrt() / slope);
        let mut gone = 0.0;
        for _ in 0..times as usize {
            for w in way.windows(2) {
                gone += distance(w[0], w[1]);
                self.feed(point(w[1], (start.z - gone * slope).max(z)), feed);
            }
        }
        // The sum of the pieces is off by a rounding.
        if self.at.z != z {
            self.at.z = z;
            if let Some(Op::Feed { to, .. }) = self.ops.last_mut() {
                to.z = z;
            }
        }
    }

    /// Up, over to `[x, y]` at the safe height, and fast down to just above the material.
    fn over(&mut self, to: [f64; 2]) {
        self.up();
        if self.at.x != to[0] || self.at.y != to[1] {
            self.rapid(point(to, self.safe_z));
        }
        let clear = CLEAR.min(self.safe_z);
        if self.at.z > clear {
            self.rapid(point(to, clear));
        }
    }
}

fn point(p: [f64; 2], z: f64) -> Point {
    Point {
        x: p[0],
        y: p[1],
        z,
    }
}

/// The beginning of a way, as long as this or all of it.
fn first_part(points: &[[f64; 2]], length: f64) -> Vec<[f64; 2]> {
    let mut part = vec![points[0]];
    let mut left = length;
    for w in points.windows(2) {
        let piece = distance(w[0], w[1]);
        if piece >= left {
            let t = left / piece;
            part.push([
                w[0][0] + (w[1][0] - w[0][0]) * t,
                w[0][1] + (w[1][1] - w[0][1]) * t,
            ]);
            break;
        }
        part.push(w[1]);
        left -= piece;
    }
    part
}

/// The heights of the passes down to `depth`, each at most `pass` below the last, as Z.
fn levels(depth: f64, pass: f64) -> Vec<f64> {
    let count = (depth / pass - 1e-9).ceil().max(1.0) as usize;
    (1..=count)
        .map(|k| -(depth * k as f64 / count as f64))
        .collect()
}

/// Makes the toolpath of a document for a mill: the layers that are switched on for it, in the
/// order of the layers. A tool change (`Op::Tool`) comes before the first move, and before the
/// first move of a layer that names another tool than the one in the spindle.
///
/// - An outline (outside, inside) goes around the closed shapes of the layer at the radius of the
///   tool; a shape inside another is a hole of it. The direction, there and in a pocket, is that of
///   conventional or climb milling, as the layer says (see [`Mill::mirrored`]).
/// - With dogbones the tool also goes from the outline or the wall of a pocket into every inside
///   corner, until its edge is at the corner, and back.
/// - On the line and engraving follow the curves as they are.
/// - A pocket takes the closed shapes as areas with islands and cuts rings from the middle out.
/// - Carving goes with a V bit as deep as the shape is wide (see [`carve`]).
/// - Drilling goes down in the middle of every closed shape, a pass at a time, out of the hole
///   after each to clear the chips.
///
/// Inner shapes are cut before the ones around them, as on the laser, and the passes of one path
/// one after another, deeper each time. Tabs leave bridges on closed paths in the passes that are
/// deeper than the depth less their height: as many as the layer says, evenly, or where an object
/// has them by hand.
///
/// - With a ramp the tool goes down along its way and not straight ([`Moves::sink`]).
/// - With a finishing pass the walls are first cut that much too far, and then once more at their place at the
///   full depth.
pub fn plan_mill(document: &doc::Document, mill: &Mill) -> Result<Toolpath, PlanError> {
    plan_noting(document, mill).map(|(toolpath, _)| toolpath)
}

/// The curves of a layer that are cut, when `only` some of its objects are.
///
/// An area is cut with the islands in it, also when only its outline was chosen, and an island alone is no area.
fn chosen_paths(document: &doc::Document, layer: &Layer, only: Option<&[ObjectId]>) -> Vec<Path> {
    let areas = matches!(
        layer.mill.operation,
        MillOperation::Pocket | MillOperation::VCarve
    );
    let of = |object: &&Object| object.layer == layer.id;
    let (chosen, paths): (Vec<bool>, Vec<Path>) = document
        .objects
        .iter()
        .filter(of)
        .flat_map(|object| {
            let chosen = crate::is_chosen(only, object.id);
            let flat = |path| geom::flatten_transformed(path, object.transform, "");
            object
                .paths
                .iter()
                .flat_map(flat)
                .map(move |path| (chosen, path))
        })
        .unzip();
    if only.is_none() {
        return paths;
    }
    let around = order::around(&paths.iter().collect::<Vec<_>>());
    let taken: Vec<bool> = (0..paths.len())
        .map(|k| {
            if !areas {
                return chosen[k];
            }
            // The area is the closest path around an island.
            let outline = match around[k].len() % 2 {
                0 => Some(k),
                _ => around[k].iter().copied().max_by_key(|&j| around[j].len()),
            };
            outline.is_some_and(|k| chosen[k])
        })
        .collect();
    let mut taken = taken.into_iter();
    paths
        .into_iter()
        .filter(|_| taken.next() == Some(true))
        .collect()
}

/// The toolpath, and the layers with a ramp where the tool has to go straight down somewhere.
pub fn plan_noting(
    document: &doc::Document,
    mill: &Mill,
) -> Result<(Toolpath, Vec<LayerId>), PlanError> {
    plan_only(document, mill, None)
}

/// As [`plan_noting`], but only of these objects, each cut as it is in the job of the whole drawing.
pub fn plan_only(
    document: &doc::Document,
    mill: &Mill,
    only: Option<&[ObjectId]>,
) -> Result<(Toolpath, Vec<LayerId>), PlanError> {
    let bad = |why: String| PlanError::BadMill(why);
    if !(mill.safe_z.is_finite() && mill.safe_z > 0.0) {
        return Err(bad("the safe height must be above the material".to_string()));
    }
    let mut moves = Moves {
        ops: Vec::new(),
        at: point([0.0, 0.0], mill.safe_z),
        safe_z: mill.safe_z,
        wanted: None,
        held: None,
        speed: None,
        turning: None,
        slope: 0.0,
        straight: false,
    };
    let mut straight = Vec::new();
    let used = |layer: &&Layer| {
        let mut objects = document.objects.iter();
        layer.mill.enabled
            && (only.is_none()
                || objects.any(|o| o.layer == layer.id && crate::is_chosen(only, o.id)))
    };
    for layer in document.layers.iter().filter(used) {
        let settings = &layer.mill;
        let tool = mill
            .tools
            .iter()
            .find(|tool| tool.number == settings.tool)
            .ok_or_else(|| {
                bad(format!(
                    "the layer {:?} names the tool {}, which the mill does not have",
                    layer.name, settings.tool
                ))
            })?;
        if !(settings.depth.is_finite() && settings.depth > 0.0) {
            return Err(bad(format!(
                "the depth of the layer {:?} must be more than 0",
                layer.name
            )));
        }
        // The cutting values of the layer come before those of the tool.
        let tool = &match settings.cutting {
            Some(own) => MillTool {
                feed: own.feed,
                plunge: own.plunge,
                pass_depth: own.pass_depth,
                ..tool.clone()
            },
            None => tool.clone(),
        };
        if !(tool.pass_depth > 0.0 && tool.diameter > 0.0 && tool.feed > 0.0 && tool.plunge > 0.0) {
            return Err(bad(format!("the tool {} cannot cut", tool.number)));
        }
        if !(0.0..=45.0).contains(&settings.ramp) {
            return Err(bad(format!(
                "the ramp of the layer {:?} must be from 0 to 45 degrees",
                layer.name
            )));
        }
        if !(0.0..=tool.diameter / 2.0).contains(&settings.finish) {
            return Err(bad(format!(
                "the finishing pass of the layer {:?} must take from 0 to half of the tool",
                layer.name
            )));
        }
        moves.slope = settings.ramp.to_radians().tan();
        moves.straight = false;
        let paths = chosen_paths(document, layer, only);
        moves.wanted = Some(tool.number);
        moves.speed = settings.cutting.map(|own| own.rpm);
        let levels = levels(settings.depth, tool.pass_depth);
        let radius = tool.radius(settings.depth);
        let right = mill.material_right(settings.climb);
        match settings.operation {
            MillOperation::Engrave => {
                let cuts = Cuts {
                    bridges: vec![Vec::new(); paths.len()],
                    ways: paths,
                };
                contours(&mut moves, &cuts, tool, &levels, None);
            }
            MillOperation::On | MillOperation::Outside | MillOperation::Inside => {
                let gap = settings.tabs.width + 2.0 * radius;
                let on = settings.operation == MillOperation::On;
                let mut outlines = outlines(document, layer);
                // The sides of the shapes are those that they have in the whole drawing. On the line there are none.
                let paths = if on {
                    outlines.retain(|(object, _)| crate::is_chosen(only, object.id));
                    paths
                } else {
                    curves(document, layer.id)
                };
                let with_bridges = |ways: Vec<Path>| {
                    let bridges = bridges(&ways, &outlines, settings.tabs.count, gap);
                    // The way around a shape comes nearer to it than to any other one.
                    let wanted = |way: &Path| {
                        let to = |p: [f64; 2], only: Option<&[ObjectId]>| {
                            let mine = outlines
                                .iter()
                                .filter(|(o, _)| crate::is_chosen(only, o.id));
                            nearest_path(mine.map(|(_, path)| path), p)
                                .map_or(f64::INFINITY, |(_, at)| distance(at, p))
                        };
                        let near = |&p: &[f64; 2]| to(p, only) <= to(p, None) + 1e-6;
                        on || only.is_none() || way.points.iter().any(near)
                    };
                    let (ways, bridges) = ways
                        .into_iter()
                        .zip(bridges)
                        .filter(|(way, _)| wanted(way))
                        .map(|(way, (_, marks))| (way, marks))
                        .unzip();
                    Cuts { ways, bridges }
                };
                let walls = settings.finish > 0.0 && !on;
                let finish = if walls { settings.finish } else { 0.0 };
                let cuts = with_bridges(ways(layer, paths.clone(), radius + finish, right));
                contours(&mut moves, &cuts, tool, &levels, Some(&settings.tabs));
                if walls {
                    let last = with_bridges(ways(layer, paths, radius, right));
                    finishing(
                        &mut moves,
                        &last,
                        &cuts,
                        tool,
                        &levels,
                        &settings.tabs,
                        finish,
                        gap,
                    );
                }
            }
            MillOperation::Pocket => {
                if overlap(&paths) {
                    return Err(crossed(layer));
                }
                let first = radius + settings.finish;
                let rings = rings(&paths, first, STEP * 2.0 * radius, settings.dogbones, right);
                pocket(&mut moves, &paths, &rings, tool, &levels, radius);
                if settings.finish > 0.0 {
                    let none = |ways: Vec<Path>| Cuts {
                        bridges: vec![Vec::new(); ways.len()],
                        ways,
                    };
                    let last = none(ways(layer, paths, radius, right));
                    let rings = none(rings.into_iter().map(closed).collect());
                    let tabs = Tabs::default();
                    finishing(
                        &mut moves,
                        &last,
                        &rings,
                        tool,
                        &levels,
                        &tabs,
                        settings.finish,
                        0.0,
                    );
                }
            }
            MillOperation::VCarve => {
                let ToolShape::V(angle) = tool.shape else {
                    return Err(bad(format!(
                        "the layer {:?} is carved, and that needs a V bit",
                        layer.name
                    )));
                };
                if overlap(&paths) || paths.iter().any(crosses_itself) {
                    return Err(crossed(layer));
                }
                carve(&mut moves, &paths, tool, angle, settings.depth, right).map_err(|()| {
                    bad(format!(
                        "the layer {:?} has a floor that is too wide for a V bit: clear it with a pocket on another layer",
                        layer.name
                    ))
                })?;
            }
            MillOperation::Drill => drill(&mut moves, &paths, tool, &levels),
        }
        if moves.straight {
            straight.push(layer.id);
        }
    }
    moves.up();
    Ok((Toolpath { ops: moves.ops }, straight))
}

/// Ways of the middle of the tool, and the bridges on each of them.
struct Cuts {
    ways: Vec<Path>,
    bridges: Vec<Bridges>,
}

/// The ways of the middle of the tool for an operation along the curves of a layer: around their
/// areas at the radius of the tool, outside or inside as the wall of a pocket is, or the curves as they are.
fn ways(layer: &Layer, paths: Vec<Path>, radius: f64, material_right: bool) -> Vec<Path> {
    let settings = &layer.mill;
    let outside = settings.operation == MillOperation::Outside;
    if matches!(
        settings.operation,
        MillOperation::On | MillOperation::Engrave
    ) {
        return paths;
    }
    let shape = areas(&paths);
    let offset = shape.parallel_offset(
        if outside { -radius } else { radius },
        &ShapeOffsetOptions::default(),
    );
    offset
        .ccw_plines
        .iter()
        .chain(&offset.cw_plines)
        .map(|p| {
            let mut points = flatten(&p.polyline);
            if settings.dogbones {
                points = dogbones(&points, &shape, radius, outside);
            }
            // The offset has the material on its left outside a part and on its right inside.
            if outside == material_right {
                points.reverse();
            }
            closed(points)
        })
        .collect()
}

/// The tabs that the layers place on their own: the object, and the point on its outline. Those
/// placed by hand are in the objects.
pub fn automatic_tabs(document: &doc::Document, mill: &Mill) -> Vec<(ObjectId, [f64; 2])> {
    let mut tabs = Vec::new();
    for layer in document.layers.iter().filter(|layer| {
        layer.mill.enabled
            && matches!(
                layer.mill.operation,
                MillOperation::On | MillOperation::Outside | MillOperation::Inside
            )
    }) {
        let settings = &layer.mill;
        let Some(tool) = mill.tools.iter().find(|tool| tool.number == settings.tool) else {
            continue;
        };
        let radius = tool.radius(settings.depth);
        let right = mill.material_right(settings.climb);
        let finish = match settings.operation {
            MillOperation::On => 0.0,
            _ => settings.finish,
        };
        let ways = ways(layer, curves(document, layer.id), radius + finish, right);
        let gap = settings.tabs.width + 2.0 * radius;
        let outlines = outlines(document, layer);
        let bridges = bridges(&ways, &outlines, settings.tabs.count, gap);
        for (way, (own, marks)) in ways.iter().zip(bridges) {
            if own {
                continue;
            }
            for (from, to) in marks {
                let at = along(&way.points, (from + to) / 2.0);
                if let Some((k, at)) = nearest_path(outlines.iter().map(|(_, path)| path), at) {
                    tabs.push((outlines[k].0.id, at));
                }
            }
        }
    }
    tabs
}

fn closed(points: Vec<[f64; 2]>) -> Path {
    Path {
        layer: String::new(),
        points,
        closed: true,
    }
}

/// The closed paths as areas: a path inside an odd number of others is a hole (clockwise), the
/// others are filled (counter clockwise).
pub(crate) fn areas(paths: &[Path]) -> Shape<f64> {
    let plines: Vec<Polyline> = paths
        .iter()
        .filter(|path| path.closed && path.points.len() > 2)
        .map(|path| {
            let mut pline = Polyline::new_closed();
            for p in &path.points {
                pline.add(p[0], p[1], 0.0);
            }
            pline
        })
        .collect();
    let plines: Vec<Polyline> = plines
        .iter()
        .enumerate()
        .map(|(k, pline)| {
            let first = pline.at(0).pos();
            let depth = plines
                .iter()
                .enumerate()
                .filter(|(j, other)| *j != k && other.winding_number(first) != 0)
                .count();
            let hole = depth % 2 == 1;
            let counter_clockwise = pline.area() > 0.0;
            let mut pline = pline.clone();
            if hole == counter_clockwise {
                pline.invert_direction_mut();
            }
            pline
        })
        .collect();
    Shape::from_plines(plines)
}

fn crossed(layer: &Layer) -> PlanError {
    PlanError::BadMill(format!(
        "the shapes of the layer {:?} overlap, so what is inside is not clear: join them in the drawing, or put them on layers of their own",
        layer.name
    ))
}

/// Two of the closed paths overlap, and none of them is a hole in the other one.
fn overlap(paths: &[Path]) -> bool {
    let shapes: Vec<(Polyline, [f64; 4])> = paths
        .iter()
        .filter(|path| path.closed && path.points.len() > 2)
        .map(|path| {
            let mut pline = Polyline::new_closed();
            for p in &path.points {
                pline.add(p[0], p[1], 0.0);
            }
            let pline = pline.remove_repeat_pos(1e-5).unwrap_or(pline);
            (pline, order::bounds(path))
        })
        .collect();
    shapes.iter().enumerate().any(|(k, (one, a))| {
        shapes[k + 1..].iter().any(|(other, b)| {
            if a[0] >= b[2] || b[0] >= a[2] || a[1] >= b[3] || b[1] >= a[3] {
                return false;
            }
            let both = one.boolean(other, BooleanOp::And);
            // Not those that only touch.
            matches!(both.result_info, BooleanResultInfo::Intersected)
                && both
                    .pos_plines
                    .iter()
                    .map(|p| p.pline.area().abs())
                    .sum::<f64>()
                    > 0.01
        })
    })
}

/// A piece of the closed path crosses another one, and does not only touch it.
fn crosses_itself(path: &Path) -> bool {
    let points = &path.points;
    let mut pieces: Vec<[[f64; 2]; 2]> = (0..points.len())
        .map(|k| [points[k], points[(k + 1) % points.len()]])
        .collect();
    let low = |piece: &[[f64; 2]; 2]| piece[0][0].min(piece[1][0]);
    pieces.sort_by(|a, b| low(a).total_cmp(&low(b)));
    // How far a point is on the left of a piece.
    let left = |[a, b]: [[f64; 2]; 2], p: [f64; 2]| {
        ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / distance(a, b).max(1e-12)
    };
    let apart = |piece, [a, b]: [[f64; 2]; 2]| {
        let (a, b) = (left(piece, a), left(piece, b));
        a.min(b) < -1e-3 && a.max(b) > 1e-3
    };
    path.closed
        && pieces.iter().enumerate().any(|(k, &one)| {
            let high = one[0][0].max(one[1][0]);
            pieces[k + 1..]
                .iter()
                .take_while(|other| low(other) < high)
                .any(|&other| apart(one, other) && apart(other, one))
        })
}

/// The points of a closed polyline with its arcs divided into straight pieces, the first point
/// not repeated at the end.
pub(crate) fn flatten(pline: &Polyline) -> Vec<[f64; 2]> {
    let mut points = Vec::new();
    for (a, b) in pline.iter_segments() {
        points.push([a.x, a.y]);
        if a.bulge_is_zero() {
            continue;
        }
        let (radius, center) = seg_arc_radius_and_center(a, b);
        let sweep = 4.0 * a.bulge.atan();
        let start = (a.y - center.y).atan2(a.x - center.x);
        // The most a piece may turn so that it stays within the tolerance of the arc.
        let most = 2.0
            * (1.0 - FLATTEN_TOLERANCE_MM / radius)
                .clamp(-1.0, 1.0)
                .acos();
        let pieces = (sweep.abs() / most.max(1e-6)).ceil().max(1.0) as usize;
        for k in 1..pieces {
            let angle = start + sweep * k as f64 / pieces as f64;
            points.push([
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            ]);
        }
    }
    points
}

/// The turns of an outline that are corners to clear, in degrees: a smaller one is a piece of a curve
/// or leaves next to nothing, and in a sharper corner the tool would cut away more than the corner.
const CORNERS: std::ops::RangeInclusive<f64> = 30.0..=135.0;

/// The way of the tool around the areas (`outside`) or in them, with a way into every inside corner
/// and back: along the middle of the corner until the edge of the tool is at its point. A corner
/// that the way does not come to, because the tool does not fit there, is left.
fn dogbones(way: &[[f64; 2]], shape: &Shape<f64>, radius: f64, outside: bool) -> Vec<[f64; 2]> {
    // Where the way turns at a corner, and where the tool goes from there.
    let mut corners: Vec<([f64; 2], [f64; 2])> = Vec::new();
    for pline in shape.ccw_plines.iter().chain(&shape.cw_plines) {
        let mut points: Vec<[f64; 2]> =
            pline.polyline.iter_vertexes().map(|v| [v.x, v.y]).collect();
        points.dedup_by(|a, b| distance(*a, *b) < 1e-9);
        if points.len() > 1 && distance(points[0], points[points.len() - 1]) < 1e-9 {
            points.pop();
        }
        for (k, &corner) in points.iter().enumerate() {
            let before = points[(k + points.len() - 1) % points.len()];
            let after = points[(k + 1) % points.len()];
            let (a, b) = (distance(before, corner), distance(corner, after));
            let from = [(corner[0] - before[0]) / a, (corner[1] - before[1]) / a];
            let to = [(after[0] - corner[0]) / b, (after[1] - corner[1]) / b];
            // The area is on the left of its outline, so the tool in it turns left in its corners.
            let left = from[0] * to[1] - from[1] * to[0];
            let turn =
                (if outside { -left } else { left }).atan2(from[0] * to[0] + from[1] * to[1]);
            if !CORNERS.contains(&turn.to_degrees()) {
                continue;
            }
            let middle = [to[0] - from[0], to[1] - from[1]];
            let length = middle[0].hypot(middle[1]);
            let at = |far: f64| {
                [
                    corner[0] + middle[0] / length * far,
                    corner[1] + middle[1] / length * far,
                ]
            };
            corners.push((at(radius / (turn / 2.0).cos()), at(radius)));
        }
    }
    let mut points = Vec::with_capacity(way.len());
    for &p in way {
        points.push(p);
        if let Some((_, into)) = corners.iter().find(|(turn, _)| distance(*turn, p) < 1e-3) {
            points.extend([*into, p]);
        }
    }
    points
}

/// The cuts of paths that the middle of the tool follows: in the order of cutting, each in all its
/// passes, with the bridges of each path when there are tabs. A closed path goes round and back to its start, and stays down for the next pass; an
/// open one goes up and back to its start.
///
/// With a ramp a closed path without bridges goes down all the time, one or more rounds for a pass, and is made
/// flat by a round at the last depth. So no pass takes more than its depth.
fn contours(moves: &mut Moves, cuts: &Cuts, tool: &MillTool, levels: &[f64], tabs: Option<&Tabs>) {
    let refs: Vec<&Path> = cuts.ways.iter().collect();
    let from = [moves.at.x, moves.at.y];
    let depth = -levels.last().copied().unwrap_or(0.0);
    for (index, reversed) in order::order(&refs, from) {
        let path = refs[index];
        let mut points = path.points.clone();
        if reversed {
            points.reverse();
        }
        if path.closed {
            points.push(points[0]);
        }
        let marks = &cuts.bridges[index][..];
        let top = tabs.map_or(f64::NEG_INFINITY, |tabs| -(depth - tabs.height));
        let way = pieces(&points, marks);
        let round =
            |level: f64| moves.slope > 0.0 && path.closed && (marks.is_empty() || level >= top);
        let round: Vec<bool> = levels.iter().map(|&level| round(level)).collect();
        for (k, &level) in levels.iter().enumerate() {
            if k == 0 || !path.closed {
                moves.over(points[0]);
                let cut = if k == 0 { 0.0 } else { levels[k - 1] };
                moves.lower(points[0], cut, tool);
            }
            if round[k] {
                moves.sink(&points, true, level, tool);
            }
            if !round[k] || round.get(k + 1) != Some(&true) {
                follow(moves, points[0], &way, level, top, tool);
            }
        }
        moves.up();
    }
}

/// The last pass along the walls at the full depth, which takes what the cuts left at them.
///
/// Algorithm: the tool goes down in the cut that is there, beside the middle of the longest piece without a
/// bridge, and from there to the wall. The bridges are where the cuts have theirs. A way that the cuts do not go along
/// everywhere, as in a neck that is as wide as the tool, is cut in passes as if there were no finishing.
#[allow(clippy::too_many_arguments)]
fn finishing(
    moves: &mut Moves,
    last: &Cuts,
    cuts: &Cuts,
    tool: &MillTool,
    levels: &[f64],
    tabs: &Tabs,
    finish: f64,
    gap: f64,
) {
    let depth = -levels.last().copied().unwrap_or(0.0);
    let refs: Vec<&Path> = last.ways.iter().collect();
    for (index, _) in order::order(&refs, [moves.at.x, moves.at.y]) {
        let way = &last.ways[index];
        let [x0, y0, x1, y1] = order::bounds(way);
        let beside: Vec<usize> = (0..cuts.ways.len())
            .filter(|&k| {
                let [a0, b0, a1, b1] = order::bounds(&cuts.ways[k]);
                let far = 2.0 * finish;
                a0 <= x1 + far && a1 >= x0 - far && b0 <= y1 + far && b1 >= y0 - far
            })
            .collect();
        let to_cut = |p: [f64; 2]| {
            let ways = beside.iter().map(|&k| &cuts.ways[k]);
            let (_, at) = nearest_path(ways, p)?;
            // At a corner of 90 degrees the ways are 1.41 times as far from each other.
            (distance(at, p) <= 1.5 * finish + 0.01).then_some(at)
        };
        let count = way.points.len();
        let along_cuts = (0..count).all(|k| {
            let (a, b) = (way.points[k], way.points[(k + 1) % count]);
            let steps = (distance(a, b) / finish.max(0.2)).ceil().max(1.0) as usize;
            (0..steps).all(|j| {
                let t = j as f64 / steps as f64;
                to_cut([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]).is_some()
            })
        });
        // The middles of the bridges of the cuts, on this way.
        let place = |points: &[[f64; 2]], p: [f64; 2]| {
            let (k, at) = nearest(points, p);
            along_to(points, k) + distance(points[k], at)
        };
        let middles_of = |way: &Path, bridges: &Bridges| -> Vec<[f64; 2]> {
            let length = along_to(&way.points, way.points.len());
            let middles = bridges.iter().map(|(from, to)| (from + to) / 2.0);
            middles
                .filter(|middle| (0.0..length).contains(middle))
                .map(|middle| along(&way.points, middle))
                .collect()
        };
        let mut middles: Vec<[f64; 2]> = beside
            .iter()
            .flat_map(|&k| middles_of(&cuts.ways[k], &cuts.bridges[k]))
            // Of another way that is near only somewhere.
            .filter_map(|p| {
                let at = nearest(&way.points, p).1;
                (distance(at, p) <= 1.5 * finish + 0.01).then_some(at)
            })
            .collect();
        if !along_cuts {
            // Where the cuts did not come it has its own too, but none in the place of one that stands there already.
            for own in middles_of(way, &last.bridges[index]) {
                if middles.iter().all(|&p| distance(p, own) > gap) {
                    middles.push(own);
                }
            }
        }
        let length = along_to(&way.points, count);
        let mut points = way.points.clone();
        if !middles.is_empty() {
            let mut places: Vec<f64> = middles.iter().map(|&p| place(&points, p)).collect();
            places.sort_by(f64::total_cmp);
            let gaps = (0..places.len()).map(|k| {
                let next = places.get(k + 1).copied().unwrap_or(places[0] + length);
                (places[k], next)
            });
            let (from, to) = gaps
                .max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))
                .expect("there is a bridge");
            let start = along(&points, ((from + to) / 2.0) % length);
            points = rotated(&points, nearest(&points, start));
        }
        let marks: Bridges = middles
            .iter()
            .map(|&p| place(&points, p))
            .map(|middle| (middle - gap / 2.0, middle + gap / 2.0))
            .collect();
        if !along_cuts {
            let alone = Cuts {
                ways: vec![closed(points)],
                bridges: vec![marks],
            };
            contours(moves, &alone, tool, levels, Some(tabs));
            continue;
        }
        let start = points[0];
        points.push(start);
        let beside = to_cut(start).unwrap_or(start);
        moves.over(beside);
        moves.feed(point(beside, -depth), tool.plunge);
        let top = -(depth - tabs.height);
        follow(moves, start, &pieces(&points, &marks), -depth, top, tool);
        moves.feed(point(beside, -depth), tool.feed);
        moves.up();
    }
}

pub(crate) fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// One pass along the pieces of a way at `level`, from where the tool stands above its start. Over a
/// bridge the tool is at `top` when the level is below it.
fn follow(
    moves: &mut Moves,
    start: [f64; 2],
    way: &[Piece],
    level: f64,
    top: f64,
    tool: &MillTool,
) {
    let mut at = start;
    let mut z = None;
    let height_of = |piece: &Piece| {
        if piece.over && level < top {
            top
        } else {
            level
        }
    };
    for (k, piece) in way.iter().enumerate() {
        let height = height_of(piece);
        // Down to the first height of the pass, slowly, and up and down at the ends of a bridge.
        if z != Some(height) {
            let level = way[k..].iter().take_while(|next| height_of(next) == height);
            let points: Vec<_> = [at].into_iter().chain(level.map(|next| next.to)).collect();
            moves.sink(&points, false, height, tool);
            z = Some(height);
        }
        moves.feed(point(piece.to, height), tool.feed);
        at = piece.to;
    }
}

/// The rings of a pocket from the middle out to the one that is `first` from the walls, with the material that is still there on the right of
/// the tool or on its left, and with `corners` the ways into the inside corners of the walls. They are `step` apart.
fn rings(
    paths: &[Path],
    first: f64,
    step: f64,
    corners: bool,
    material_right: bool,
) -> Vec<Vec<[f64; 2]>> {
    let shape = areas(paths);
    let options = ShapeOffsetOptions::default();
    let mut rings: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut offset = first;
    loop {
        // From the shape as it is, not from the last ring, so that no error adds up.
        let ring = shape.parallel_offset(offset, &options);
        // A hole alone would grow without an end.
        if ring.ccw_plines.is_empty() {
            break;
        }
        // Only the ring at the wall comes to the corners.
        let corners = corners && rings.is_empty();
        rings.extend(ring.ccw_plines.iter().chain(&ring.cw_plines).map(|p| {
            let mut points = flatten(&p.polyline);
            if corners {
                points = dogbones(&points, &shape, first, false);
            }
            // The offset has the wall on its right.
            if !material_right {
                points.reverse();
            }
            points
        }));
        offset += step;
    }
    rings.reverse();
    rings
}

/// Cuts the rings of a pocket, each pass deeper. From one ring the tool goes to the next one in the
/// material when the straight way between them keeps the radius from every wall; otherwise it goes
/// up and over.
fn pocket(
    moves: &mut Moves,
    paths: &[Path],
    rings: &[Vec<[f64; 2]>],
    tool: &MillTool,
    levels: &[f64],
    radius: f64,
) {
    let shape = areas(paths);
    let walls: Vec<&Polyline> = shape
        .ccw_plines
        .iter()
        .chain(&shape.cw_plines)
        .map(|p| &p.polyline)
        .collect();
    // With a ramp the tool goes down in a ring that is long enough for it, and not in a tiny one in the middle, which
    // comes right after.
    let mut rings: Vec<&Vec<[f64; 2]>> = rings.iter().collect();
    let tiny = |ring: &[[f64; 2]]| along_to(ring, ring.len()) < tool.diameter;
    let mut k = 0;
    while moves.slope > 0.0 && k < rings.len() {
        k += 1;
        if !tiny(rings[k - 1]) {
            continue;
        }
        let from = rings[k - 1][0];
        let around = (k..rings.len())
            .find(|&j| !tiny(rings[j]) && clear(&walls, from, nearest(rings[j], from).1, radius));
        if let Some(j) = around {
            let ring = rings.remove(j);
            rings.insert(k - 1, ring);
            k += 1;
        }
    }
    let mut cut = 0.0;
    for &level in levels {
        let mut first = true;
        for ring in &rings {
            let here = [moves.at.x, moves.at.y];
            let start = nearest(ring, here);
            let mut points = rotated(ring, start);
            points.push(points[0]);
            let near = !first && clear(&walls, here, points[0], radius);
            if !near {
                moves.over(points[0]);
                moves.lower(points[0], cut, tool);
                moves.sink(&points, true, level, tool);
            }
            // After a plunge the tool stands on the first point already.
            for &p in &points[usize::from(!near)..] {
                moves.feed(point(p, level), tool.feed);
            }
            first = false;
        }
        moves.up();
        cut = level;
    }
}

/// The height of what may stay between two ways of a V bit on the floor of a shape that is wider than it may cut, in mm.
const RIDGE: f64 = 0.1;
/// The most rings of such a floor: more would take longer to make, and to cut, than anybody wants.
const MOST_FLOOR_RINGS: f64 = 500.0;

/// Carves the closed shapes with a V bit (see [`crate::vcarve`]), one area after another, the nearest next. Where an area is wider
/// than the bit may cut, its floor is cut in rings, so close that hardly anything stays between them.
/// An error is a floor that is too wide.
fn carve(
    moves: &mut Moves,
    paths: &[Path],
    tool: &MillTool,
    angle: f64,
    depth: f64,
    material_right: bool,
) -> Result<(), ()> {
    let slope = (angle.to_radians() / 2.0).tan();
    let depth = depth.min(tool.diameter / 2.0 / slope);
    let shape = areas(paths);
    let points = |plines: &[IndexedPolyline<f64>]| -> Vec<Vec<[f64; 2]>> {
        plines.iter().map(|p| flatten(&p.polyline)).collect()
    };
    let mut areas = Area::of(
        points(&shape.ccw_plines),
        points(&shape.cw_plines),
        depth * slope,
    );
    let levels = levels(depth, tool.pass_depth);
    let wide = depth * slope + MOST_FLOOR_RINGS * 2.0 * RIDGE * slope;
    let floor = shape.parallel_offset(wide, &ShapeOffsetOptions::default());
    if !floor.ccw_plines.is_empty() {
        return Err(());
    }
    while !areas.is_empty() {
        let here = [moves.at.x, moves.at.y];
        let far = |area: &Area| distance(here, area.outlines[0][0]);
        let nearest = (0..areas.len())
            .min_by(|&a, &b| far(&areas[a]).total_cmp(&far(&areas[b])))
            .expect("there is one");
        let area = areas.swap_remove(nearest);
        let outlines: Vec<Path> = area.outlines.iter().cloned().map(closed).collect();
        let mut done = 0.0;
        for (k, &level) in levels.iter().enumerate() {
            let radius = -level * slope;
            let ways = area.ways(radius, done);
            if ways.is_empty() {
                break;
            }
            // Only the last pass leaves the floor.
            let step = if k + 1 == levels.len() {
                (2.0 * RIDGE * slope).min(radius)
            } else {
                radius
            };
            let floor = rings(&outlines, radius + step, step, false, material_right);
            pocket(moves, &outlines, &floor, tool, &[level], radius);
            for way in ways {
                let height = |p: &[f64; 3]| point([p[0], p[1]], -p[2] / slope);
                moves.over([way[0][0], way[0][1]]);
                moves.feed(height(&way[0]), tool.plunge);
                for to in way[1..].iter().map(height) {
                    let (from, down) = (moves.at, moves.at.z - to.z);
                    let length = (to.x - from.x).hypot(to.y - from.y).hypot(down);
                    // It goes no faster down than the tool plunges.
                    let feed = if down > 0.0 {
                        tool.feed.min(tool.plunge * length / down)
                    } else {
                        tool.feed
                    };
                    moves.feed(to, feed);
                }
                moves.up();
            }
            done = radius;
        }
    }
    Ok(())
}

/// Where on the closed ring the tool comes nearest to `to`: the piece and the point on it.
pub(crate) fn nearest(ring: &[[f64; 2]], to: [f64; 2]) -> (usize, [f64; 2]) {
    let mut best = (0, ring[0], f64::INFINITY);
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let length = d[0] * d[0] + d[1] * d[1];
        let t = if length > 0.0 {
            (((to[0] - a[0]) * d[0] + (to[1] - a[1]) * d[1]) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let p = [a[0] + d[0] * t, a[1] + d[1] * t];
        let far = distance(p, to);
        if far < best.2 {
            best = (k, p, far);
        }
    }
    (best.0, best.1)
}

/// The ring starting at a point on its piece `k`, round to the same point (not repeated).
pub(crate) fn rotated(ring: &[[f64; 2]], (k, start): (usize, [f64; 2])) -> Vec<[f64; 2]> {
    let mut points = vec![start];
    points.extend((1..=ring.len()).map(|j| ring[(k + j) % ring.len()]));
    points.dedup();
    if points.len() > 1 && points.last() == Some(&start) {
        points.pop();
    }
    points
}

/// The straight way from `a` to `b` keeps the radius from every wall, looked at every tenth of a
/// millimetre.
fn clear(walls: &[&Polyline], a: [f64; 2], b: [f64; 2], radius: f64) -> bool {
    let steps = (distance(a, b) / 0.1).ceil().max(1.0) as usize;
    (0..=steps).all(|k| {
        let t = k as f64 / steps as f64;
        let p = Vector2::new(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
        walls.iter().all(|wall| {
            wall.closest_point(p, 1e-9)
                .is_none_or(|c| c.distance >= radius - 1e-6)
        })
    })
}

/// A hole in the middle of the bounds of every closed path, the nearest next.
fn drill(moves: &mut Moves, paths: &[Path], tool: &MillTool, levels: &[f64]) {
    let mut holes: Vec<[f64; 2]> = paths
        .iter()
        .filter(|path| path.closed)
        .map(|path| {
            let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
            for p in &path.points {
                for k in 0..2 {
                    low[k] = low[k].min(p[k]);
                    high[k] = high[k].max(p[k]);
                }
            }
            [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0]
        })
        .collect();
    while !holes.is_empty() {
        let here = [moves.at.x, moves.at.y];
        let next = (0..holes.len())
            .min_by(|&a, &b| distance(holes[a], here).total_cmp(&distance(holes[b], here)))
            .expect("there is a hole");
        let hole = holes.remove(next);
        moves.over(hole);
        let clear = CLEAR.min(moves.safe_z);
        let mut last = 0.0;
        for &level in levels {
            if last < 0.0 {
                moves.rapid(point(hole, (last + BACK).min(clear)));
            }
            moves.feed(point(hole, level), tool.plunge);
            moves.rapid(point(hole, clear));
            last = level;
        }
        moves.up();
    }
}

/// The highest speeds of the mill when it moves fast, in mm/min (`$110`, `$111` and `$112` of the
/// TTC450). Only for the estimate of the time.
pub const RAPID_XY: f64 = 3000.0;
pub const RAPID_Z: f64 = 800.0;
/// How long the spindle needs to get to its speed at the start of every program, in s (as `post`
/// waits for it).
const SPIN_UP: f64 = 3.0;

/// What the preview of a job of the mill shows: the cuts, each a line at one depth below the top
/// of the material, and how long the job takes, in s, without the changes of the tool and without
/// the accelerations.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Preview {
    pub cuts: Vec<(f64, Vec<[f64; 2]>)>,
    pub seconds: f64,
}

/// The preview of the toolpath of a mill. A cut is a plunge and the feed moves after it at the
/// depth where it ended.
pub fn preview(toolpath: &Toolpath) -> Preview {
    let mut preview = Preview::default();
    let mut at = Point {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    for op in &toolpath.ops {
        match *op {
            Op::Tool(_) | Op::Spindle(_) => preview.seconds += SPIN_UP,
            Op::Rapid(to) => {
                let minutes = (distance([at.x, at.y], [to.x, to.y]) / RAPID_XY)
                    .max((to.z - at.z).abs() / RAPID_Z);
                preview.seconds += minutes * 60.0;
                at = to;
            }
            Op::Feed { to, feed, .. } => {
                let length =
                    ((to.x - at.x).powi(2) + (to.y - at.y).powi(2) + (to.z - at.z).powi(2)).sqrt();
                preview.seconds += length / feed * 60.0;
                let depth = -to.z;
                match preview.cuts.last_mut() {
                    Some((last, points)) if *last == depth && at.z == to.z => {
                        points.push([to.x, to.y])
                    }
                    _ => preview.cuts.push((depth, vec![[at.x, at.y], [to.x, to.y]])),
                }
                at = to;
            }
            Op::Raster(_) | Op::Air(_) | Op::Origin(_) => {}
        }
    }
    preview
}
