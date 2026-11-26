//! How far to move objects to align them or to spread them out. Each object is given by its
//! bounds, and the answer is a move for each, in the same order.

use kurbo::{Rect, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    CenterX,
    Right,
    Top,
    CenterY,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// Moves every object to the edge or the centre of the bounds of all of them.
pub fn offsets(bounds: &[Rect], how: Align) -> Vec<Vec2> {
    let Some(all) = bounds.iter().copied().reduce(|a, b| a.union(b)) else {
        return Vec::new();
    };
    bounds
        .iter()
        .map(|b| match how {
            Align::Left => Vec2::new(all.x0 - b.x0, 0.0),
            Align::Right => Vec2::new(all.x1 - b.x1, 0.0),
            Align::CenterX => Vec2::new(all.center().x - b.center().x, 0.0),
            Align::Top => Vec2::new(0.0, all.y0 - b.y0),
            Align::Bottom => Vec2::new(0.0, all.y1 - b.y1),
            Align::CenterY => Vec2::new(0.0, all.center().y - b.center().y),
        })
        .collect()
}

/// Spreads the objects out with equal gaps between them, in the order of their left (or top)
/// edges. The first and the last stay where they are, and fewer than three are not moved.
pub fn distribute(bounds: &[Rect], axis: Axis) -> Vec<Vec2> {
    let mut moves = vec![Vec2::ZERO; bounds.len()];
    if bounds.len() < 3 {
        return moves;
    }
    let horizontal = axis == Axis::Horizontal;
    let start = |r: &Rect| if horizontal { r.x0 } else { r.y0 };
    let end = |r: &Rect| if horizontal { r.x1 } else { r.y1 };
    let mut order: Vec<usize> = (0..bounds.len()).collect();
    order.sort_by(|&a, &b| start(&bounds[a]).total_cmp(&start(&bounds[b])));
    let first = start(&bounds[order[0]]);
    let last = end(&bounds[order[bounds.len() - 1]]);
    let sizes: f64 = bounds.iter().map(|r| end(r) - start(r)).sum();
    let gap = (last - first - sizes) / (bounds.len() - 1) as f64;
    let mut at = first;
    for &k in &order[..order.len() - 1] {
        let shift = at - start(&bounds[k]);
        moves[k] = if horizontal {
            Vec2::new(shift, 0.0)
        } else {
            Vec2::new(0.0, shift)
        };
        at += end(&bounds[k]) - start(&bounds[k]) + gap;
    }
    moves
}
