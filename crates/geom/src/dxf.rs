//! Reading a DXF drawing (the text form) into curves.
//!
//! A DXF is a list of pairs: a line with a code and a line with a value. Only what a machine can cut is
//! read, and all the rest is counted, so that the user is told what is missing. A reader of our own instead
//! of the crate `dxf`, which does not say what it leaves out.

use crate::svg::Curve;
use kurbo::{Affine, Arc, BezPath, Circle, PathEl, Point, Rect, Shape, Vec2};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::f64::consts::TAU;
use std::fmt;

/// Ends of lines that are not further from each other are one point, in mm.
const MEETS_MM: f64 = 0.01;
/// How far an arc made of Bézier curves may lie from the real one, in mm.
const ARC_MM: f64 = 0.001;
/// A greater number is damaged. An arc that large would be made of pieces without an end.
const LARGEST: f64 = 1e9;
/// Blocks in blocks in blocks. A damaged file may have one in itself.
const DEEPEST: u32 = 16;
/// More than any drawing has: blocks repeated in blocks grow without an end.
const MOST: usize = 200_000;

#[derive(Debug, Clone, PartialEq)]
pub enum DxfError {
    NotDxf,
    /// The binary form.
    Binary,
    TooLarge,
    /// The file does not say its unit, and none was given. How large the drawing is in its units.
    NoUnit {
        width: f64,
        height: f64,
    },
    /// There is nothing to cut, only what was left out.
    Nothing(Vec<(String, usize)>),
}

impl fmt::Display for DxfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DxfError::NotDxf => write!(f, "this is not a DXF drawing"),
            DxfError::Binary => write!(
                f,
                "this is a binary DXF, which is not read; save the drawing as a text (ASCII) DXF"
            ),
            DxfError::TooLarge => {
                write!(f, "the drawing has more than {MOST} parts")
            }
            DxfError::NoUnit { .. } => write!(f, "the drawing does not say its unit"),
            DxfError::Nothing(left_out) => {
                write!(f, "there are no lines to cut in the drawing")?;
                let mut before = ", only";
                for (what, count) in left_out {
                    write!(f, "{before} {what} ({count})")?;
                    before = ",";
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for DxfError {}

/// A drawing in mm, y down, with its top left corner in (0, 0).
#[derive(Debug, Clone, PartialEq)]
pub struct Drawing {
    pub curves: Vec<Curve>,
    pub width: f64,
    pub height: f64,
    /// What was not read and how many times: the type of the entity as DXF calls it, or `hidden` (a layer that is
    /// switched off), `paper` (a page for the printer) or `damaged`.
    pub left_out: Vec<(String, usize)>,
}

type Pair<'a> = (i32, &'a str);

/// An entity and what belongs to it: the vertices of an old polyline.
struct Entity<'a> {
    kind: &'a str,
    pairs: &'a [Pair<'a>],
    vertices: Vec<&'a [Pair<'a>]>,
}

struct Block<'a> {
    base: Vec2,
    entities: Vec<Entity<'a>>,
}

impl Entity<'_> {
    fn text(&self, code: i32) -> Option<&str> {
        text(self.pairs, code)
    }

    /// The number of a code, or what it is when the file does not have it. `None` when it is not a number.
    fn number(&self, code: i32, missing: f64) -> Option<f64> {
        number(self.pairs, code, missing)
    }

    fn flags(&self) -> i32 {
        integer(self.pairs, 70, 0)
    }

    fn point(&self, code: i32) -> Option<Point> {
        self.text(code)?;
        Some(Point::new(
            self.number(code, 0.0)?,
            self.number(code + 10, 0.0)?,
        ))
    }

    /// All the points of a code, in their order.
    fn points(&self, code: i32) -> Option<Vec<Point>> {
        let mut points = Vec::new();
        for (k, (_, x)) in with_code(self.pairs, code) {
            let y = self.pairs[k + 1..]
                .iter()
                .take_while(|(c, _)| *c != code)
                .find(|(c, _)| *c == code + 10)?;
            points.push(Point::new(parsed(x)?, parsed(y.1)?));
        }
        Some(points)
    }

    fn numbers(&self, code: i32) -> Option<Vec<f64>> {
        with_code(self.pairs, code)
            .map(|(_, (_, value))| parsed(value))
            .collect()
    }

    /// Whether it is drawn from the other side, with x to the left. `None` when it is not flat.
    fn turned(&self) -> Option<bool> {
        let [x, y, z] = [
            self.number(210, 0.0)?,
            self.number(220, 0.0)?,
            self.number(230, 1.0)?,
        ];
        (x.abs() < 1e-6 && y.abs() < 1e-6 && z != 0.0).then_some(z < 0.0)
    }
}

fn with_code<'a>(pairs: &'a [Pair<'a>], code: i32) -> impl Iterator<Item = (usize, &'a Pair<'a>)> {
    pairs.iter().enumerate().filter(move |(_, p)| p.0 == code)
}

fn text<'a>(pairs: &[Pair<'a>], code: i32) -> Option<&'a str> {
    pairs.iter().find(|p| p.0 == code).map(|p| p.1)
}

fn parsed(value: &str) -> Option<f64> {
    value.parse().ok().filter(|v: &f64| v.abs() <= LARGEST)
}

fn number(pairs: &[Pair], code: i32, missing: f64) -> Option<f64> {
    text(pairs, code).map_or(Some(missing), parsed)
}

fn integer(pairs: &[Pair], code: i32, missing: i32) -> i32 {
    text(pairs, code)
        .and_then(|value| value.parse().ok())
        .unwrap_or(missing)
}

/// Reads a drawing. `unit` is what one unit of the drawing is in mm, for a file that does not say it.
pub fn import(file: &str, unit: Option<f64>) -> Result<Drawing, DxfError> {
    if file.starts_with("AutoCAD Binary DXF") {
        return Err(DxfError::Binary);
    }
    let pairs = pairs_of(file).ok_or(DxfError::NotDxf)?;
    let sections = sections(&pairs);
    let section = |name: &str| sections.get(name).copied().unwrap_or(&[]);
    if !sections.contains_key("ENTITIES") {
        return Err(DxfError::NotDxf);
    }
    let said = unit_of(section("HEADER"));
    // Without a unit the size is still counted, for the question.
    let mm = said.or(unit).unwrap_or(1.0);

    let mut reader = Reader {
        hidden: hidden_layers(section("TABLES")),
        blocks: blocks(section("BLOCKS")),
        tolerance: ARC_MM / mm,
        curves: Vec::new(),
        left_out: BTreeMap::new(),
        done: 0,
    };
    for entity in entities(section("ENTITIES")) {
        reader.read(&entity, Affine::IDENTITY, None, 0)?;
    }
    let left_out: Vec<(String, usize)> = reader.left_out.into_iter().collect();
    let mut curves = joined(reader.curves, MEETS_MM / mm);
    let around = curves
        .iter()
        .map(|curve| curve.path.bounding_box())
        .reduce(|a: Rect, b| a.union(b));
    let Some(around) = around else {
        return Err(DxfError::Nothing(left_out));
    };
    if said.or(unit).is_none() {
        return Err(DxfError::NoUnit {
            width: around.width(),
            height: around.height(),
        });
    }
    let place = Affine::scale_non_uniform(mm, -mm) * Affine::translate((-around.x0, -around.y1));
    for curve in &mut curves {
        curve.path.apply_affine(place);
    }
    Ok(Drawing {
        curves,
        width: around.width() * mm,
        height: around.height() * mm,
        left_out,
    })
}

/// `None` when a code is not a number, so it is no DXF at all. A pair cut off at the end is left out, and what comes after the end.
fn pairs_of(file: &str) -> Option<Vec<Pair<'_>>> {
    let mut lines = file.trim_start_matches('\u{feff}').lines();
    let mut pairs = Vec::new();
    while let (Some(code), Some(value)) = (lines.next(), lines.next()) {
        let pair = (code.trim().parse().ok()?, value.trim());
        pairs.push(pair);
        if pair == (0, "EOF") {
            break;
        }
    }
    Some(pairs)
}

fn sections<'a>(pairs: &'a [Pair<'a>]) -> HashMap<&'a str, &'a [Pair<'a>]> {
    let mut sections = HashMap::new();
    let mut at = 0;
    while let Some(start) = pairs[at..].iter().position(|p| *p == (0, "SECTION")) {
        let start = at + start + 1;
        // Of a file that was cut off the last section goes to its end.
        let end = pairs[start..]
            .iter()
            .position(|p| *p == (0, "ENDSEC"))
            .map_or(pairs.len(), |k| start + k);
        if let Some((2, name)) = pairs.get(start) {
            sections.insert(*name, &pairs[start + 1..end]);
        }
        at = end;
    }
    sections
}

/// How many mm one unit of the drawing is, if it says so.
fn unit_of(header: &[Pair]) -> Option<f64> {
    let at = header.iter().position(|p| *p == (9, "$INSUNITS"))?;
    match header.get(at + 1)?.1.parse().ok()? {
        1 => Some(25.4),
        2 => Some(304.8),
        4 => Some(1.0),
        5 => Some(10.0),
        6 => Some(1000.0),
        8 => Some(25.4e-6),
        9 => Some(0.0254),
        10 => Some(914.4),
        13 => Some(0.001),
        14 => Some(100.0),
        _ => None,
    }
}

/// The pieces that begin with a code 0: its value and the pairs behind it.
fn records<'a>(pairs: &'a [Pair<'a>]) -> impl Iterator<Item = (&'a str, &'a [Pair<'a>])> {
    pairs
        .chunk_by(|_, next| next.0 != 0)
        .filter(|chunk| chunk[0].0 == 0)
        .map(|chunk| (chunk[0].1, &chunk[1..]))
}

/// The layers that are frozen or switched off (with a negative colour).
fn hidden_layers<'a>(tables: &'a [Pair<'a>]) -> HashSet<&'a str> {
    records(tables)
        .filter(|(kind, pairs)| {
            *kind == "LAYER" && (integer(pairs, 70, 0) & 1 == 1 || integer(pairs, 62, 7) < 0)
        })
        .filter_map(|(_, pairs)| text(pairs, 2))
        .collect()
}

fn blocks<'a>(pairs: &'a [Pair<'a>]) -> HashMap<&'a str, Block<'a>> {
    let mut blocks = HashMap::new();
    for chunk in pairs.split(|p| *p == (0, "ENDBLK")) {
        let Some(start) = chunk.iter().position(|p| *p == (0, "BLOCK")) else {
            continue;
        };
        let body = &chunk[start + 1..];
        let head = &body[..body.iter().position(|p| p.0 == 0).unwrap_or(body.len())];
        let (Some(name), Some(x), Some(y)) =
            (text(head, 2), number(head, 10, 0.0), number(head, 20, 0.0))
        else {
            continue;
        };
        let entities = entities(&body[head.len()..]);
        blocks.insert(
            name,
            Block {
                base: Vec2::new(x, y),
                entities,
            },
        );
    }
    blocks
}

fn entities<'a>(pairs: &'a [Pair<'a>]) -> Vec<Entity<'a>> {
    let mut entities: Vec<Entity> = Vec::new();
    for (kind, pairs) in records(pairs) {
        match (kind, entities.last_mut()) {
            ("SEQEND", _) => {}
            ("VERTEX", Some(polyline)) if polyline.kind == "POLYLINE" => {
                polyline.vertices.push(pairs);
            }
            _ => entities.push(Entity {
                kind,
                pairs,
                vertices: Vec::new(),
            }),
        }
    }
    entities
}

struct Reader<'a> {
    hidden: HashSet<&'a str>,
    blocks: HashMap<&'a str, Block<'a>>,
    tolerance: f64,
    curves: Vec<Curve>,
    left_out: BTreeMap<String, usize>,
    /// How many entities and blocks there were so far.
    done: usize,
}

impl Reader<'_> {
    fn leave_out(&mut self, what: &str) {
        *self.left_out.entry(what.to_string()).or_default() += 1;
    }

    fn count(&mut self) -> Result<(), DxfError> {
        self.done += 1;
        if self.done > MOST {
            Err(DxfError::TooLarge)
        } else {
            Ok(())
        }
    }

    /// Adds the curves of an entity where the matrix puts it. `around` is the layer of the block that it is in.
    fn read(
        &mut self,
        entity: &Entity,
        place: Affine,
        around: Option<&str>,
        depth: u32,
    ) -> Result<(), DxfError> {
        self.count()?;
        // What is on the layer 0 of a block is on the layer of the block.
        let layer = match (entity.text(8).unwrap_or("0"), around) {
            ("0", Some(around)) => around,
            (own, _) => own,
        };
        if integer(entity.pairs, 67, 0) == 1 {
            self.leave_out("paper");
        } else if self.hidden.contains(layer) || integer(entity.pairs, 60, 0) == 1 {
            self.leave_out("hidden");
        } else if entity.kind == "INSERT" {
            return self.insert(entity, place, layer, depth);
        } else {
            match curve(entity, self.tolerance) {
                Shown::Path(path) => {
                    let path = place * path;
                    if !path.is_finite() {
                        self.leave_out("damaged");
                    } else if path.elements().len() > 1 {
                        let layer = unescaped(layer);
                        self.curves.push(Curve { layer, path });
                    }
                }
                Shown::Damaged => self.leave_out("damaged"),
                Shown::Unknown => self.leave_out(entity.kind),
            }
        }
        Ok(())
    }

    /// A block at its place, also in rows and columns.
    fn insert(
        &mut self,
        entity: &Entity,
        place: Affine,
        layer: &str,
        depth: u32,
    ) -> Result<(), DxfError> {
        let numbers = || {
            Some((
                entity.point(10)?,
                [entity.number(41, 1.0)?, entity.number(42, 1.0)?],
                entity.number(50, 0.0)?,
                [entity.number(44, 0.0)?, entity.number(45, 0.0)?],
                entity.turned()?,
            ))
        };
        let name = entity.text(2).unwrap_or_default();
        let Some((at, [sx, sy], angle, [dx, dy], turned)) = numbers() else {
            self.leave_out("damaged");
            return Ok(());
        };
        if depth == DEEPEST || !self.blocks.contains_key(name) {
            self.leave_out("damaged");
            return Ok(());
        }
        let count = |code| integer(entity.pairs, code, 1).clamp(1, MOST as i32);
        let (columns, rows) = (count(70), count(71));
        // Taken out for the time, so that a block in itself is not found and the loop ends.
        let (name, block) = self.blocks.remove_entry(name).expect("it was just there");
        let mut result = Ok(());
        'all: for row in 0..rows {
            for column in 0..columns {
                let step = Vec2::new(f64::from(column) * dx, f64::from(row) * dy);
                let place = place
                    * mirrored(turned)
                    * Affine::translate(at.to_vec2())
                    * Affine::rotate(angle.to_radians())
                    * Affine::translate(step)
                    * Affine::scale_non_uniform(sx, sy)
                    * Affine::translate(-block.base);
                result = self.count().and_then(|()| {
                    block
                        .entities
                        .iter()
                        .try_for_each(|inner| self.read(inner, place, Some(layer), depth + 1))
                });
                if result.is_err() {
                    break 'all;
                }
            }
        }
        self.blocks.insert(name, block);
        result
    }
}

/// Letters outside the code page of an older file are written as `\U+017E`.
fn unescaped(name: &str) -> String {
    let mut parts = name.split("\\U+");
    let mut all = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let letter = part
            .get(..4)
            .and_then(|hex| char::from_u32(u32::from_str_radix(hex, 16).ok()?));
        match letter {
            Some(letter) => {
                all.push(letter);
                all.push_str(&part[4..]);
            }
            None => {
                all.push_str("\\U+");
                all.push_str(part);
            }
        }
    }
    all
}

fn mirrored(turned: bool) -> Affine {
    Affine::scale_non_uniform(if turned { -1.0 } else { 1.0 }, 1.0)
}

enum Shown {
    Path(BezPath),
    Damaged,
    /// Not a line of any kind.
    Unknown,
}

fn curve(entity: &Entity, tolerance: f64) -> Shown {
    let path = match entity.kind {
        "LINE" => line(entity),
        "CIRCLE" | "ARC" => circle(entity, tolerance),
        "ELLIPSE" => ellipse(entity, tolerance),
        "LWPOLYLINE" => light_polyline(entity, tolerance),
        // Not the meshes, which are made of the same entity.
        "POLYLINE" if entity.flags() & (16 | 64) == 0 => polyline(entity, tolerance),
        // One that has only the points it goes through is not told exactly how.
        "SPLINE" if entity.text(10).is_some() => spline(entity),
        _ => return Shown::Unknown,
    };
    path.map_or(Shown::Damaged, Shown::Path)
}

fn line(entity: &Entity) -> Option<BezPath> {
    let (from, to) = (entity.point(10)?, entity.point(11)?);
    let mut path = BezPath::new();
    if from != to {
        path.move_to(from);
        path.line_to(to);
    }
    Some(path)
}

fn circle(entity: &Entity, tolerance: f64) -> Option<BezPath> {
    let (centre, radius) = (entity.point(10)?, entity.number(40, 0.0)?);
    if radius <= 0.0 {
        return None;
    }
    let tolerance = tolerance.min(radius * 1e-3);
    let path = if entity.kind == "CIRCLE" {
        Circle::new(centre, radius).to_path(tolerance)
    } else {
        let start = entity.number(50, 0.0)?.to_radians();
        let sweep = sweep(start, entity.number(51, 360.0)?.to_radians());
        Arc::new(centre, (radius, radius), start, sweep, 0.0).to_path(tolerance)
    };
    Some(mirrored(entity.turned()?) * path)
}

/// Counter clockwise from one angle to another one; the same one is the whole way round.
fn sweep(from: f64, to: f64) -> f64 {
    let sweep = (to - from).rem_euclid(TAU);
    if sweep < 1e-9 { TAU } else { sweep }
}

fn ellipse(entity: &Entity, tolerance: f64) -> Option<BezPath> {
    let (centre, major) = (entity.point(10)?, entity.point(11)?.to_vec2());
    let radius = major.hypot();
    let ratio = entity.number(40, 1.0)?;
    if radius <= 0.0 || ratio <= 0.0 {
        return None;
    }
    let start = entity.number(41, 0.0)?;
    let sweep = sweep(start, entity.number(42, TAU)?);
    let tolerance = tolerance.min(radius * 1e-3);
    // Seen from the other side it goes the other way round.
    let side = if entity.turned()? { -1.0 } else { 1.0 };
    let place = Affine::translate(centre.to_vec2())
        * Affine::rotate(major.atan2())
        * Affine::scale_non_uniform(1.0, ratio * side);
    let mut path =
        place * Arc::new((0.0, 0.0), (radius, radius), start, sweep, 0.0).to_path(tolerance);
    if TAU - sweep < 1e-6 {
        path.close_path();
    }
    Some(path)
}

fn light_polyline(entity: &Entity, tolerance: f64) -> Option<BezPath> {
    // A bulge belongs to the vertex before it.
    let mut vertices: Vec<(Point, f64)> = Vec::new();
    let mut x = None;
    for (code, value) in entity.pairs {
        match code {
            10 => x = Some(parsed(value)?),
            20 => vertices.push((Point::new(x.take()?, parsed(value)?), 0.0)),
            42 => vertices.last_mut()?.1 = parsed(value)?,
            _ => {}
        }
    }
    let path = bulged(&vertices, entity.flags() & 1 == 1, tolerance);
    Some(mirrored(entity.turned()?) * path)
}

fn polyline(entity: &Entity, tolerance: f64) -> Option<BezPath> {
    let vertices = entity
        .vertices
        .iter()
        // Not the frame of a smoothed line, only the line.
        .filter(|pairs| integer(pairs, 70, 0) & 16 == 0)
        .map(|pairs| {
            let at = Point::new(number(pairs, 10, 0.0)?, number(pairs, 20, 0.0)?);
            Some((at, number(pairs, 42, 0.0)?))
        })
        .collect::<Option<Vec<_>>>()?;
    let path = bulged(&vertices, entity.flags() & 1 == 1, tolerance);
    // A line in space has its points as they are, a flat one may be drawn from the other side.
    let turned = entity.flags() & 8 == 0 && entity.turned()?;
    Some(mirrored(turned) * path)
}

/// Lines and arcs: the bulge is the tangent of a quarter of the angle of the arc to the next vertex, and an
/// arc to the left has it positive.
fn bulged(vertices: &[(Point, f64)], closed: bool, tolerance: f64) -> BezPath {
    let mut path = BezPath::new();
    let Some(&(first, _)) = vertices.first() else {
        return path;
    };
    path.move_to(first);
    let next = vertices.iter().skip(1).map(|v| v.0);
    let next = next.chain(closed.then_some(first));
    for (&(from, bulge), to) in vertices.iter().zip(next) {
        let chord = to - from;
        if chord.hypot() == 0.0 {
            continue;
        }
        if bulge.abs() < 1e-9 {
            path.line_to(to);
            continue;
        }
        let sweep = 4.0 * bulge.atan();
        // From the middle of the chord to the centre.
        let away = chord.hypot() * (1.0 - bulge * bulge) / (4.0 * bulge);
        let left = Vec2::new(-chord.y, chord.x) / chord.hypot();
        let centre = from.midpoint(to) + left * away;
        let radius = (from - centre).hypot();
        let arc = Arc::new(
            centre,
            (radius, radius),
            (from - centre).atan2(),
            sweep,
            0.0,
        );
        path.extend(arc.append_iter(tolerance.min(radius * 1e-3)));
    }
    if closed {
        path.close_path();
    }
    path
}

/// A NURBS as cubic curves. For each part between two knots a cubic one with the same ends and the same directions
/// there: a common spline of degree 3 or less is that one exactly, another one is cut into finer parts.
fn spline(entity: &Entity) -> Option<BezPath> {
    let points = entity.points(10)?;
    let knots = entity.numbers(40)?;
    let weights = entity.numbers(41)?;
    let degree = usize::try_from(integer(entity.pairs, 71, 3)).ok()?;
    let good = (1..=10).contains(&degree)
        && points.len() > degree
        && knots.len() == points.len() + degree + 1
        && knots.windows(2).all(|pair| pair[0] <= pair[1])
        && (weights.is_empty() || weights.len() == points.len())
        && weights.iter().all(|&w| w > 0.0);
    if !good {
        return None;
    }
    let rational = weights.windows(2).any(|pair| pair[0] != pair[1]);
    let control: Vec<[f64; 3]> = points
        .iter()
        .enumerate()
        .map(|(k, p)| {
            let w = weights.get(k).copied().unwrap_or(1.0);
            [p.x * w, p.y * w, w]
        })
        .collect();
    let parts = if rational || degree > 3 { 8 } else { 1 };
    let mut path = BezPath::new();
    for span in degree..points.len() {
        let (from, to) = (knots[span], knots[span + 1]);
        let step = (to - from) / f64::from(parts);
        if step <= 0.0 {
            continue;
        }
        for k in 0..parts {
            let at = |k: i32| from + step * f64::from(k);
            let (start, leaves) = on_spline(&control, &knots, degree, span, at(k));
            let (end, arrives) = on_spline(&control, &knots, degree, span, at(k + 1));
            if path.is_empty() {
                path.move_to(start);
            }
            path.curve_to(start + leaves * step / 3.0, end - arrives * step / 3.0, end);
        }
    }
    if entity.flags() & 1 == 1 && !path.is_empty() {
        path.close_path();
    }
    Some(path)
}

/// The point and the derivative of a NURBS at a parameter of the span (de Boor).
fn on_spline(
    control: &[[f64; 3]],
    knots: &[f64],
    degree: usize,
    span: usize,
    t: f64,
) -> (Point, Vec2) {
    let mut d: Vec<[f64; 3]> = control[span - degree..=span].to_vec();
    let mut slope = [0.0; 3];
    for r in 1..=degree {
        for j in (r..=degree).rev() {
            let (low, high) = (knots[j + span - degree], knots[j + 1 + span - r]);
            let a = (t - low) / (high - low);
            if r == degree {
                let scale = degree as f64 / (high - low);
                slope = std::array::from_fn(|k| (d[j][k] - d[j - 1][k]) * scale);
            }
            d[j] = std::array::from_fn(|k| (1.0 - a) * d[j - 1][k] + a * d[j][k]);
        }
    }
    let [x, y, w] = d[degree];
    let at = Point::new(x / w, y / w);
    let slope = Vec2::new(slope[0] - at.x * slope[2], slope[1] - at.y * slope[2]) / w;
    (at, slope)
}

fn ends(path: &BezPath) -> Option<[Point; 2]> {
    let elements = path.elements();
    let Some(PathEl::MoveTo(start)) = elements.first() else {
        return None;
    };
    Some([*start, elements.last()?.end_point()?])
}

/// Joins the open curves of a layer whose ends meet. Where more than two ends meet nothing is joined, for it
/// is not known which belong together. A curve that ends where it began is closed.
fn joined(curves: Vec<Curve>, near: f64) -> Vec<Curve> {
    // Every end is in a cell of a grid, so that only the cells around it are looked through.
    let cell = |p: Point| ((p.x / near).floor() as i64, (p.y / near).floor() as i64);
    let ends: Vec<Option<[Point; 2]>> = curves.iter().map(|curve| ends(&curve.path)).collect();
    let mut cells: HashMap<(i64, i64), Vec<(usize, usize)>> = HashMap::new();
    for (k, both) in ends.iter().enumerate() {
        for (side, p) in both.iter().flatten().enumerate() {
            cells.entry(cell(*p)).or_default().push((k, side));
        }
    }
    /// The one other end at an end.
    type End = (usize, usize);
    let partner = |(k, side): End| -> Option<End> {
        let p = ends[k]?[side];
        let (x, y) = cell(p);
        let mut found = None;
        for (dx, dy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))) {
            let cell = (x.saturating_add(dx), y.saturating_add(dy));
            for &(other, end) in cells.get(&cell).into_iter().flatten() {
                // A curve closes itself only if it goes further than its ends are apart.
                let itself = || {
                    let around = curves[k].path.bounding_box();
                    end != side && around.width().max(around.height()) > near
                };
                let meets = (other != k || itself())
                    && curves[other].layer == curves[k].layer
                    && ends[other].is_some_and(|both| both[end].distance(p) <= near);
                if meets && found.replace((other, end)).is_some() {
                    return None;
                }
            }
        }
        found
    };
    // Both ends must see only each other.
    let partner = |end: End| partner(end).filter(|&other| partner(other) == Some(end));

    let mut used = vec![false; curves.len()];
    let mut result: Vec<(usize, Curve)> = Vec::new();
    // First the chains from their ends, then the rings, which have none.
    for ring in [false, true] {
        for k in 0..curves.len() {
            let first = (0..2).find(|&side| partner((k, side)).is_none());
            if used[k] || (!ring && first.is_none()) {
                continue;
            }
            // It is entered at one side and left at the other one.
            let (mut at, mut enter) = (k, first.unwrap_or(0));
            let mut path = BezPath::new();
            let mut place = k;
            let closed = loop {
                used[at] = true;
                place = place.min(at);
                let part = &curves[at].path;
                let part = if enter == 0 {
                    part.clone()
                } else {
                    part.reverse_subpaths()
                };
                path.extend(part.into_iter().skip(usize::from(!path.is_empty())));
                match partner((at, 1 - enter)) {
                    Some((next, _)) if used[next] => break true,
                    Some((next, side)) => (at, enter) = (next, side),
                    None => break false,
                }
            };
            if closed {
                let start = ends[k].map(|both| both[first.unwrap_or(0)]);
                close(&mut path, start);
            }
            let layer = curves[k].layer.clone();
            result.push((place, Curve { layer, path }));
        }
    }
    result.sort_by_key(|(place, _)| *place);
    result.into_iter().map(|(_, curve)| curve).collect()
}

/// Closes a path whose last point is its first one but for a hair.
fn close(path: &mut BezPath, start: Option<Point>) {
    if let (Some(start), Some(last)) = (start, path.elements_mut().last_mut()) {
        match last {
            PathEl::LineTo(p) | PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => *p = start,
            PathEl::MoveTo(_) | PathEl::ClosePath => {}
        }
    }
    path.close_path();
}
