//! Joins what overlaps in a text, so that no cut goes through a letter: letters of a script that
//! touch, letters with little space, and the parts that a letter is made of.

use cavalier_contours::polyline::{
    BooleanOp, BooleanResultInfo, PlineSource, PlineSourceMut, Polyline,
};
use doc::{BezPath, Rect};

/// A closed curve and its polygon.
#[derive(Clone)]
struct Contour {
    curve: BezPath,
    polygon: Polyline,
    bounds: Rect,
}

impl Contour {
    fn of_curve(curve: BezPath) -> Option<Self> {
        let path = geom::flatten(&curve, "").into_iter().next()?;
        let mut polygon = Polyline::new_closed();
        for p in &path.points {
            polygon.add(p[0], p[1], 0.0);
        }
        Contour::new(curve, polygon)
    }

    fn of_polygon(polygon: Polyline) -> Option<Self> {
        let mut curve = BezPath::new();
        for (k, v) in polygon.iter_vertexes().enumerate() {
            if k == 0 {
                curve.move_to((v.x, v.y));
            } else {
                curve.line_to((v.x, v.y));
            }
        }
        curve.close_path();
        Contour::new(curve, polygon)
    }

    /// `None` for a speck with no area, such as where two outlines share an edge.
    fn new(curve: BezPath, polygon: Polyline) -> Option<Self> {
        let polygon = polygon.remove_repeat_pos(1e-5).unwrap_or(polygon);
        let bounds = geom::bounds(std::slice::from_ref(&curve), doc::Affine::IDENTITY)?;
        (polygon.vertex_count() > 2 && polygon.area().abs() > 1e-6).then_some(Contour {
            curve,
            polygon,
            bounds,
        })
    }

    /// This one lies inside the other one, when they do not cross.
    fn is_inside(&self, other: &Contour) -> bool {
        other.bounds.contains_rect(self.bounds)
            && self
                .polygon
                .get(0)
                .is_some_and(|v| other.polygon.winding_number(v.pos()) != 0)
    }

    /// What is left of this one without the other one.
    fn without(&self, other: &Contour) -> Vec<Contour> {
        let rest = self.polygon.boolean(&other.polygon, BooleanOp::Not);
        match rest.result_info {
            BooleanResultInfo::Disjoint | BooleanResultInfo::InvalidInput => vec![self.clone()],
            _ => of_all(rest.pos_plines),
        }
    }

    fn common(&self, other: &Contour) -> Vec<Contour> {
        of_all(
            self.polygon
                .boolean(&other.polygon, BooleanOp::And)
                .pos_plines,
        )
    }
}

fn of_all(plines: Vec<cavalier_contours::polyline::BooleanResultPline<Polyline>>) -> Vec<Contour> {
    plines
        .into_iter()
        .filter_map(|result| Contour::of_polygon(result.pline))
        .collect()
}

/// A piece of material with its holes.
struct Shape {
    outer: Contour,
    holes: Vec<Contour>,
}

impl Shape {
    /// The two as one, or `None` when they do not overlap.
    fn with(&self, other: &Shape) -> Option<Shape> {
        let (a, b) = (&self.outer, &other.outer);
        if !a.bounds.overlaps(b.bounds) {
            return None;
        }
        let both = a.polygon.boolean(&b.polygon, BooleanOp::Or);
        let within = |inner: &Contour, shape: &Shape| {
            shape.holes.iter().any(|hole| {
                inner.is_inside(hole)
                    && matches!(
                        hole.polygon
                            .boolean(&inner.polygon, BooleanOp::Or)
                            .result_info,
                        BooleanResultInfo::Pline2InsidePline1
                    )
            })
        };
        let outer = match both.result_info {
            BooleanResultInfo::InvalidInput | BooleanResultInfo::Disjoint => return None,
            BooleanResultInfo::Pline1InsidePline2 if within(a, other) => return None,
            BooleanResultInfo::Pline2InsidePline1 if within(b, self) => return None,
            BooleanResultInfo::Pline1InsidePline2 => b.clone(),
            BooleanResultInfo::Pline2InsidePline1 | BooleanResultInfo::Overlapping => a.clone(),
            BooleanResultInfo::Intersected => of_all(both.pos_plines).into_iter().next()?,
        };
        // Space that they close in between them, and what both leave free of the holes.
        let mut holes = of_all(both.neg_plines);
        holes.extend(self.holes.iter().flat_map(|hole| hole.without(b)));
        holes.extend(other.holes.iter().flat_map(|hole| hole.without(a)));
        for hole in &self.holes {
            holes.extend(other.holes.iter().flat_map(|theirs| hole.common(theirs)));
        }
        Some(Shape { outer, holes })
    }
}

/// The shapes of a letter. The largest curve is an outline, those that go the other way round are holes.
fn shapes(letter: &BezPath) -> Vec<Shape> {
    let contours: Vec<Contour> = letter
        .subpaths()
        .filter_map(|part| Contour::of_curve(part.iter().copied().collect()))
        .collect();
    let area = |contour: &Contour| contour.polygon.area();
    let Some(largest) = contours
        .iter()
        .map(area)
        .max_by(|a, b| a.abs().total_cmp(&b.abs()))
    else {
        return Vec::new();
    };
    let (outer, holes): (Vec<Contour>, Vec<Contour>) = contours
        .into_iter()
        .partition(|contour| area(contour) * largest > 0.0);
    let mut shapes: Vec<Shape> = outer
        .into_iter()
        .map(|outer| Shape {
            outer,
            holes: Vec::new(),
        })
        .collect();
    for hole in holes {
        // The smallest one around it. A hole in nothing is not there.
        let around = shapes
            .iter_mut()
            .filter(|shape| hole.is_inside(&shape.outer))
            .min_by(|a, b| area(&a.outer).abs().total_cmp(&area(&b.outer).abs()));
        if let Some(shape) = around {
            shape.holes.push(hole);
        }
    }
    shapes
}

/// A path for every piece of the letters. What overlaps nothing keeps its curves.
pub(crate) fn joined(letters: &[BezPath]) -> Vec<BezPath> {
    let mut done: Vec<Shape> = Vec::new();
    for mut shape in letters.iter().flat_map(shapes) {
        while let Some((k, both)) = done
            .iter()
            .enumerate()
            .find_map(|(k, other)| Some((k, other.with(&shape)?)))
        {
            done.remove(k);
            shape = both;
        }
        done.push(shape);
    }
    done.into_iter()
        .map(|shape| {
            let mut path = shape.outer.curve;
            path.extend(shape.holes.iter().flat_map(|hole| hole.curve.iter()));
            path
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use doc::{Affine, PathEl};

    /// A square ring, or a full square when there is no width.
    fn square(x: f64, side: f64, ring: Option<f64>) -> BezPath {
        let mut path = BezPath::new();
        let mut add = |from: f64, side: f64, back: bool| {
            let mut corners = [[0.0, 0.0], [side, 0.0], [side, side], [0.0, side]];
            if back {
                corners.reverse();
            }
            for (k, [cx, cy]) in corners.into_iter().enumerate() {
                let p = doc::Point::new(x + from + cx, from + cy);
                path.push(if k == 0 {
                    PathEl::MoveTo(p)
                } else {
                    PathEl::LineTo(p)
                });
            }
            path.close_path();
        };
        add(0.0, side, false);
        if let Some(ring) = ring {
            add(ring, side - 2.0 * ring, true);
        }
        path
    }

    /// The number of pieces, the number of closed curves, and the area of the material.
    fn of(letters: &[BezPath]) -> (usize, usize, f64) {
        let paths = joined(letters);
        let area = paths.iter().map(|path| {
            let parts: Vec<f64> = path
                .subpaths()
                .map(|part| doc::Shape::area(&part).abs())
                .collect();
            parts[0] - parts[1..].iter().sum::<f64>()
        });
        let curves = paths.iter().map(|path| path.subpaths().count()).sum();
        (paths.len(), curves, area.sum())
    }

    #[test]
    fn rings_and_squares() {
        let close = |got: (usize, usize, f64), wanted: (usize, usize, f64)| {
            assert!(
                (got.0, got.1) == (wanted.0, wanted.1) && (got.2 - wanted.2).abs() < 1e-3,
                "{got:?} and not {wanted:?}"
            );
        };
        let ring = || square(0.0, 10.0, Some(2.0));
        let inner = Affine::translate((3.0, 3.0)) * square(0.0, 4.0, None);
        // A piece in the hole of another stays there.
        close(of(&[ring(), inner.clone()]), (2, 3, 64.0 + 16.0));
        close(of(&[inner, ring()]), (2, 3, 64.0 + 16.0));
        // A square over the ring hides a part of its hole.
        close(
            of(&[ring(), square(5.0, 10.0, None)]),
            (1, 2, 64.0 + 100.0 - 32.0),
        );
        // Two rings: what is free of both, and what is common to both holes.
        close(
            of(&[ring(), square(5.0, 10.0, Some(2.0))]),
            (1, 4, 150.0 - 18.0 - 6.0 - 18.0),
        );
        // Inside the material, and the same twice.
        close(
            of(&[
                square(0.0, 10.0, None),
                Affine::translate((3.0, 3.0)) * square(0.0, 2.0, None),
            ]),
            (1, 1, 100.0),
        );
        close(of(&[ring(), ring()]), (1, 2, 64.0));
        // Three in a row, the last of which joins the first two.
        close(
            of(&[
                square(0.0, 4.0, None),
                square(6.0, 4.0, None),
                square(3.0, 4.0, None),
            ]),
            (1, 1, 40.0),
        );
    }
}
