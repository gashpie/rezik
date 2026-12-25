//! The rest of a job that was broken off, made of the very lines that were sent to the machine.
//!
//! The place in a program is how many mm of its way were worked (cut, burned or drawn) before it. Moves over the
//! material have no length, so a place is never in the middle of one.

use crate::{START, mm};
use std::ops::Range;

/// The units of HPGL in a millimetre.
const UNITS: f64 = 40.0;
/// How far from its way the head may be to be taken for a place on it, in mm.
const ON_WAY: f64 = 0.1;

#[derive(Debug, Clone, PartialEq)]
struct Move {
    line: usize,
    /// In mm of the machine.
    from: [f64; 3],
    to: [f64; 3],
    /// It cuts, burns or draws.
    works: bool,
    /// The place of its start.
    start: f64,
}

impl Move {
    fn length(&self) -> f64 {
        if self.works {
            distance(self.from, self.to)
        } else {
            0.0
        }
    }

    fn point(&self, share: f64) -> [f64; 3] {
        std::array::from_fn(|k| self.from[k] + (self.to[k] - self.from[k]) * share)
    }

    /// How far a point is from it, and the place that is nearest to it. Without `z` as it is seen from above.
    fn nearest(&self, point: [f64; 3], z: bool) -> (f64, f64) {
        let axes = if z { 3 } else { 2 };
        let way: [f64; 3] = std::array::from_fn(|k| self.to[k] - self.from[k]);
        let square: f64 = way[..axes].iter().map(|w| w * w).sum();
        let along: f64 = (0..axes).map(|k| (point[k] - self.from[k]) * way[k]).sum();
        let share = if square > 0.0 {
            (along / square).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mut there = self.point(share);
        if !z {
            there[2] = point[2];
        }
        (distance(there, point), self.start + share * self.length())
    }
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
}

/// The way of the head through a program of G-code or HPGL that this crate has made.
#[derive(Debug, Clone, PartialEq)]
pub struct Way {
    moves: Vec<Move>,
    /// How many mm are worked.
    pub length: f64,
}

/// The rest of a program.
#[derive(Debug, Clone, PartialEq)]
pub struct Rest {
    pub lines: Vec<String>,
    /// How many mm are worked before the way of the program goes on: a mill cuts its way down again.
    pub before: f64,
}

/// The value of a word of G-code, such as `X10.5`.
fn word(line: &str, letter: char) -> Option<&str> {
    line.split(' ').find_map(|word| word.strip_prefix(letter))
}

/// The place that a line moves to, as far as it says it, and whether it works.
fn target(line: &str) -> Option<([Option<f64>; 3], bool)> {
    if let Some(numbers) = line.strip_prefix("PU").or_else(|| line.strip_prefix("PD")) {
        let (x, y) = numbers.strip_suffix(';')?.split_once(',')?;
        let units = |text: &str| text.parse::<f64>().ok().map(|units| units / UNITS);
        return Some((
            [Some(units(x)?), Some(units(y)?), None],
            line.starts_with("PD"),
        ));
    }
    let works = line.starts_with("G1 ");
    if !works && !line.starts_with("G0 ") {
        return None;
    }
    let axis = |letter| word(line, letter).and_then(|value| value.parse().ok());
    Some((['X', 'Y', 'Z'].map(axis), works))
}

impl Way {
    pub fn of(lines: &[String]) -> Way {
        let mut way = Way {
            moves: Vec::new(),
            length: 0.0,
        };
        let mut at = [None; 3];
        for (line, text) in lines.iter().enumerate() {
            let Some((to, works)) = target(text) else {
                continue;
            };
            // From where the head comes to its first place is not known.
            let to: [Option<f64>; 3] = std::array::from_fn(|k| to[k].or(at[k]));
            let from = std::array::from_fn(|k| at[k].or(to[k]).unwrap_or(0.0));
            let this = Move {
                line,
                from,
                to: to.map(|v| v.unwrap_or(0.0)),
                works,
                start: way.length,
            };
            way.length += this.length();
            way.moves.push(this);
            at = to;
        }
        way
    }

    /// The move on which a place is, and which share of it is done there. `None` for a way on which nothing works.
    fn find(&self, at: f64) -> Option<(&Move, f64)> {
        let end = self.moves.partition_point(|m| m.start <= at);
        // The last one that has begun; at the very end of the way it is at its end.
        let this = self.moves[..end].iter().rfind(|m| m.length() > 0.0);
        let this = this.or_else(|| self.moves.iter().find(|m| m.length() > 0.0))?;
        Some((this, ((at - this.start) / this.length()).clamp(0.0, 1.0)))
    }

    /// Where the head is at a place, in mm of the machine.
    pub fn point(&self, at: f64) -> Option<[f64; 3]> {
        self.find(at).map(|(this, share)| this.point(share))
    }

    /// The places of these moves that are nearest to a point, all that are as near as the best one but for `spread` mm.
    fn near(&self, moves: Range<usize>, point: [f64; 3], z: bool, spread: f64) -> (f64, Vec<f64>) {
        let all: Vec<(f64, f64)> = self.moves[moves]
            .iter()
            .map(|m| m.nearest(point, z))
            .collect();
        let best = all
            .iter()
            .map(|(far, _)| *far)
            .fold(f64::INFINITY, f64::min);
        let places = all.into_iter().filter(|(far, _)| *far <= best + spread);
        (best, places.map(|(_, at)| at).collect())
    }

    /// The place that is nearest to a point as it is seen from above, and how far it is. Of more passes over the same
    /// point it is the one that is nearest to another place on the way.
    pub fn place_near(&self, x: f64, y: f64, other: f64) -> Option<(f64, f64)> {
        let working = |m: &&Move| m.length() > 0.0;
        let far = |m: &Move| m.nearest([x, y, 0.0], false);
        let best = self
            .moves
            .iter()
            .filter(working)
            .map(|m| far(m).0)
            .min_by(f64::total_cmp)?;
        self.moves
            .iter()
            .filter(working)
            .map(far)
            .filter(|(distance, _)| *distance <= best + 0.05)
            .min_by(|a, b| (a.1 - other).abs().total_cmp(&(b.1 - other).abs()))
    }

    /// Up to where the program is surely done, when so many of its lines are answered. The machine holds the last ones of
    /// them, at most `held` moves, in its memory, and is on one of them: where its head was seen last tells on which. In
    /// doubt it is the earlier place, because a piece that is done twice does less harm than one that is left out.
    pub fn reached(&self, answered: usize, held: usize, head: Option<[f64; 3]>) -> f64 {
        let end = self.moves.partition_point(|m| m.line < answered);
        let begin = end.saturating_sub(held);
        let earliest = self.moves.get(begin).map_or(self.length, |m| m.start);
        // It may be on a line whose answer has not come yet.
        let end = (end + held).min(self.moves.len());
        let Some(head) = head.filter(|_| begin < end) else {
            return earliest;
        };
        let (far, places) = self.near(begin..end, head, true, 0.02);
        if far > ON_WAY {
            return earliest;
        }
        places.into_iter().fold(f64::INFINITY, f64::min)
    }

    /// The place that is so many mm before another one, but not before the last move over the material.
    pub fn back(&self, at: f64, by: f64) -> f64 {
        let end = self.moves.partition_point(|m| m.start < at);
        let lifted = self.moves[..end].iter().rfind(|m| !m.works);
        (at - by).max(lifted.map_or(0.0, |m| m.start))
    }

    /// The highest place that the tool moves over the material at.
    fn top(&self) -> f64 {
        let rapid = self.moves.iter().filter(|m| !m.works);
        rapid.map(|m| m.to[2]).fold(0.0, f64::max)
    }

    /// The program from a place on: what the machine has to know there, the way to it, and the lines after it.
    ///
    /// A laser goes there dark. A mill goes up first, starts its spindle, goes over the place and down as fast as it went
    /// down into the material before. A plotter goes there with its tool up.
    pub fn rest(&self, lines: &[String], at: f64) -> Option<Rest> {
        let (this, share) = self.find(at)?;
        let point = this.point(share).map(|v| mm((v * 1000.0).round() as i64));
        let to = this.to.map(|v| mm((v * 1000.0).round() as i64));
        let after = &lines[this.line + 1..];

        if lines.first().is_some_and(|line| line == "IN;") {
            let units = |place: [f64; 3]| [place[0], place[1]].map(|v| (v * UNITS).round() as i64);
            let ([x, y], [to_x, to_y]) = (units(this.point(share)), units(this.to));
            // What is before the first move says the speed.
            let head = lines
                .iter()
                .take_while(|line| target(line).is_none())
                .cloned();
            let mut rest: Vec<String> = head.collect();
            rest.push(format!("PU{x},{y};"));
            rest.push(format!("PD{to_x},{to_y};"));
            rest.extend_from_slice(after);
            return Some(Rest {
                lines: rest,
                before: 0.0,
            });
        }

        let before = &lines[..=this.line];
        let last = |letter| {
            before
                .iter()
                .rev()
                .find_map(|line| word(line, letter).filter(|_| line.starts_with("G1")))
        };
        let mut rest: Vec<String> = START.iter().map(|line| line.to_string()).collect();
        let feed = last('F')?;
        let Some(spindle) = before.iter().rev().find(|line| line.starts_with("M3 ")) else {
            rest.push("M4 S0".to_string());
            let air = before
                .iter()
                .rev()
                .find(|line| *line == "M8" || *line == "M9");
            rest.extend(air.filter(|line| *line == "M8").cloned());
            rest.push(format!("G0 X{} Y{}", point[0], point[1]));
            let power = last('S').unwrap_or("0");
            rest.push(format!("G1 X{} Y{} S{power} F{feed}", to[0], to[1]));
            rest.extend_from_slice(after);
            return Some(Rest {
                lines: rest,
                before: 0.0,
            });
        };
        // The feed of the last way straight down, or how fast a slanting one goes down.
        let index = self.moves.partition_point(|m| m.line <= this.line);
        let down = || {
            let moves = self.moves[..index].iter().rev();
            moves.filter(|m| m.works && m.to[2] < m.from[2] - 1e-9)
        };
        let steep = |m: &Move| (m.from[2] - m.to[2]) / m.length();
        let straight = down().find(|m| steep(m) > 0.999).or_else(|| down().next());
        let plunge = straight.and_then(|m| {
            let feed = lines[..=m.line]
                .iter()
                .rev()
                .find_map(|line| word(line, 'F').filter(|_| line.starts_with("G1")))?;
            Some(feed.parse::<f64>().ok()? * steep(m))
        });
        let plunge = plunge.map(|feed| mm((feed.max(1.0) * 1000.0).round() as i64));
        let top = self.top();
        rest.push(format!("G0 Z{}", mm((top * 1000.0).round() as i64)));
        rest.push(spindle.clone());
        rest.extend(lines.iter().find(|line| line.starts_with("G4 ")).cloned());
        rest.push(format!("G0 X{} Y{}", point[0], point[1]));
        rest.push(format!(
            "G1 Z{} F{}",
            point[2],
            plunge.as_deref().unwrap_or(feed)
        ));
        rest.push(format!("G1 X{} Y{} Z{} F{feed}", to[0], to[1], to[2]));
        rest.extend_from_slice(after);
        Some(Rest {
            lines: rest,
            before: (top - this.point(share)[2]).abs(),
        })
    }
}
