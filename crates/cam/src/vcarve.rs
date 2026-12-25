//! Carving with a V bit: it goes as deep as the shape is wide, so its edges come out as they are drawn and the corners
//! sharp.
//!
//! Algorithm: at every point of the outline stands the largest circle that touches the outline there from the inside and
//! crosses it nowhere. The tip of the bit goes through the middles of these circles, so deep that the bit is as wide as the circle
//! at the top of the material. Going around an outline, the middles make one closed way without a jump: in the
//! middle of a stroke, up into every sharp corner, and along the wall where the shape is wider than the bit may cut. A stroke has two walls, so
//! its middle is gone through twice.
//!
//! The circle is found straight from every piece of the outline, with no diagram of the whole shape: there is
//! one formula for a line and one for its end, and the smallest circle holds.

use crate::order::inside;
use geom::svg::FLATTEN_TOLERANCE_MM;

type Point = [f64; 2];

/// The outline is made of straight pieces, which are this far from the curve. The circle may cross it by as much, or it would be tiny at every joint
/// of two pieces of a curve.
const TOLERANCE: f64 = FLATTEN_TOLERANCE_MM;
/// How far from each other the points of the outline are at most at which a circle is looked for, in mm, and their middles.
const STEP: f64 = 0.25;
/// Two pieces that turn more than this are a corner, in which the bit goes up to the surface: the cosine of 30 degrees.
const CORNER: f64 = 0.866;
/// A corner that points into the shape is gone around when it turns more than this, in radians.
const TURN: f64 = 0.15;

/// A straight piece of an outline, with the shape on its left.
#[derive(Clone, Copy)]
struct Edge {
    from: Point,
    to: Point,
    along: Point,
    /// Into the shape.
    normal: Point,
    length: f64,
}

/// The circle that touches the outline at a point.
#[derive(Clone, Copy)]
struct Ball {
    at: Point,
    normal: Point,
    radius: f64,
}

impl Ball {
    /// The middle of the largest one of at most this radius.
    fn middle(&self, most: f64) -> [f64; 3] {
        let radius = self.radius.min(most);
        [
            self.at[0] + self.normal[0] * radius,
            self.at[1] + self.normal[1] * radius,
            radius,
        ]
    }
}

fn minus(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn edges(ring: &[Point]) -> Vec<Edge> {
    let next = |k: usize| ring[(k + 1) % ring.len()];
    let pieces = ring.iter().enumerate().map(|(k, &from)| (from, next(k)));
    pieces
        .filter_map(|(from, to)| {
            let way = minus(to, from);
            let length = way[0].hypot(way[1]);
            let along = [way[0] / length, way[1] / length];
            (length > 1e-9).then_some(Edge {
                from,
                to,
                along,
                normal: [-along[1], along[0]],
                length,
            })
        })
        .collect()
}

/// The largest circle that touches the outline at `at`, with its middle in the direction of `normal`.
fn ball(at: Point, normal: Point, walls: &[Edge], most: f64) -> Ball {
    let mut radius = most;
    for wall in walls {
        // The end of the piece: the other end is that of the piece before.
        let way = minus(wall.from, at);
        let (far, ahead) = (dot(way, way), dot(way, normal) - TOLERANCE);
        if ahead > 0.0 && far > TOLERANCE * TOLERANCE {
            radius = radius.min((far - TOLERANCE * TOLERANCE) / (2.0 * ahead));
        }
        // The piece itself, when the circle touches it between its ends.
        let apart = 1.0 - dot(normal, wall.normal);
        if apart > 1e-9 {
            let this = (dot(minus(at, wall.from), wall.normal) + TOLERANCE) / apart;
            if this >= 0.0 && this < radius {
                let middle = [at[0] + normal[0] * this, at[1] + normal[1] * this];
                let foot = dot(minus(middle, wall.from), wall.along);
                if (0.0..=wall.length).contains(&foot) {
                    radius = this;
                }
            }
        }
    }
    Ball { at, normal, radius }
}

/// The circles between two that `of` gives, as many as are needed for their middles to be close to each other.
fn between(of: &dyn Fn(f64) -> Ball, from: f64, to: f64, most: f64, balls: &mut Vec<Ball>) {
    let ([ax, ay, ar], [bx, by, br]) = (of(from).middle(most), of(to).middle(most));
    let apart = (bx - ax).hypot(by - ay).max((br - ar).abs());
    if apart > STEP && to - from > 1e-3 {
        let middle = (from + to) / 2.0;
        between(of, from, middle, most, balls);
        balls.push(of(middle));
        between(of, middle, to, most, balls);
    }
}

/// The circles around one outline of an area, whose all walls are given.
fn around(ring: &[Edge], walls: &[Edge], most: f64) -> Vec<Ball> {
    let mut balls: Vec<Ball> = Vec::new();
    for (k, edge) in ring.iter().enumerate() {
        // Only walls that a circle at this piece can reach.
        let reach = 2.0 * most + 2.0 * TOLERANCE;
        let near: Vec<Edge> = walls
            .iter()
            .filter(|wall| {
                (0..2).all(|axis| {
                    let low = edge.from[axis].min(edge.to[axis]) - reach;
                    let high = edge.from[axis].max(edge.to[axis]) + reach;
                    wall.from[axis].max(wall.to[axis]) >= low
                        && wall.from[axis].min(wall.to[axis]) <= high
                })
            })
            .copied()
            .collect();
        // By the way along the piece in mm, and not at its ends, where two pieces of a curve meet.
        let here = |way: f64| {
            let at = [
                edge.from[0] + edge.along[0] * way,
                edge.from[1] + edge.along[1] * way,
            ];
            ball(at, edge.normal, &near, most)
        };
        let next = &ring[(k + 1) % ring.len()];
        let turn = cross(edge.along, next.along);
        let before = cross(ring[(k + ring.len() - 1) % ring.len()].along, edge.along);
        // A piece of a curve is touched right only in its middle: a circle at its end would cross the piece beside it.
        let curve = edge.length * turn.max(before) / 8.0;
        let count = if curve > 0.0 && curve < 2.0 * TOLERANCE {
            1
        } else {
            (edge.length / STEP).ceil().max(1.0) as usize
        };
        let place = |step: usize| edge.length * (step as f64 + 0.5) / count as f64;
        balls.push(here(place(0)));
        for step in 1..count {
            between(&here, place(step - 1), place(step), most, &mut balls);
            balls.push(here(place(step)));
        }
        let cosine = dot(edge.along, next.along);
        // Around the corner by the angle; to the left it is below 0.
        let angle = (-turn).atan2(cosine);
        let here = |turned: f64| {
            let (sin, cos) = (-turned).sin_cos();
            let [x, y] = edge.normal;
            let normal = [x * cos - y * sin, x * sin + y * cos];
            ball(edge.to, normal, &near, most)
        };
        if turn > 0.0 && cosine < CORNER {
            balls.push(Ball {
                at: edge.to,
                normal: edge.normal,
                radius: 0.0,
            });
        } else if angle > TURN {
            balls.push(here(0.0));
            between(&here, 0.0, angle, most, &mut balls);
            balls.push(here(angle));
        } else {
            // A joint of a curve.
            balls.push(here(angle / 2.0));
        }
    }
    balls
}

/// An area with its holes, and the circles around each of its outlines.
pub(crate) struct Area {
    pub outlines: Vec<Vec<Point>>,
    rings: Vec<Vec<Ball>>,
}

impl Area {
    /// The areas of outlines that have the shape on their left, with circles of at most this radius.
    pub fn of(outer: Vec<Vec<Point>>, holes: Vec<Vec<Point>>, most: f64) -> Vec<Area> {
        let size = |ring: &[Point]| {
            let next = |k: usize| ring[(k + 1) % ring.len()];
            let twice = |(k, a): (usize, &Point)| a[0] * next(k)[1] - a[1] * next(k)[0];
            ring.iter().enumerate().map(twice).sum::<f64>().abs()
        };
        let sizes: Vec<f64> = outer.iter().map(|ring| size(ring)).collect();
        let mut areas: Vec<Vec<Vec<Point>>> = outer.into_iter().map(|ring| vec![ring]).collect();
        for hole in holes {
            // The smallest area around it.
            let owner = (0..areas.len())
                .filter(|&k| inside(&areas[k][0], hole[0]))
                .min_by(|&a, &b| sizes[a].total_cmp(&sizes[b]));
            if let Some(owner) = owner {
                areas[owner].push(hole);
            }
        }
        areas
            .into_iter()
            .map(|outlines| {
                let rings: Vec<Vec<Edge>> = outlines.iter().map(|ring| edges(ring)).collect();
                let walls = rings.concat();
                Area {
                    rings: rings
                        .iter()
                        .map(|ring| around(ring, &walls, most))
                        .collect(),
                    outlines,
                }
            })
            .collect()
    }

    /// The closed ways of the tip for circles of at most this radius, each point with the radius there, from where
    /// it is smallest. A way that is all done with circles up to `done` is left out.
    pub fn ways(&self, most: f64, done: f64) -> Vec<Vec<[f64; 3]>> {
        let radius = |ball: &Ball| ball.radius.min(most);
        self.rings
            .iter()
            .filter(|ring| ring.iter().any(|ball| radius(ball) > done))
            .map(|ring| {
                let start = (0..ring.len())
                    .min_by(|&a, &b| radius(&ring[a]).total_cmp(&radius(&ring[b])))
                    .unwrap_or(0);
                let balls = ring[start..].iter().chain(&ring[..=start]);
                thinned(&balls.map(|ball| ball.middle(most)).collect::<Vec<_>>())
            })
            .collect()
    }
}

/// The way without the points that it does not need within a part of the tolerance.
fn thinned(way: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let far = |a: [f64; 3], b: [f64; 3], p: [f64; 3]| {
        let d: [f64; 3] = std::array::from_fn(|k| b[k] - a[k]);
        let v: [f64; 3] = std::array::from_fn(|k| p[k] - a[k]);
        let square: f64 = d.iter().map(|d| d * d).sum();
        let t = (0..3).map(|k| d[k] * v[k]).sum::<f64>() / square.max(1e-12);
        let t = t.clamp(0.0, 1.0);
        (0..3)
            .map(|k| (v[k] - d[k] * t).powi(2))
            .sum::<f64>()
            .sqrt()
    };
    let mut kept = vec![way[0]];
    let mut from = 0;
    for to in 2..way.len() {
        // A piece is not longer than this many points, so that a long straight way is not looked through again and again.
        let near = to - from < 200
            && way[from + 1..to]
                .iter()
                .all(|&p| far(way[from], way[to], p) <= TOLERANCE / 4.0);
        if !near {
            from = to - 1;
            kept.push(way[from]);
        }
    }
    kept.extend(way[1..].last());
    kept
}
