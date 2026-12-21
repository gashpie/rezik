//! Experiment E4: the offset of a tool path and a pocket with cavalier_contours.
//!
//! A: an outline outside a concave star and inside a rectangle with round corners: every vertex
//!    and every middle of a segment of the path is the radius of the tool away from the shape.
//! B: a pocket of a rectangle with a round island and a slot: rings from the wall inwards, each a
//!    step further. No point of the area that the tool can reach whole is further than the radius
//!    from a ring, and no ring comes closer to a wall than the radius.
//! C: the time of A and B for 1,000 shapes.
//!
//! Run: `cargo run --release` in this folder.

use cavalier_contours::core::math::Vector2;
use cavalier_contours::polyline::{PlineSource, PlineSourceMut, Polyline, seg_midpoint};
use cavalier_contours::shape_algorithms::{Shape, ShapeOffsetOptions};
use std::time::Instant;

/// A tool of 1/8 inch.
const RADIUS: f64 = 3.175 / 2.0;
/// 40 % of the diameter, a usual step of a pocket.
const STEP: f64 = 0.4 * 2.0 * RADIUS;
const EPS: f64 = 1e-5;

fn star(cx: f64, cy: f64, points: usize, outer: f64, inner: f64) -> Polyline {
    let mut pline = Polyline::new_closed();
    for i in 0..2 * points {
        let r = if i % 2 == 0 { outer } else { inner };
        let a = std::f64::consts::PI * i as f64 / points as f64;
        pline.add(cx + r * a.cos(), cy + r * a.sin(), 0.0);
    }
    pline
}

/// Counter clockwise, with arcs of `round` mm at the corners.
fn rounded(x: f64, y: f64, w: f64, h: f64, round: f64) -> Polyline {
    // The bulge of a quarter circle counter clockwise is tan(90° / 4).
    let b = (std::f64::consts::PI / 8.0).tan();
    let mut p = Polyline::new_closed();
    p.add(x + round, y, 0.0);
    p.add(x + w - round, y, b);
    p.add(x + w, y + round, 0.0);
    p.add(x + w, y + h - round, b);
    p.add(x + w - round, y + h, 0.0);
    p.add(x + round, y + h, b);
    p.add(x, y + h - round, 0.0);
    p.add(x, y + round, b);
    p
}

/// Clockwise: a hole.
fn circle_cw(cx: f64, cy: f64, r: f64) -> Polyline {
    let mut p = Polyline::new_closed();
    p.add(cx - r, cy, -1.0);
    p.add(cx + r, cy, -1.0);
    p
}

fn distance(plines: &[&Polyline], p: Vector2<f64>) -> f64 {
    plines
        .iter()
        .filter_map(|pline| pline.closest_point(p, EPS))
        .map(|c| c.distance)
        .fold(f64::INFINITY, f64::min)
}

/// The vertices and the middles of the segments of a path.
fn samples(pline: &Polyline) -> Vec<Vector2<f64>> {
    let mut out: Vec<_> = pline.iter_vertexes().map(|v| v.pos()).collect();
    out.extend(pline.iter_segments().map(|(a, b)| seg_midpoint(a, b)));
    out
}

/// The worst distance of a path from `radius` away from the shape.
fn outline_error(shape: &Polyline, path: &[Polyline]) -> f64 {
    path.iter()
        .flat_map(samples)
        .map(|p| (distance(&[shape], p) - RADIUS).abs())
        .fold(0.0, f64::max)
}

/// The rings of a pocket, from the wall in, until nothing is left.
fn pocket(shape: &Shape<f64>) -> Vec<Polyline> {
    let options = ShapeOffsetOptions::default();
    let mut rings = Vec::new();
    let mut offset = RADIUS;
    loop {
        // The offset of the shape as it was, not of the last ring: no error adds up.
        let ring = shape.parallel_offset(offset, &options);
        if ring.ccw_plines.is_empty() && ring.cw_plines.is_empty() {
            return rings;
        }
        rings.extend(ring.ccw_plines.into_iter().map(|p| p.polyline));
        rings.extend(ring.cw_plines.into_iter().map(|p| p.polyline));
        offset += STEP;
    }
}

fn inside(outer: &Polyline, holes: &[&Polyline], p: Vector2<f64>) -> bool {
    outer.winding_number(p) != 0 && holes.iter().all(|h| h.winding_number(p) == 0)
}

fn main() {
    println!("tool radius {RADIUS} mm, step {STEP:.3} mm\n");

    // A: outlines.
    let s = star(0.0, 0.0, 7, 30.0, 12.0);
    let outside = s.parallel_offset(-RADIUS);
    println!(
        "A star, outside: {} path(s), {} segments, worst error {:.2e} mm",
        outside.len(),
        outside[0].vertex_count(),
        outline_error(&s, &outside)
    );
    let inside_path = s.parallel_offset(RADIUS);
    println!(
        "A star, inside: {} path(s), worst error {:.2e} mm",
        inside_path.len(),
        outline_error(&s, &inside_path)
    );
    let r = rounded(0.0, 0.0, 60.0, 40.0, 5.0);
    let r_in = r.parallel_offset(RADIUS);
    let arcs = r_in[0].iter_vertexes().filter(|v| v.bulge != 0.0).count();
    println!(
        "A rounded rectangle, inside: {} path(s), {} arcs kept as arcs, worst error {:.2e} mm",
        r_in.len(),
        arcs,
        outline_error(&r, &r_in)
    );

    // B: a pocket with an island and a slot narrower than the tool at its end.
    let outer = rounded(0.0, 0.0, 60.0, 40.0, 2.0);
    let island = circle_cw(20.0, 20.0, 8.0);
    let mut slot = Polyline::new_closed();
    // A notch 2.5 mm wide, where a 3.175 mm tool does not fit, cut as a hole is cut: a second
    // hole that touches nothing, so the pocket goes around it.
    for (x, y) in [(40.0, 10.0), (40.0, 30.0), (42.5, 30.0), (42.5, 10.0)] {
        slot.add(x, y, 0.0);
    }
    let shape = Shape::from_plines([outer.clone(), island.clone(), slot.clone()]);
    let t = Instant::now();
    let rings = pocket(&shape);
    let took = t.elapsed();
    let segments: usize = rings.iter().map(|r| r.vertex_count()).sum();
    let ring_refs: Vec<&Polyline> = rings.iter().collect();
    let walls: Vec<&Polyline> = vec![&outer, &island, &slot];
    let holes = [&island, &slot];
    let (mut checked, mut worst) = (0, 0.0f64);
    let grid = 0.1;
    for i in 0..=(60.0 / grid) as i32 {
        for j in 0..=(40.0 / grid) as i32 {
            let p = Vector2::new(i as f64 * grid, j as f64 * grid);
            // A point that the tool can reach whole: the radius from every wall. The material
            // closer to a wall is what the first ring takes, by its construction.
            if !inside(&outer, &holes, p) || distance(&walls, p) < RADIUS {
                continue;
            }
            checked += 1;
            worst = worst.max(distance(&ring_refs, p));
        }
    }
    // No ring comes closer to a wall than the radius: the tool cuts nothing it must not.
    let gouge = rings
        .iter()
        .flat_map(samples)
        .map(|p| RADIUS - distance(&walls, p))
        .fold(f64::NEG_INFINITY, f64::max);
    println!("B pocket: the closest a ring comes to a wall is {:.2e} mm less than the radius", gouge);
    println!(
        "B pocket: {} rings, {} segments, in {:.2} ms; {} points checked, the furthest is {:.3} mm \
         from a ring (at most the radius {RADIUS:.3} leaves nothing)",
        rings.len(),
        segments,
        took.as_secs_f64() * 1e3,
        checked,
        worst
    );

    // C: 1,000 shapes, as a sheet of parts.
    let parts: Vec<(Polyline, Polyline)> = (0..1000)
        .map(|k| {
            let (x, y) = ((k % 40) as f64 * 70.0, (k / 40) as f64 * 70.0);
            (star(x, y, 7, 30.0, 12.0), circle_cw(x, y, 5.0))
        })
        .collect();
    let t = Instant::now();
    let mut paths = 0;
    for (outer, _) in &parts {
        paths += outer.parallel_offset(-RADIUS).len();
    }
    let outlines = t.elapsed();
    let t = Instant::now();
    let mut ring_count = 0;
    for (outer, hole) in &parts {
        ring_count += pocket(&Shape::from_plines([outer.clone(), hole.clone()])).len();
    }
    let pockets = t.elapsed();
    println!(
        "C 1,000 stars with a hole: outlines {:.1} ms ({paths} paths), pockets {:.1} ms ({ring_count} rings)",
        outlines.as_secs_f64() * 1e3,
        pockets.as_secs_f64() * 1e3
    );
}
