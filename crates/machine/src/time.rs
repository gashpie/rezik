//! How long a job takes, line by line, from the lines that are really sent.
//!
//! GRBL plans its moves so that it can always stop within the moves that it knows: it speeds up and slows down with
//! the acceleration of its axes, passes a corner the slower the sharper it is, and sees only as far as its planner
//! holds. The same is counted here with the settings that the machine said (`$$`), because in short moves and in
//! an engraving most of the time goes there and not into the feed.

use crate::hpgl;
use std::collections::VecDeque;

/// What limits the moves of a machine with GRBL.
#[derive(Debug, Clone, PartialEq)]
pub struct Limits {
    /// The highest speed of each axis, in mm/min (`$110` to `$112`).
    pub rate: [f64; 3],
    /// The acceleration of each axis, in mm/s² (`$120` to `$122`).
    pub acceleration: [f64; 3],
    /// How far from a corner a circle through it would pass, in mm (`$11`): more is faster in corners.
    pub junction: f64,
    /// How many moves the planner holds (the first number of `[OPT:...]`).
    pub blocks: usize,
}

impl Default for Limits {
    /// For a machine that does not say them.
    fn default() -> Self {
        Limits {
            rate: [5000.0; 3],
            acceleration: [500.0; 3],
            junction: 0.01,
            blocks: 15,
        }
    }
}

impl Limits {
    /// Takes over what the lines of `$$` say, such as `$120=800.000`. A value that cannot be is left out.
    pub fn read(&mut self, lines: &[String]) {
        for line in lines {
            let Some((name, value)) = line.trim().split_once('=') else {
                continue;
            };
            // Some machines explain the value after it.
            let value = value.split_whitespace().next().and_then(|v| v.parse().ok());
            let Some(value) = value.filter(|v: &f64| v.is_finite() && *v > 0.0) else {
                continue;
            };
            match name.trim() {
                "$11" => self.junction = value,
                "$110" => self.rate[0] = value,
                "$111" => self.rate[1] = value,
                "$112" => self.rate[2] = value,
                "$120" => self.acceleration[0] = value,
                "$121" => self.acceleration[1] = value,
                "$122" => self.acceleration[2] = value,
                _ => {}
            }
        }
    }

    /// The most that a limit of the axes allows in a direction.
    fn along(limit: &[f64; 3], direction: &[f64; 3]) -> f64 {
        (0..3)
            .filter(|&k| direction[k].abs() > 1e-9)
            .map(|k| limit[k] / direction[k].abs())
            .fold(f64::INFINITY, f64::min)
    }
}

/// When the lines of a program are done, in seconds from its start.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Times {
    /// How long the whole program takes.
    pub total: f64,
    /// When the machine answers each line. That is earlier than when it has carried it out, because it answers when
    /// it has put the move into its planner.
    pub answered: Vec<f64>,
    /// Where the program ends, in the coordinates of the work.
    pub end: [f64; 3],
}

struct Move {
    line: usize,
    length: f64,
    direction: [f64; 3],
    /// In mm/s, and mm/s².
    speed: f64,
    acceleration: f64,
    /// The time in which the line comes over the serial line. The machine cannot be faster than that for long.
    transfer: f64,
}

/// Counts through a program of G-code that starts at `from`, in the coordinates of the work, with the feed at `percent`
/// of what is programmed.
pub fn grbl(lines: &[String], limits: &Limits, from: [f64; 3], baud: u32, percent: u8) -> Times {
    let mut times = Times {
        answered: Vec::with_capacity(lines.len()),
        end: from,
        ..Times::default()
    };
    // When each line is done, for the lines that are counted already.
    let mut moves: Vec<Move> = Vec::new();
    let mut planned: VecDeque<f64> = VecDeque::new();
    let (mut rapid, mut relative, mut feed) = (true, false, 0.0);
    for (index, line) in lines.iter().enumerate() {
        let mut to = times.end;
        let (mut dwell, mut stop) = (0.0, false);
        for word in line.split_whitespace() {
            let value = || word.get(1..).and_then(|v| v.parse::<f64>().ok());
            match (word, word.as_bytes()[0]) {
                ("G0", _) => rapid = true,
                ("G1", _) => rapid = false,
                ("G90", _) => relative = false,
                ("G91", _) => relative = true,
                // They wait until the machine stands.
                ("G4" | "M3" | "M4" | "M5" | "M8" | "M9", _) => stop = true,
                (_, b'P') => dwell = value().unwrap_or(0.0),
                (_, b'F') => feed = value().unwrap_or(feed),
                (_, axis @ b'X'..=b'Z') => {
                    if let Some(value) = value() {
                        let axis = usize::from(axis - b'X');
                        to[axis] = if relative {
                            times.end[axis] + value
                        } else {
                            value
                        };
                    }
                }
                _ => {}
            }
        }
        let way: [f64; 3] = std::array::from_fn(|k| to[k] - times.end[k]);
        let length = way.iter().map(|w| w * w).sum::<f64>().sqrt();
        if length > 1e-9 {
            let direction = way.map(|w| w / length);
            let fastest = Limits::along(&limits.rate, &direction);
            let speed = if rapid || feed <= 0.0 {
                fastest
            } else {
                fastest.min(feed * f64::from(percent) / 100.0)
            };
            moves.push(Move {
                line: index,
                length,
                direction,
                speed: speed / 60.0,
                acceleration: Limits::along(&limits.acceleration, &direction),
                transfer: (line.len() + 1) as f64 * 10.0 / f64::from(baud.max(1)),
            });
            times.end = to;
        }
        if stop {
            carry_out(&mut moves, limits, &mut times, &mut planned, index);
            times.total += dwell;
            planned.clear();
            times.answered.push(times.total);
        }
    }
    carry_out(&mut moves, limits, &mut times, &mut planned, lines.len());
    times
}

/// Counts the moves between two places where the machine stands, and when the lines before `end` are answered.
fn carry_out(
    moves: &mut Vec<Move>,
    limits: &Limits,
    times: &mut Times,
    planned: &mut VecDeque<f64>,
    end: usize,
) {
    // The highest speed (squared) at the start of each move, and 0 after the last one.
    let mut corners: Vec<f64> = (0..moves.len())
        .map(|k| {
            if k == 0 {
                0.0
            } else {
                corner(&moves[k - 1], &moves[k], limits)
            }
        })
        .collect();
    corners.push(0.0);
    let answered = |times: &mut Times, until: usize| {
        let last = times.answered.last().copied().unwrap_or(0.0);
        times.answered.resize(until.max(times.answered.len()), last);
    };
    let mut speed = 0.0;
    for (k, this) in moves.iter().enumerate() {
        answered(times, this.line);
        // It is put into the planner when a move there is done.
        let free = if planned.len() >= limits.blocks {
            planned.pop_front()
        } else {
            None
        };
        let last = times.answered.last().copied().unwrap_or(0.0);
        times.answered.push(free.unwrap_or(last).max(last));

        // At its end it may be so fast that it can stop within the moves that the planner sees then.
        let seen = (k + limits.blocks.max(1)).min(moves.len());
        let mut leave = 0.0;
        for later in (k + 1..seen).rev() {
            leave =
                corners[later].min(leave + 2.0 * moves[later].acceleration * moves[later].length);
        }
        let leave = f64::min(leave, speed + 2.0 * this.acceleration * this.length);
        times.total += duration(this, speed, leave).max(this.transfer);
        planned.push_back(times.total);
        speed = leave;
    }
    answered(times, end);
    moves.clear();
}

/// The highest speed, squared, at which the machine goes from one move to the next: as on a circle that touches both
/// and passes the corner at the distance `$11`, with the acceleration of the machine towards its middle.
fn corner(before: &Move, after: &Move, limits: &Limits) -> f64 {
    let most = before.speed.min(after.speed).powi(2);
    let along: f64 = (0..3)
        .map(|k| before.direction[k] * after.direction[k])
        .sum();
    if along > 0.999_999 {
        return most;
    }
    if along < -0.999_999 {
        return 0.0;
    }
    let turn: [f64; 3] = std::array::from_fn(|k| after.direction[k] - before.direction[k]);
    let size = turn.iter().map(|t| t * t).sum::<f64>().sqrt();
    let acceleration = Limits::along(&limits.acceleration, &turn.map(|t| t / size));
    // The sine of half the angle between the two moves.
    let half = ((1.0 + along) / 2.0).sqrt();
    most.min(acceleration * limits.junction * half / (1.0 - half))
}

/// How long a move takes that is entered and left at these speeds, squared.
fn duration(this: &Move, enter: f64, leave: f64) -> f64 {
    let (a, top) = (this.acceleration, this.speed.powi(2));
    let peak = (a * this.length + (enter + leave) / 2.0)
        .min(top)
        .max(enter.max(leave));
    let changing = (2.0 * peak - enter - leave) / (2.0 * a);
    (2.0 * peak.sqrt() - enter.sqrt() - leave.sqrt()) / a
        + (this.length - changing).max(0.0) / peak.sqrt()
}

/// Counts through a job of a plotter, which the driver sends at this pace.
pub fn plotter(lines: &[String], config: &hpgl::Config) -> Times {
    let mut pace = hpgl::Pace::default();
    let mut times = Times::default();
    for line in lines {
        // The driver sends a command when the one before it is done.
        times.answered.push(times.total);
        times.total += pace.take(line, config).as_secs_f64();
    }
    times
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: Limits = Limits {
        rate: [6000.0, 6000.0, 600.0],
        acceleration: [100.0; 3],
        junction: 0.01,
        blocks: 15,
    };

    fn count(program: &str) -> Times {
        let lines: Vec<String> = program.lines().map(String::from).collect();
        let times = grbl(&lines, &LIMITS, [0.0; 3], 115_200, 100);
        assert_eq!(times.answered.len(), lines.len());
        assert!(times.answered.is_sorted());
        assert!(*times.answered.last().unwrap() <= times.total);
        times
    }

    #[track_caller]
    fn close(value: f64, wanted: f64) {
        assert!((value - wanted).abs() < 1e-6, "{value} and not {wanted}");
    }

    #[test]
    fn a_move_speeds_up_and_slows_down() {
        // 10 mm/s with 100 mm/s²: 0.1 s and 0.5 mm at each end, 9 mm between.
        close(count("G1 X10 F600").total, 0.2 + 0.9);
        // Too short to get there: up and down in the middle, 2·√(L/a).
        close(count("G1 X0.25 F600").total, 2.0 * (0.25f64 / 100.0).sqrt());
        // A rapid goes as fast as its slowest axis: 10 mm/s for Z, whatever the feed was.
        close(count("G0 Z10").total, 0.2 + 0.9);
    }

    #[test]
    fn a_straight_way_in_pieces_takes_as_long_as_in_one_and_a_corner_longer() {
        let pieces: String = (1..=100)
            .map(|k| format!("G1 X{} F600\n", f64::from(k) / 10.0))
            .collect();
        close(count(&pieces).total, 1.1);
        let corner = count("G1 X5 F600\nG1 Y5").total;
        assert!(corner > 1.1 && corner < 1.2, "{corner}");
        // Back over the same way it has to stand.
        close(count("G1 X5 F600\nG1 X0").total, 1.2);
    }

    #[test]
    fn short_moves_are_slower_when_the_planner_does_not_see_far() {
        // At 100 mm/s the machine needs 50 mm to stop, and 15 moves of 0.1 mm are 1.5 mm.
        let raster: String = (1..=2000)
            .map(|k| format!("G1 X{} F6000\n", f64::from(k) / 10.0))
            .collect();
        let lines: Vec<String> = raster.lines().map(String::from).collect();
        let far = Limits {
            blocks: 2000,
            ..LIMITS
        };
        let slow = grbl(&lines, &LIMITS, [0.0; 3], 10_000_000, 100).total;
        let fast = grbl(&lines, &far, [0.0; 3], 10_000_000, 100).total;
        close(fast, 3.0);
        assert!(slow > 3.0 * fast, "{slow} {fast}");
        // And no line is carried out before it has come.
        assert!(grbl(&lines, &far, [0.0; 3], 9600, 100).total > 2000.0 * 10.0 * 10.0 / 9600.0);
    }

    /// The runs 1 and 3 of the experiment E3 on the real laser: 226.0 s and 31.7 s (`docs/experiments/e3-streaming.md`).
    #[test]
    fn an_engraving_takes_as_long_as_it_took_on_the_real_laser() {
        let laser = Limits {
            rate: [10_000.0; 3],
            acceleration: [800.0; 3],
            ..LIMITS
        };
        for (segment, feed, took) in [(0.5, 3000, 226.0), (0.05, 6000, 31.7)] {
            let job = crate::stream::raster_job(20_000, segment, feed, 0);
            let counted = grbl(&job, &laser, [0.0; 3], 115_200, 100).total;
            assert!(
                (counted / took - 1.0).abs() < 0.01,
                "{counted} and not {took}"
            );
        }
    }

    #[test]
    fn the_machine_stands_for_a_dwell_and_a_spindle() {
        close(
            count("M3 S1000\nG4 P3\nG1 X10 F600\nM5\nG1 X0").total,
            3.0 + 1.1 + 1.1,
        );
    }

    #[test]
    fn a_line_is_answered_when_the_planner_has_room_for_it() {
        let lines: String = (1..=20).map(|k| format!("G1 X{} F600\n", k * 10)).collect();
        let times = count(&format!("G90\n{lines}M5"));
        // The first 15 at once, the 16th when the first is done, the end when all is.
        close(times.answered[15], 0.0);
        close(times.answered[16], 1.05);
        close(times.answered[21], times.total);
        assert_eq!(times.end, [200.0, 0.0, 0.0]);
    }

    #[test]
    fn the_settings_are_read_as_the_machines_say_them() {
        let lines = [
            "$11=0.020",
            "$110 = 3000.000    (X-axis maximum rate, mm/min)",
            "$112=800.000",
            "$120=0",
            "$121=x",
            "ok",
        ];
        let mut limits = LIMITS;
        limits.read(&lines.map(String::from));
        assert_eq!(limits.rate, [3000.0, 6000.0, 800.0]);
        assert_eq!((limits.junction, limits.acceleration), (0.02, [100.0; 3]));
    }

    #[test]
    fn a_plotter_takes_as_long_as_its_driver_waits() {
        let lines = ["PU0,0;", "PU400,0;", "PD800,0;", "PU;"].map(String::from);
        let config = hpgl::Config {
            speed: 10.0,
            tool_time: std::time::Duration::from_millis(80),
            ..hpgl::Config::default()
        };
        let times = plotter(&lines, &config);
        close(times.total, 2.08);
        close(times.answered[3], 2.08);
        close(times.answered[2], 1.0);
    }
}
