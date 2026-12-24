//! Filling closed shapes with rings along their outline.

use crate::mill::{areas, distance, flatten, nearest, rotated};
use crate::order::inside;
use cavalier_contours::polyline::{PlineSource, Polyline};
use cavalier_contours::shape_algorithms::{Shape, ShapeOffsetOptions};
use geom::Path;
use geom::svg::FLATTEN_TOLERANCE_MM;

/// One area of the shape made smaller: its outline, its holes and how many corners they have, what
/// the next step left of it, and the lines in it that the next step does not reach.
struct Area {
    outline: Vec<[f64; 2]>,
    holes: Vec<Vec<[f64; 2]>>,
    corners: usize,
    size: f64,
    inner: Vec<usize>,
    between: Vec<Vec<[f64; 2]>>,
}

impl Area {
    fn loops(&self) -> impl Iterator<Item = &Vec<[f64; 2]>> {
        self.holes.iter().chain([&self.outline])
    }
}

/// The lines that fill the closed paths with rings (a ring has its first point at its end again).
/// The first ring is half a gap from the outline, as wide as the beam reaches, and the others a gap
/// apart. A path inside another is a hole. The rings go from the middle out, and one area is done
/// before the next, so that the head does not go back and forth between the letters of a text.
///
/// Algorithm: the shape is made smaller a gap at a time, always from the shape as it is, so that
/// no error adds up. What is left of an area lies in it, which makes a tree of the areas; it is
/// walked from the leaves. Where an area closes between two steps, a strip up to two gaps wide
/// would stay empty: there goes the part of the ring half a gap further that is not near a ring of
/// the next step.
pub(crate) fn rings(paths: &[Path], gap: f64) -> Vec<Vec<[f64; 2]>> {
    let shape = areas(paths);
    let mut offset = gap / 2.0;
    let mut all = smaller(&shape, offset);
    let mut roots: Vec<usize> = (0..all.len()).collect();
    // The areas of the last step, as places in `all`.
    let mut last = roots.clone();
    while !last.is_empty() {
        let mut next = Vec::new();
        for area in smaller(&shape, offset + gap) {
            if let Some(outer) = owner(&all, &last, area.outline[0]) {
                let k = all.len();
                all[outer].inner.push(k);
                next.push(k);
                all.push(area);
            }
        }
        // An area that lost no corner and no hole, and is still one, closed nowhere.
        let closing: Vec<usize> = last
            .iter()
            .copied()
            .filter(|&k| match all[k].inner[..] {
                [inner] => {
                    all[inner].corners != all[k].corners
                        || all[inner].holes.len() != all[k].holes.len()
                }
                _ => true,
            })
            .collect();
        if !closing.is_empty() {
            for middle in smaller(&shape, offset + gap / 2.0) {
                let Some(outer) = owner(&all, &last, middle.outline[0]) else {
                    continue;
                };
                if closing.contains(&outer) {
                    let inner: Vec<&Vec<[f64; 2]>> = all[outer]
                        .inner
                        .iter()
                        .flat_map(|&k| all[k].loops())
                        .collect();
                    let lines: Vec<_> = middle
                        .loops()
                        .flat_map(|ring| away(ring, &inner, gap))
                        .collect();
                    all[outer].between.extend(lines);
                }
            }
        }
        last = next;
        offset += gap;
    }
    // From the outside in, and then turned round.
    let mut order = Vec::with_capacity(all.len());
    while let Some(k) = roots.pop() {
        order.push(k);
        roots.extend(&all[k].inner);
    }
    let mut lines: Vec<Vec<[f64; 2]>> = Vec::new();
    for &k in order.iter().rev() {
        for line in &all[k].between {
            let mut line = line.clone();
            if let Some(&head) = lines.last().and_then(|line| line.last())
                && distance(head, line[line.len() - 1]) < distance(head, line[0])
            {
                line.reverse();
            }
            lines.push(line);
        }
        for ring in all[k].loops() {
            let mut ring = match lines.last().and_then(|line| line.last()) {
                Some(&head) => rotated(ring, nearest(ring, head)),
                None => ring.clone(),
            };
            ring.push(ring[0]);
            lines.push(ring);
        }
    }
    lines
}

/// The parts of a closed ring that are not near any of the rings `inner`: the whole ring, closed,
/// or open lines at least a gap long. A ring half a gap from the next one is near it, in a corner
/// of 90 degrees too.
fn away(ring: &[[f64; 2]], inner: &[&Vec<[f64; 2]>], gap: f64) -> Vec<Vec<[f64; 2]>> {
    let mut points = Vec::new();
    for (k, &a) in ring.iter().enumerate() {
        let b = ring[(k + 1) % ring.len()];
        let pieces = (distance(a, b) / (gap / 2.0)).ceil().max(1.0) as usize;
        points.extend((0..pieces).map(|k| {
            let t = k as f64 / pieces as f64;
            [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
        }));
    }
    let near = |p: [f64; 2]| {
        inner
            .iter()
            .any(|ring| distance(nearest(ring, p).1, p) < 0.75 * gap)
    };
    let near: Vec<bool> = points.iter().map(|&p| near(p)).collect();
    let Some(start) = near.iter().position(|&near| near) else {
        points.push(points[0]);
        return vec![thinned(&points)];
    };
    points.rotate_left(start);
    let mut lines = vec![Vec::new()];
    for (k, &p) in points.iter().enumerate() {
        if near[(start + k) % near.len()] {
            lines.push(Vec::new());
        } else {
            lines.last_mut().expect("it starts with one").push(p);
        }
    }
    lines
        .into_iter()
        .filter(|line| line.windows(2).map(|w| distance(w[0], w[1])).sum::<f64>() >= gap)
        .map(|line| thinned(&line))
        .collect()
}

/// The areas of the shape with everything nearer than `offset` to its outline taken away.
fn smaller(shape: &Shape<f64>, offset: f64) -> Vec<Area> {
    let left = shape.parallel_offset(offset, &ShapeOffsetOptions::default());
    let points = |pline: &Polyline| {
        let mut points = flatten(pline);
        points.push(*points.first()?);
        points = thinned(&points);
        points.pop();
        Some(points).filter(|points| points.len() > 2)
    };
    let mut areas: Vec<Area> = left
        .ccw_plines
        .iter()
        .filter_map(|p| {
            Some(Area {
                outline: points(&p.polyline)?,
                holes: Vec::new(),
                corners: p.polyline.vertex_count(),
                size: p.polyline.area().abs(),
                inner: Vec::new(),
                between: Vec::new(),
            })
        })
        .collect();
    let every: Vec<usize> = (0..areas.len()).collect();
    for pline in left.cw_plines.iter().map(|p| &p.polyline) {
        let Some(hole) = points(pline) else { continue };
        if let Some(outer) = owner(&areas, &every, hole[0]) {
            areas[outer].corners += pline.vertex_count();
            areas[outer].holes.push(hole);
        }
    }
    areas
}

/// Which of the areas `among` the point lies in: the smallest whose outline is around it.
fn owner(areas: &[Area], among: &[usize], point: [f64; 2]) -> Option<usize> {
    among
        .iter()
        .copied()
        .filter(|&k| inside(&areas[k].outline, point))
        .min_by(|&a, &b| areas[a].size.total_cmp(&areas[b].size))
}

/// The line without the points that it does not need within the tolerance. A small ring in a
/// circle has as many points as the circle, and a machine cannot take so short moves at speed.
pub(crate) fn thinned(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut kept = vec![points[0]];
    let mut from = 0;
    for to in 2..points.len() {
        let (a, b) = (points[from], points[to]);
        let near = points[from + 1..to]
            .iter()
            .all(|&p| distance(nearest(&[a, b], p).1, p) <= FLATTEN_TOLERANCE_MM);
        if !near {
            from = to - 1;
            kept.push(points[from]);
        }
    }
    kept.push(points[points.len() - 1]);
    kept
}
