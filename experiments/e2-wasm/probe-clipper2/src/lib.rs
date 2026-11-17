//! Experiment E2, Clipper2: the crate `clipper2` wraps the C++ library of Angus Johnson. Does
//! it build for WebAssembly, and does the module run without anything but itself?

use clipper2::{EndType, FillRule, JoinType, Paths};
use std::sync::OnceLock;

fn square(x: f64, y: f64, size: f64) -> Paths {
    vec![vec![
        (x, y),
        (x + size, y),
        (x + size, y + size),
        (x, y + size),
    ]]
    .into()
}

/// The area of the union of two squares of 10 mm, the second moved by (5, 5).
pub fn union_area() -> f64 {
    let union = square(0.0, 0.0, 10.0)
        .to_clipper_subject()
        .add_clip(square(5.0, 5.0, 10.0))
        .union(FillRule::NonZero)
        .expect("union");
    union.signed_area().abs()
}

/// The area of a square of 10 mm moved outwards by 1 mm, with a mitre join: 12 * 12.
pub fn inflate_area() -> f64 {
    square(0.0, 0.0, 10.0)
        .inflate(1.0, JoinType::Miter, EndType::Polygon, 2.0)
        .signed_area()
        .abs()
}

/// Every number of this probe, with its name.
pub fn results() -> &'static [(&'static str, f64)] {
    static RESULTS: OnceLock<Vec<(&'static str, f64)>> = OnceLock::new();
    RESULTS.get_or_init(|| {
        vec![
            ("union_area", union_area()),
            ("inflate_area", inflate_area()),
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

    #[test]
    fn union_of_two_overlapping_squares_is_175() {
        assert!((union_area() - 175.0).abs() < 1e-6, "{}", union_area());
    }

    #[test]
    fn inflated_square_with_mitre_joins_is_144() {
        assert!((inflate_area() - 144.0).abs() < 1e-6, "{}", inflate_area());
    }
}
