//! What a fake machine did, as a picture: the moves that it carried out, and not those that it was
//! meant to be sent.

use std::fmt::Write;
use std::sync::{Arc, Mutex};

/// One straight move on the table, in mm in the coordinates of the machine: x to the right and y away.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    pub from: (f64, f64),
    pub to: (f64, f64),
    /// The power or the speed of the spindle while it cut (1 for a plotter), 0 for a way in the air.
    pub power: f64,
}

/// The strokes of a machine since they were last cleared.
#[derive(Debug, Clone, Default)]
pub struct Work(Arc<Mutex<Vec<Stroke>>>);

impl Work {
    pub fn push(&self, stroke: Stroke) {
        if stroke.from != stroke.to {
            self.0.lock().unwrap().push(stroke);
        }
    }

    pub fn clear(&self) {
        self.0.lock().unwrap().clear();
    }

    pub fn strokes(&self) -> Vec<Stroke> {
        self.0.lock().unwrap().clone()
    }

    /// The picture, seen from above by who stands at the machine.
    pub fn svg(&self) -> String {
        svg(&self.strokes())
    }
}

/// Algorithm: moves that follow each other with one power are one line. The lines that cut go from
/// blue (the first) to red (the last), paler where the power is lower; the ways in the air are thin and grey. Under
/// them is a grid of 10 mm, and a line of text says what was cut.
fn svg(strokes: &[Stroke]) -> String {
    let mut lines: Vec<(f64, Vec<(f64, f64)>)> = Vec::new();
    for stroke in strokes {
        match lines.last_mut() {
            Some((power, points))
                if *power == stroke.power && points.last() == Some(&stroke.from) =>
            {
                points.push(stroke.to);
            }
            _ => lines.push((stroke.power, vec![stroke.from, stroke.to])),
        }
    }
    let bounds = |cut_only: bool| {
        let points = lines.iter().filter(|(power, _)| !cut_only || *power > 0.0);
        points.flat_map(|(_, points)| points).fold(
            (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
            |(left, near, right, far), &(x, y)| {
                (left.min(x), near.min(y), right.max(x), far.max(y))
            },
        )
    };
    let cuts = lines.iter().filter(|(power, _)| *power > 0.0).count();
    let strongest = lines
        .iter()
        .fold(0.0, |most: f64, (power, _)| most.max(*power));
    let caption = if cuts == 0 {
        "Nothing was cut.".to_string()
    } else {
        let (left, near, right, far) = bounds(true);
        let length: f64 = strokes
            .iter()
            .filter(|s| s.power > 0.0)
            .map(|s| (s.to.0 - s.from.0).hypot(s.to.1 - s.from.1))
            .sum();
        format!(
            "Cut: {:.2} × {:.2} mm, x {left:.2} to {right:.2}, y {near:.2} to {far:.2}, {length:.0} mm long. First blue, last red. Grid 10 mm.",
            right - left,
            far - near
        )
    };
    let (left, near, right, far) = if lines.is_empty() {
        (0.0, 0.0, 100.0, 100.0)
    } else {
        bounds(false)
    };
    // Whole squares of the grid, with one to spare around.
    let (left, near) = ((left / 10.0).floor() - 1.0, (near / 10.0).floor() - 1.0);
    let (right, far) = ((right / 10.0).ceil() + 1.0, (far / 10.0).ceil() + 1.0);
    let (width, height) = ((right - left) * 10.0, (far - near) * 10.0);
    // Thick enough to be seen when the whole picture is on the screen.
    let text = width.max(100.0) / 60.0;
    let thin = text / 10.0;
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" font-family=\"sans-serif\" font-size=\"{text:.2}\">\n<style>path {{ fill: none; stroke-linecap: round }}</style>\n<rect x=\"{0}\" y=\"{1}\" width=\"{2}\" height=\"{3}\" fill=\"white\"/>\n",
        left * 10.0,
        -far * 10.0,
        width.max(100.0), // the text needs it
        height + 2.0 * text
    );
    let _ = write!(
        out,
        "<path stroke=\"#dde3e6\" stroke-width=\"{thin:.3}\" d=\""
    );
    for x in left as i64..=right as i64 {
        let _ = write!(out, "M{} {}v{height}", x * 10, -far * 10.0);
    }
    for y in near as i64..=far as i64 {
        let _ = write!(out, "M{} {}h{width}", left * 10.0, -y * 10);
    }
    out.push_str("\"/>\n");
    let mut cut = 0;
    for (power, points) in &lines {
        let d: String = points
            .iter()
            .enumerate()
            .map(|(i, (x, y))| format!("{}{x:.3} {:.3}", if i == 0 { 'M' } else { 'L' }, 0.0 - y))
            .collect();
        if *power > 0.0 {
            let hue = 240.0 * (1.0 - f64::from(cut) / (cuts.max(2) - 1) as f64);
            let _ = writeln!(
                out,
                "<path stroke=\"hsl({hue:.0}, 85%, 45%)\" stroke-width=\"{:.3}\" stroke-opacity=\"{:.2}\" d=\"{d}\"/>",
                2.0 * thin,
                (power / strongest).max(0.1)
            );
            cut += 1;
        } else {
            let _ = writeln!(
                out,
                "<path stroke=\"#8a979e\" stroke-width=\"{thin:.3}\" stroke-dasharray=\"{} {}\" d=\"{d}\"/>",
                6.0 * thin,
                6.0 * thin
            );
        }
    }
    let _ = write!(
        out,
        "<text x=\"{}\" y=\"{}\" fill=\"#33424a\">{caption}</text>\n</svg>\n",
        left * 10.0 + text / 2.0,
        -near * 10.0 + 1.4 * text
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke(from: (f64, f64), to: (f64, f64), power: f64) -> Stroke {
        Stroke { from, to, power }
    }

    #[test]
    fn moves_of_one_power_are_one_line_and_the_far_side_is_up() {
        let work = Work::default();
        work.push(stroke((0.0, 0.0), (5.0, 5.0), 0.0));
        work.push(stroke((5.0, 5.0), (25.0, 5.0), 100.0));
        work.push(stroke((25.0, 5.0), (25.0, 15.0), 100.0));
        let picture = work.svg();
        assert!(picture.contains("M5.000 -5.000L25.000 -5.000L25.000 -15.000"));
        assert!(picture.contains("Cut: 20.00 × 10.00 mm"), "{picture}");
        assert!(picture.contains("30 mm long"));
        work.clear();
        assert!(work.svg().contains("Nothing was cut."));
    }
}
