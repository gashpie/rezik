//! Filling closed shapes with parallel lines.

use crate::Path;

/// The most lines of a fill, so that a gap that is far too small does not use up the memory.
const MOST_LINES: f64 = 2_000_000.0;

/// The lines that fill the closed paths, `gap` mm apart and at `angle` degrees to the x axis.
/// Each line is its two ends. A point is inside if a line from it crosses the paths an odd number
/// of times, so a path inside another is a hole. Open paths have no area and are left out.
///
/// Algorithm: everything is turned back by the angle, so that the lines are horizontal. A line
/// lies at a whole number of gaps and a half from zero, so the lines of two shapes are on the same
/// grid. For every line its crossings with the edges are sorted and paired, and the pairs are
/// turned forth again. An edge counts for a line from its lower end up to, but not with, its upper
/// end, so that a line through a corner is cut once. Every other line runs back, and takes its
/// pieces from the other side, so that the head does not return empty.
pub fn hatch(paths: &[Path], gap: f64, angle: f64) -> Vec<[[f64; 2]; 2]> {
    if !gap.is_finite() || gap <= 0.0 || !angle.is_finite() {
        return Vec::new();
    }
    let (sin, cos) = angle.to_radians().sin_cos();
    let back = |p: &[f64; 2]| [p[0] * cos + p[1] * sin, -p[0] * sin + p[1] * cos];
    let forth = |x: f64, y: f64| [x * cos - y * sin, x * sin + y * cos];

    // The edges of the closed paths, turned back.
    let mut edges: Vec<([f64; 2], [f64; 2])> = Vec::new();
    for path in paths
        .iter()
        .filter(|path| path.closed && path.points.len() >= 3)
    {
        let turned: Vec<[f64; 2]> = path.points.iter().map(back).collect();
        for (k, &from) in turned.iter().enumerate() {
            edges.push((from, turned[(k + 1) % turned.len()]));
        }
    }
    let lowest = edges
        .iter()
        .map(|(a, b)| a[1].min(b[1]))
        .fold(f64::INFINITY, f64::min);
    let highest = edges
        .iter()
        .map(|(a, b)| a[1].max(b[1]))
        .fold(f64::NEG_INFINITY, f64::max);
    if edges.is_empty() || (highest - lowest) / gap > MOST_LINES {
        return Vec::new();
    }

    let mut lines = Vec::new();
    let mut forward = true;
    let first = (lowest / gap - 0.5).ceil() as i64;
    for k in first.. {
        let y = (k as f64 + 0.5) * gap;
        if y >= highest {
            break;
        }
        let mut crossings: Vec<f64> = edges
            .iter()
            .filter(|(a, b)| a[1].min(b[1]) <= y && y < a[1].max(b[1]))
            .map(|(a, b)| a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
            .collect();
        if crossings.len() < 2 {
            continue;
        }
        crossings.sort_by(f64::total_cmp);
        let mut pieces: Vec<[[f64; 2]; 2]> = crossings
            .as_chunks::<2>()
            .0
            .iter()
            .filter(|pair| pair[1] > pair[0])
            .map(|pair| [forth(pair[0], y), forth(pair[1], y)])
            .collect();
        if pieces.is_empty() {
            continue;
        }
        if !forward {
            pieces.reverse();
            for piece in &mut pieces {
                piece.swap(0, 1);
            }
        }
        forward = !forward;
        lines.extend(pieces);
    }
    lines
}
