//! The weeding frame: cuts that are not part of the drawing and make the waste foil easy to
//! pull off.

/// The frame that is cut around a job of the knife.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// Between the shapes and the rectangle around them, in mm.
    pub margin: f64,
    /// Also cut straight lines across the frame wherever one crosses no shape, so that the waste
    /// comes off in pieces.
    pub divide: bool,
}

/// The smallest and the largest x and y of some points.
type Bounds = [f64; 4];

/// The gaps between the shapes along one axis: the middles of the stretches inside `low..high`
/// that no shape covers, between two shapes.
fn gaps(mut covered: Vec<(f64, f64)>) -> Vec<f64> {
    covered.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut middles = Vec::new();
    let mut end = f64::NEG_INFINITY;
    for (from, to) in covered {
        if end.is_finite() && from > end {
            middles.push((end + from) / 2.0);
        }
        end = end.max(to);
    }
    middles
}

/// The cuts of a frame around shapes with these bounds: the rectangle (closed), then the
/// dividing lines (open), each from one side of the rectangle to the other.
///
/// Algorithm: the rectangle is the bounds of all the shapes, grown by the margin. A dividing line
/// is put in the middle of every gap between the shapes along x (a vertical line) and along y (a
/// horizontal one): there no shape lies on the line, so the line cuts through waste only. Shapes
/// that overlap along an axis have no gap there and get no line.
pub fn cuts(shapes: &[Bounds], frame: &Frame) -> Vec<(Vec<[f64; 2]>, bool)> {
    let Some(first) = shapes.first() else {
        return Vec::new();
    };
    let all = shapes.iter().fold(*first, |a, b| {
        [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]
    });
    let margin = frame.margin.max(0.0);
    let [x0, y0, x1, y1] = [
        all[0] - margin,
        all[1] - margin,
        all[2] + margin,
        all[3] + margin,
    ];
    let mut cuts = vec![(vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]], true)];
    if frame.divide {
        for x in gaps(shapes.iter().map(|b| (b[0], b[2])).collect()) {
            cuts.push((vec![[x, y0], [x, y1]], false));
        }
        for y in gaps(shapes.iter().map(|b| (b[1], b[3])).collect()) {
            cuts.push((vec![[x0, y], [x1, y]], false));
        }
    }
    cuts
}
