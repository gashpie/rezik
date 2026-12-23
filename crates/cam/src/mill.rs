//! The operations of a mill: outlines with the compensation of the tool, pockets, holes and
//! engraving, in passes down to their depth.
//!
//! Z is 0 at the top of the material and goes down into it. Every move with the tool in the
//! material is a `Feed` (its power is only "the spindle turns"); a move above it is a `Rapid` at
//! the safe height. The offsets are made by cavalier_contours (experiment E4) and then divided
//! into straight pieces within [`FLATTEN_TOLERANCE_MM`].

use crate::{PlanError, curves, order};
use cavalier_contours::core::math::Vector2;
use cavalier_contours::polyline::{
    PlineSource, PlineSourceMut, Polyline, seg_arc_radius_and_center,
};
use cavalier_contours::shape_algorithms::{Shape, ShapeOffsetOptions};
use doc::{Layer, MillOperation, Object, ObjectId, Tabs};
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
///   tool; a shape inside another is a hole of it. The direction is that of conventional milling
///   with a spindle that turns clockwise (`M3`): the material is on the right of the tool.
/// - With dogbones the tool also goes from the outline or the wall of a pocket into every inside
///   corner, until its edge is at the corner, and back.
/// - On the line and engraving follow the curves as they are.
/// - A pocket takes the closed shapes as areas with islands and cuts rings from the middle out.
/// - Drilling goes down in the middle of every closed shape, a pass at a time, out of the hole
///   after each to clear the chips.
///
/// Inner shapes are cut before the ones around them, as on the laser, and the passes of one path
/// one after another, deeper each time. Tabs leave bridges on closed paths in the passes that are
/// deeper than the depth less their height: as many as the layer says, evenly, or where an object
/// has them by hand.
pub fn plan_mill(document: &doc::Document, mill: &Mill) -> Result<Toolpath, PlanError> {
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
    };
    for layer in document.layers.iter().filter(|layer| layer.mill.enabled) {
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
        let paths = curves(document, layer.id);
        moves.wanted = Some(tool.number);
        moves.speed = settings.cutting.map(|own| own.rpm);
        let levels = levels(settings.depth, tool.pass_depth);
        let radius = tool.radius(settings.depth);
        match settings.operation {
            MillOperation::Engrave => contours(&mut moves, &paths, tool, &levels, None),
            MillOperation::On | MillOperation::Outside | MillOperation::Inside => {
                let ways = ways(layer, paths, radius);
                let bridges = bridges(&ways, &outlines(document, layer), &settings.tabs, radius);
                let bridges: Vec<_> = bridges.into_iter().map(|(_, marks)| marks).collect();
                let tabs = Some((&settings.tabs, &bridges[..]));
                contours(&mut moves, &ways, tool, &levels, tabs);
            }
            MillOperation::Pocket => {
                pocket(&mut moves, &paths, tool, &levels, radius, settings.dogbones);
            }
            MillOperation::Drill => drill(&mut moves, &paths, tool, &levels),
        }
    }
    moves.up();
    Ok(Toolpath { ops: moves.ops })
}

/// The ways of the middle of the tool for an operation along the curves of a layer: around their
/// areas at the radius of the tool, outside or inside, or the curves as they are.
fn ways(layer: &Layer, paths: Vec<Path>, radius: f64) -> Vec<Path> {
    let settings = &layer.mill;
    let outside = settings.operation == MillOperation::Outside;
    if !outside && settings.operation != MillOperation::Inside {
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
            // The offset has the material on its left outside a part: turned, it is on the right,
            // as conventional milling wants it.
            if outside {
                points.reverse();
            }
            closed(points)
        })
        .collect()
}

/// The closed curves of a layer, each with the object that it is of.
fn outlines<'a>(document: &'a doc::Document, layer: &Layer) -> Vec<(&'a Object, Path)> {
    document
        .objects
        .iter()
        .filter(|object| object.layer == layer.id)
        .flat_map(|object| {
            object
                .paths
                .iter()
                .flat_map(|path| geom::flatten_transformed(path, object.transform, ""))
                .filter(|path| path.closed)
                .map(move |path| (object, path))
        })
        .collect()
}

/// Which of the closed paths comes nearest to a point, and the point on it.
fn nearest_path<'a>(
    paths: impl Iterator<Item = &'a Path>,
    to: [f64; 2],
) -> Option<(usize, [f64; 2])> {
    paths
        .enumerate()
        .filter(|(_, path)| path.closed)
        .map(|(k, path)| (k, nearest(&path.points, to).1))
        .min_by(|a, b| distance(a.1, to).total_cmp(&distance(b.1, to)))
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
        let ways = ways(layer, curves(document, layer.id), radius);
        let outlines = outlines(document, layer);
        let bridges = bridges(&ways, &outlines, &settings.tabs, radius);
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
fn contours(
    moves: &mut Moves,
    paths: &[Path],
    tool: &MillTool,
    levels: &[f64],
    tabs: Option<(&Tabs, &[Bridges])>,
) {
    let refs: Vec<&Path> = paths.iter().collect();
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
        let (marks, top) = match tabs {
            Some((tabs, bridges)) => (&bridges[index][..], -(depth - tabs.height)),
            None => (&[][..], f64::NEG_INFINITY),
        };
        for (k, &level) in levels.iter().enumerate() {
            if k == 0 || !path.closed {
                moves.over(points[0]);
            }
            follow(moves, &points, marks, level, top, tool);
        }
        moves.up();
    }
}

/// From where to where along a way the tool is over a bridge.
type Bridges = Vec<(f64, f64)>;

/// The places along every way (by their length from its start) where the tool rises over a bridge,
/// each wide enough that the material left is the width of the tab, and whether they were placed
/// by hand.
///
/// A tab by hand is on the way that comes nearest to it. A way with such tabs, or around an object
/// that has its own, gets no others. Every other closed way gets as many as the layer says,
/// evenly, or none when they do not fit on it.
fn bridges(
    ways: &[Path],
    outlines: &[(&Object, Path)],
    tabs: &Tabs,
    radius: f64,
) -> Vec<(bool, Bridges)> {
    let gap = tabs.width + 2.0 * radius;
    let mut objects: Vec<&Object> = outlines.iter().map(|(object, _)| *object).collect();
    objects.dedup_by_key(|object| object.id);
    let mut by_hand: Vec<Vec<[f64; 2]>> = vec![Vec::new(); ways.len()];
    for object in &objects {
        for &tab in object.tabs.iter().flatten() {
            let tab = object.transform * tab;
            if let Some((k, at)) = nearest_path(ways.iter(), [tab.x, tab.y]) {
                by_hand[k].push(at);
            }
        }
    }
    let any = objects.iter().any(|object| object.tabs.is_some());
    ways.iter()
        .zip(by_hand)
        .map(|(way, by_hand)| {
            if !way.closed {
                return (false, Vec::new());
            }
            let length = along_to(&way.points, way.points.len());
            let own = any
                && (!by_hand.is_empty()
                    || nearest_path(outlines.iter().map(|(_, path)| path), way.points[0])
                        .is_some_and(|(k, _)| outlines[k].0.tabs.is_some()));
            if own {
                let marks = by_hand
                    .into_iter()
                    .flat_map(|at| {
                        let (k, at) = nearest(&way.points, at);
                        let middle = along_to(&way.points, k) + distance(way.points[k], at);
                        let (from, to) = (middle - gap / 2.0, middle + gap / 2.0);
                        // Over the start of the way it goes on at the other end.
                        [
                            (from, to),
                            (from + length, to + length),
                            (from - length, to - length),
                        ]
                    })
                    .filter(|&(from, to)| to > 0.0 && from < length)
                    .collect();
                return (true, marks);
            }
            let count = tabs.count as f64;
            // ponytail: a shape too small for its tabs gets none; the drawing shows none on it.
            if gap * count >= length {
                return (false, Vec::new());
            }
            let marks = (0..tabs.count)
                .map(|k| {
                    let middle = (k as f64 + 0.5) * length / count;
                    (middle - gap / 2.0, middle + gap / 2.0)
                })
                .collect();
            (false, marks)
        })
        .collect()
}

/// The length of a closed way from its start to its point `k`; all of it for the number of points.
fn along_to(way: &[[f64; 2]], k: usize) -> f64 {
    (0..k)
        .map(|j| distance(way[j], way[(j + 1) % way.len()]))
        .sum()
}

/// The point of a closed way at a length from its start.
fn along(way: &[[f64; 2]], mut length: f64) -> [f64; 2] {
    for (k, &a) in way.iter().enumerate() {
        let b = way[(k + 1) % way.len()];
        let piece = distance(a, b);
        if length <= piece && piece > 0.0 {
            let t = length / piece;
            return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        }
        length -= piece;
    }
    way[0]
}

pub(crate) fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// One pass along the points at `level`, from where the tool stands above the first one. Over a
/// bridge the tool is at `top` when the level is below it.
fn follow(
    moves: &mut Moves,
    points: &[[f64; 2]],
    bridges: &[(f64, f64)],
    level: f64,
    top: f64,
    tool: &MillTool,
) {
    let height = |along: f64| {
        let over = bridges.iter().any(|&(a, b)| along > a && along < b);
        if over && level < top { top } else { level }
    };
    let mut along = 0.0;
    let mut z = height(1e-9);
    // Down to the first height of the pass, slowly.
    moves.feed(point(points[0], z), tool.plunge);
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let length = distance(a, b);
        // The ends of bridges on this piece, in order.
        let mut cuts: Vec<f64> = bridges
            .iter()
            .flat_map(|&(s, e)| [s, e])
            .filter(|&s| s > along && s < along + length)
            .collect();
        cuts.sort_by(f64::total_cmp);
        for s in cuts {
            let t = (s - along) / length;
            let at = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            moves.feed(point(at, z), tool.feed);
            let next = height(s + 1e-9);
            if next != z {
                z = next;
                moves.feed(point(at, z), tool.plunge);
            }
        }
        moves.feed(point(b, z), tool.feed);
        along += length;
    }
}

/// The rings of a pocket from the middle out, each pass deeper. From one ring the tool goes to the
/// next one in the material when the straight way between them keeps the radius from every wall;
/// otherwise it goes up and over.
fn pocket(
    moves: &mut Moves,
    paths: &[Path],
    tool: &MillTool,
    levels: &[f64],
    radius: f64,
    corners: bool,
) {
    let shape = areas(paths);
    let walls: Vec<&Polyline> = shape
        .ccw_plines
        .iter()
        .chain(&shape.cw_plines)
        .map(|p| &p.polyline)
        .collect();
    let options = ShapeOffsetOptions::default();
    let mut rings: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut offset = radius;
    loop {
        // From the shape as it is, not from the last ring, so that no error adds up.
        let ring = shape.parallel_offset(offset, &options);
        if ring.ccw_plines.is_empty() && ring.cw_plines.is_empty() {
            break;
        }
        // Only the ring at the wall comes to the corners.
        let corners = corners && rings.is_empty();
        rings.extend(ring.ccw_plines.iter().chain(&ring.cw_plines).map(|p| {
            let points = flatten(&p.polyline);
            if corners {
                dogbones(&points, &shape, radius, false)
            } else {
                points
            }
        }));
        offset += STEP * 2.0 * radius;
    }
    rings.reverse();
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
                moves.feed(point(points[0], level), tool.plunge);
            }
            // After a plunge the tool stands on the first point already.
            for &p in &points[usize::from(!near)..] {
                moves.feed(point(p, level), tool.feed);
            }
            first = false;
        }
        moves.up();
    }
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
            Op::Raster(_) => {}
        }
    }
    preview
}
