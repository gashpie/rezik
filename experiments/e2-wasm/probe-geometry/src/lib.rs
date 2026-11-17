//! Experiment E2, the geometry and the document model: do these libraries build for
//! WebAssembly, and do they give the same numbers there as natively?
//!
//! Every number is computed by one function and listed in `results`. The WebAssembly module
//! exports `e2_count` and `e2_value(i)`, so a script can read them without any glue code.

use cavalier_contours::pline_closed;
use cavalier_contours::polyline::PlineSource;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use kurbo::{CubicBez, ParamCurveArclen, Point};
use rstar::{AABB, RTree};
use std::sync::OnceLock;
use toolpath::{Op, Toolpath};

/// A cubic Bézier curve, the kind of curve the editor draws.
fn bezier() -> CubicBez {
    CubicBez::new(
        Point::new(0.0, 0.0),
        Point::new(30.0, 100.0),
        Point::new(70.0, 100.0),
        Point::new(100.0, 0.0),
    )
}

/// kurbo: the length of the curve.
pub fn bezier_length() -> f64 {
    bezier().arclen(1e-9)
}

/// 10,000 points from a small deterministic generator, so that every run has the same ones.
fn points() -> Vec<[f64; 2]> {
    let mut state: u64 = 12345;
    let mut next = move || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) as f64 / (1u64 << 31) as f64 * 1000.0
    };
    (0..10_000).map(|_| [next(), next()]).collect()
}

const WINDOW: ([f64; 2], [f64; 2]) = ([100.0, 100.0], [300.0, 250.0]);

/// rstar: how many of the points lie in the window.
pub fn rtree_count() -> f64 {
    let tree = RTree::bulk_load(points());
    tree.locate_in_envelope(AABB::from_corners(WINDOW.0, WINDOW.1))
        .count() as f64
}

/// The same count without the index, to check it.
pub fn naive_count() -> f64 {
    points()
        .iter()
        .filter(|p| {
            p[0] >= WINDOW.0[0] && p[0] <= WINDOW.1[0] && p[1] >= WINDOW.0[1] && p[1] <= WINDOW.1[1]
        })
        .count() as f64
}

/// cavalier_contours: the area of a square of 10 mm moved outwards by 1 mm. The corners
/// become arcs: 100 + 4 * 10 * 1 + pi * 1^2.
pub fn offset_area() -> f64 {
    let square = pline_closed![
        (0.0, 0.0, 0.0),
        (10.0, 0.0, 0.0),
        (10.0, 10.0, 0.0),
        (0.0, 10.0, 0.0)
    ];
    // A negative offset goes to the right of a counter-clockwise polyline, which is outwards.
    let offset = square.parallel_offset(-1.0);
    assert_eq!(offset.len(), 1);
    offset[0].area()
}

fn shoelace(contour: &[[f64; 2]]) -> f64 {
    let mut sum = 0.0;
    for i in 0..contour.len() {
        let (a, b) = (contour[i], contour[(i + 1) % contour.len()]);
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum.abs() / 2.0
}

/// i_overlay: the area of the union of two squares of 10 mm, the second moved by (5, 5).
pub fn union_area() -> f64 {
    let a = vec![[0.0, 0.0], [0.0, 10.0], [10.0, 10.0], [10.0, 0.0]];
    let b = vec![[5.0, 5.0], [5.0, 15.0], [15.0, 15.0], [15.0, 5.0]];
    let shapes = a.overlay(&b, OverlayRule::Union, FillRule::NonZero);
    // The first contour of a shape is its outline, the others are holes.
    shapes
        .iter()
        .map(|shape| {
            shoelace(&shape[0]) - shape[1..].iter().map(|hole| shoelace(hole)).sum::<f64>()
        })
        .sum()
}

/// The toolpath crate of ours, the first part of the document model: build, save, load,
/// compare. The result is the number of bytes.
pub fn toolpath_roundtrip() -> f64 {
    let toolpath = Toolpath {
        ops: (0..1000)
            .map(|i| Op::Feed {
                to: toolpath::Point {
                    x: i as f64,
                    y: (i * 2) as f64,
                    z: 0.0,
                },
                power: 255,
                feed: 1000.0,
            })
            .collect(),
    };
    let bytes = toolpath::to_bytes(&toolpath).expect("save");
    let loaded = toolpath::from_bytes(&bytes).expect("load");
    assert_eq!(loaded, toolpath);
    bytes.len() as f64
}

/// Every number of this probe, with its name.
pub fn results() -> &'static [(&'static str, f64)] {
    static RESULTS: OnceLock<Vec<(&'static str, f64)>> = OnceLock::new();
    RESULTS.get_or_init(|| {
        vec![
            ("bezier_length", bezier_length()),
            ("rtree_count", rtree_count()),
            ("offset_area", offset_area()),
            ("union_area", union_area()),
            ("toolpath_bytes", toolpath_roundtrip()),
        ]
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn e2_count() -> i32 {
    results().len() as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn e2_value(index: i32) -> f64 {
    results()[index as usize].1
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::ParamCurve;

    #[test]
    fn bezier_length_matches_a_fine_polyline() {
        let curve = bezier();
        let n = 100_000;
        let polyline: f64 = (0..n)
            .map(|i| {
                let (a, b) = (
                    curve.eval(i as f64 / n as f64),
                    curve.eval((i + 1) as f64 / n as f64),
                );
                a.distance(b)
            })
            .sum();

        assert!(
            (bezier_length() - polyline).abs() < 1e-3,
            "{} against {polyline}",
            bezier_length()
        );
        assert!(bezier_length() > 100.0 && bezier_length() < 249.0);
    }

    #[test]
    fn rtree_finds_the_points_a_scan_finds() {
        assert_eq!(rtree_count(), naive_count());
        assert!(
            rtree_count() > 100.0,
            "the window should hold a few hundred points"
        );
    }

    #[test]
    fn offset_of_a_square_has_rounded_corners() {
        let expected = 100.0 + 4.0 * 10.0 + std::f64::consts::PI;

        assert!(
            (offset_area() - expected).abs() < 1e-6,
            "{} against {expected}",
            offset_area()
        );
    }

    #[test]
    fn union_of_two_overlapping_squares_is_175() {
        assert!((union_area() - 175.0).abs() < 1e-9, "{}", union_area());
    }

    #[test]
    fn toolpath_survives_the_round_trip() {
        assert!(toolpath_roundtrip() > 1000.0);
    }

    #[test]
    fn exports_give_the_listed_values() {
        assert_eq!(e2_count() as usize, results().len());
        assert_eq!(e2_value(3), union_area());
    }
}
