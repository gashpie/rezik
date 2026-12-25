//! The outlines of parts, and how far they are from each other.

use crate::{Settings, Turn, at, turned};
use doc::{Axis, Object};
use kurbo::{Affine, Point, Rect, Vec2};

/// Closer than this, in mm, two curves only touch: they neither cross nor lie one inside the other.
const TOUCH: f64 = 0.01;
/// How far the outline for the solver may be from the real one, in mm, and how many points it may have:
/// the time that the solver takes to read a shape grows with them. It is looser only for a shape that has more.
pub const TOLERANCE: f64 = 0.05;
const MOST_POINTS: usize = 200;

/// A line of straight pieces.
#[derive(Debug, Clone)]
pub struct Ring {
    pub points: Vec<Point>,
    pub closed: bool,
    pub bounds: Rect,
}

impl Ring {
    fn new(points: Vec<Point>, closed: bool) -> Ring {
        let first = Rect::from_points(points[0], points[0]);
        let bounds = points.iter().fold(first, |b, p| b.union_pt(*p));
        Ring {
            points,
            closed,
            bounds,
        }
    }

    pub fn moved(&self, by: Affine) -> Ring {
        Ring::new(self.points.iter().map(|p| by * *p).collect(), self.closed)
    }

    fn sides(&self) -> impl Iterator<Item = (Point, Point)> + '_ {
        let count = self.points.len();
        (0..if self.closed { count } else { count - 1 })
            .map(move |k| (self.points[k], self.points[(k + 1) % count]))
    }

    pub fn area(&self) -> f64 {
        self.sides()
            .map(|(a, b)| a.to_vec2().cross(b.to_vec2()))
            .sum::<f64>()
            .abs()
            / 2.0
    }

    fn holds(&self, p: Point) -> bool {
        self.closed
            && self
                .sides()
                .filter(|(a, b)| {
                    (a.y > p.y) != (b.y > p.y)
                        && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x)
                })
                .count()
                % 2
                == 1
    }

    /// The point is inside and does not only touch the outline.
    fn holds_well(&self, p: Point) -> bool {
        self.bounds.contains(p)
            && self.holds(p)
            && self.sides().all(|(a, b)| to_side(p, a, b) > TOUCH)
    }
}

/// The curves of an object as lines, or the frame of its image, after its matrix.
pub fn rings(object: &Object) -> Vec<Ring> {
    if let Some(image) = &object.image {
        let (w, h) = (image.width_mm, image.height_mm);
        let corners = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)];
        return vec![Ring::new(
            corners.map(|p| object.transform * Point::from(p)).to_vec(),
            true,
        )];
    }
    object
        .paths
        .iter()
        .flat_map(|path| geom::flatten_transformed(path, object.transform, ""))
        .map(|path| Ring::new(path.points.into_iter().map(at).collect(), path.closed))
        .collect()
}

fn to_side(p: Point, a: Point, b: Point) -> f64 {
    let side = b - a;
    let length = side.hypot2();
    let t = if length > 0.0 {
        ((p - a).dot(side) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    p.distance(a + side * t)
}

/// The two pieces cross, each with its ends further than `by` from the line of the other.
fn cross(a: (Point, Point), b: (Point, Point), by: f64) -> bool {
    let sides = |(p, q): (Point, Point), r: Point| (q - p).cross(r - p) / p.distance(q).max(1e-12);
    let across = |line, (p, q)| {
        let (p, q) = (sides(line, p), sides(line, q));
        (p > by && q < -by) || (p < -by && q > by)
    };
    across(a, b) && across(b, a)
}

fn rings_cross(a: &Ring, b: &Ring) -> bool {
    a.bounds.overlaps(b.bounds) && a.sides().any(|s| b.sides().any(|t| cross(s, t, TOUCH)))
}

/// All of the line is in the closed shape or on its outline.
fn lies_in(ring: &Ring, outer: &Ring) -> bool {
    let within =
        |p: &Point| outer.holds(*p) || outer.sides().any(|(a, b)| to_side(*p, a, b) <= TOUCH);
    outer.closed && ring.points.iter().all(within) && !rings_cross(ring, outer)
}

/// The whole object lies in the closed shapes of the other, and is not only a copy of their outline.
pub fn inside(object: &[Ring], outer: &[Ring]) -> bool {
    !object.is_empty()
        && object.iter().all(|ring| {
            outer.iter().any(|o| {
                o.bounds.overlaps(ring.bounds)
                    && ring.points.iter().any(|p| o.holds_well(*p))
                    && lies_in(ring, o)
            })
        })
}

/// One of the objects lies in a closed shape of the other, or they cross.
pub fn joined(a: &[Ring], b: &[Ring]) -> bool {
    a.iter().any(|p| {
        b.iter().any(|q| {
            p.bounds.overlaps(q.bounds)
                && (p.points.iter().any(|point| q.holds_well(*point))
                    || q.points.iter().any(|point| p.holds_well(*point))
                    || rings_cross(p, q))
        })
    })
}

/// The closed shapes are at least `gap` apart.
pub fn apart(a: &Ring, b: &Ring, gap: f64) -> bool {
    if !a.bounds.inflate(gap, gap).overlaps(b.bounds) {
        return true;
    }
    if a.holds(b.points[0]) || b.holds(a.points[0]) {
        return false;
    }
    // Only what is near the other shape can be too close to it.
    let near = |ring: &Ring, other: Rect| -> Vec<(Point, Point)> {
        let other = other.inflate(gap, gap);
        ring.sides()
            .filter(|(p, q)| Rect::from_points(*p, *q).overlaps(other))
            .collect()
    };
    let (own, others) = (near(a, b.bounds), near(b, a.bounds));
    own.iter().all(|&s| {
        others.iter().all(|&t| {
            !cross(s, t, 0.0)
                && [
                    to_side(s.0, t.0, t.1),
                    to_side(s.1, t.0, t.1),
                    to_side(t.0, s.0, s.1),
                    to_side(t.1, s.0, s.1),
                ]
                .iter()
                .all(|distance| *distance >= gap)
        })
    })
}

/// The outline of a part.
#[derive(Debug, Clone)]
pub struct Outline {
    /// The closed shape that everything of the part lies in.
    pub real: Ring,
    /// The same with few points, for the solver, and how far it may be from the real one.
    pub simple: Vec<Point>,
    pub error: f64,
}

impl Outline {
    /// The largest closed shape when everything else lies in it, and otherwise the shortest line around all.
    pub fn around(rings: &[&Ring]) -> Outline {
        let largest = rings
            .iter()
            .filter(|ring| ring.closed)
            .max_by(|a, b| a.area().total_cmp(&b.area()));
        if let Some(outer) = largest {
            let (simple, error) = simplified(&outer.points);
            if simple.len() > 2
                && is_simple(&simple)
                && rings
                    .iter()
                    .all(|ring| std::ptr::eq(*ring, *outer) || lies_in(ring, outer))
            {
                return Outline {
                    real: (*outer).clone(),
                    simple,
                    error,
                };
            }
        }
        let all: Vec<Point> = rings
            .iter()
            .flat_map(|ring| ring.points.iter().copied())
            .collect();
        let real = Ring::new(hull(&all), true);
        let (simple, error) = simplified(&real.points);
        Outline {
            real,
            simple,
            error,
        }
    }

    /// The least size across the material that the part can be turned to.
    pub fn narrowest(&self, settings: &Settings) -> f64 {
        let across = |degrees: f64| {
            let b = self.real.moved(turned(degrees, Vec2::ZERO)).bounds;
            match settings.along {
                Axis::Horizontal => b.height(),
                Axis::Vertical => b.width(),
            }
        };
        match settings.turn {
            Turn::Not | Turn::Half => across(0.0),
            Turn::Quarter => across(0.0).min(across(90.0)),
            // A shape is the narrowest across one of the sides of the line around it.
            Turn::Freely => {
                let hull = Ring::new(hull(&self.real.points), true);
                hull.sides()
                    .map(|(a, b)| {
                        let along = (b - a) / a.distance(b);
                        hull.points
                            .iter()
                            .map(|p| along.cross(*p - a).abs())
                            .fold(0.0, f64::max)
                    })
                    .fold(f64::INFINITY, f64::min)
            }
        }
    }
}

/// The convex line around the points (Andrew's algorithm). Points in one line get a narrow rectangle.
fn hull(points: &[Point]) -> Vec<Point> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let half = |points: &mut dyn Iterator<Item = &Point>| {
        let mut line: Vec<Point> = Vec::new();
        for p in points {
            while let [.., a, b] = line[..]
                && (b - a).cross(*p - a) <= 1e-9
            {
                line.pop();
            }
            line.push(*p);
        }
        line.pop();
        line
    };
    let mut around = half(&mut sorted.iter());
    around.extend(half(&mut sorted.iter().rev()));
    let (first, last) = (sorted[0], sorted[sorted.len() - 1]);
    if around.len() > 2 && Ring::new(around.clone(), true).area() > TOUCH * first.distance(last) {
        return around;
    }
    let along = if first == last {
        Vec2::new(1.0, 0.0)
    } else {
        (last - first).normalize()
    } * TOLERANCE;
    let side = Vec2::new(-along.y, along.x);
    vec![
        first - along - side,
        last + along - side,
        last + along + side,
        first - along + side,
    ]
}

/// No two sides cross.
fn is_simple(points: &[Point]) -> bool {
    let sides: Vec<_> = (0..points.len())
        .map(|k| (points[k], points[(k + 1) % points.len()]))
        .collect();
    sides
        .iter()
        .enumerate()
        .all(|(k, s)| sides[..k].iter().all(|t| !cross(*s, *t, 0.0)))
}

/// A closed line with fewer points, and how far it is from this one.
fn simplified(points: &[Point]) -> (Vec<Point>, f64) {
    // It is cut at the point furthest from the first, so that neither half is closed.
    let far = (0..points.len())
        .max_by(|&a, &b| {
            points[a]
                .distance(points[0])
                .total_cmp(&points[b].distance(points[0]))
        })
        .expect("an outline has points");
    let back: Vec<Point> = points[far..].iter().chain(&points[..1]).copied().collect();
    let mut tolerance = TOLERANCE;
    loop {
        let mut simple = Vec::new();
        let there = simplify(&points[..=far], tolerance, &mut simple);
        let error = there.max(simplify(&back, tolerance, &mut simple));
        if simple.len() <= MOST_POINTS {
            return (simple, error);
        }
        tolerance *= 2.0;
    }
}

/// Adds the points of the line but the last, without those that are within the tolerance of what is
/// left (Douglas and Peucker). Returns how far the furthest one that is left out is.
fn simplify(line: &[Point], tolerance: f64, out: &mut Vec<Point>) -> f64 {
    let (first, last) = (line[0], line[line.len() - 1]);
    let furthest = (1..line.len().saturating_sub(1))
        .map(|k| (k, to_side(line[k], first, last)))
        .max_by(|a, b| a.1.total_cmp(&b.1));
    match furthest {
        Some((k, distance)) if distance > tolerance => {
            simplify(&line[..=k], tolerance, out).max(simplify(&line[k..], tolerance, out))
        }
        _ => {
            out.push(first);
            furthest.map_or(0.0, |(_, distance)| distance)
        }
    }
}
