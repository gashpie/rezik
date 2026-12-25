//! Going on with a job that was broken off, on all the programs that the regression tests have. They are read here by a
//! machine of the test, which knows nothing of the code that makes the rest.

use post::Way;
use std::fs;
use std::path::Path;

/// A piece of the way and all that the machine had set on it.
#[derive(Debug, Clone, PartialEq)]
struct Piece {
    line: usize,
    from: [f64; 3],
    to: [f64; 3],
    works: bool,
    set: String,
}

impl Piece {
    fn length(&self) -> f64 {
        (0..3)
            .map(|k| (self.to[k] - self.from[k]).powi(2))
            .sum::<f64>()
            .sqrt()
    }

    fn at(&self, mm: f64) -> [f64; 3] {
        let share = if self.length() > 0.0 {
            mm / self.length()
        } else {
            0.0
        };
        std::array::from_fn(|k| self.from[k] + (self.to[k] - self.from[k]) * share)
    }
}

/// Runs a program from a place where the head happens to stand.
fn run(lines: &[String], mut at: [f64; 3]) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let (mut power, mut feed, mut on, mut air) =
        (String::new(), String::new(), String::new(), false);
    for (line, text) in lines.iter().enumerate() {
        let mut to = at;
        let mut works = None;
        if let Some(place) = text.strip_prefix("PU").or(text.strip_prefix("PD")) {
            let (x, y) = place.trim_end_matches(';').split_once(',').unwrap();
            to = [
                x.parse::<f64>().unwrap() / 40.0,
                y.parse::<f64>().unwrap() / 40.0,
                0.0,
            ];
            works = Some(text.starts_with("PD"));
        }
        for word in text.split(' ') {
            let value = || word[1..].parse::<f64>().unwrap();
            match word {
                "G0" => works = Some(false),
                "G1" => works = Some(true),
                "M3" | "M4" | "M5" => on = word.to_string(),
                "M8" => air = true,
                "M9" => air = false,
                _ => match word.as_bytes().first() {
                    Some(b'X') => to[0] = value(),
                    Some(b'Y') => to[1] = value(),
                    Some(b'Z') => to[2] = value(),
                    Some(b'S') => power = word.to_string(),
                    Some(b'F') => feed = word.to_string(),
                    _ => {}
                },
            }
        }
        if let Some(works) = works {
            let set = format!("{on} {power} {feed} air {air}");
            pieces.push(Piece {
                line,
                from: at,
                to,
                works,
                set,
            });
            at = to;
        }
    }
    pieces
}

/// What the machine does at so many mm of its work.
fn work_at(pieces: &[Piece], mut mm: f64) -> Option<([f64; 3], &str)> {
    for piece in pieces.iter().filter(|p| p.works) {
        if mm <= piece.length() {
            return Some((piece.at(mm), &piece.set));
        }
        mm -= piece.length();
    }
    None
}

fn same(a: [f64; 3], b: [f64; 3], by: f64) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() <= by)
}

/// The programs of a folder of expected files. A file of a mill has more programs.
fn programs(folder: &str) -> Vec<(String, Vec<String>)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(folder);
    let mut all = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let mut lines: Vec<String> = Vec::new();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        for line in fs::read_to_string(&path).unwrap().lines() {
            if (line == "G21" || line == "IN;") && !lines.is_empty() {
                all.push((name.clone(), std::mem::take(&mut lines)));
            }
            if !line.starts_with(';') && !line.starts_with('(') && !line.is_empty() {
                lines.push(line.to_string());
            }
        }
        // A drawing on which this machine has nothing to do gives an empty file.
        if !lines.is_empty() {
            all.push((name, lines));
        }
    }
    assert!(!all.is_empty());
    all
}

fn all_programs() -> Vec<(String, Vec<String>)> {
    [
        "expected",
        "expected-raster",
        "expected-mill",
        "expected-hpgl",
    ]
    .into_iter()
    .flat_map(programs)
    .collect()
}

const SOMEWHERE: [f64; 3] = [123.0, 45.0, 2.0];

#[test]
fn the_rest_does_what_the_whole_job_would_have_done() {
    for (name, lines) in all_programs() {
        let whole = run(&lines, SOMEWHERE);
        let way = Way::of(&lines);
        let length: f64 = whole.iter().filter(|p| p.works).map(Piece::length).sum();
        assert!(
            (way.length - length).abs() < 1e-6 * length.max(1.0),
            "{name}: {} and not {length}",
            way.length
        );
        assert!(length > 0.0, "{name} does nothing");
        for k in 0..=60 {
            let at = length * f64::from(k) / 61.0;
            let rest = way.rest(&lines, at).unwrap();
            let after = run(&rest.lines, SOMEWHERE);
            let done: f64 = after.iter().filter(|p| p.works).map(Piece::length).sum();
            assert!(
                (done - rest.before - (length - at)).abs() < 0.1,
                "{name} from {at}: {done} mm"
            );
            // The same power, speed, spindle and air at the same place, all the way to the end.
            for step in 0..200 {
                let mm = 0.03 + (length - at) * f64::from(step) / 200.0;
                // The units of a plotter are 0.025 mm, so its last bit may be missing.
                if at + mm > length - 0.05 {
                    break;
                }
                let Some((there, set)) = work_at(&whole, at + mm) else {
                    break;
                };
                let around = [
                    work_at(&whole, (at + mm - 0.03).max(0.0)),
                    work_at(&whole, (at + mm + 0.03).min(length - 1e-6)),
                ];
                let [Some((a, before)), Some((b, behind))] = around else {
                    continue;
                };
                // Between two shapes, or two lines of an image, either end may be taken.
                if !same(a, b, 0.061) {
                    continue;
                }
                let (here, set_here) = work_at(&after, rest.before + mm)
                    .unwrap_or_else(|| panic!("{name} from {at} ends before {mm}"));
                assert!(
                    same(here, there, 0.06),
                    "{name} from {at}, after {mm}: {here:?} and not {there:?}"
                );
                assert!(
                    [set, before, behind].contains(&set_here),
                    "{name} from {at}, after {mm}: {set_here} and not {set}"
                );
            }
            // The head comes to its place with the tool off or up.
            let first = after.iter().position(|p| p.works).unwrap();
            assert!(
                first >= 1,
                "{name}: it works from where the head happens to be"
            );
            assert_eq!(
                rest.lines.last(),
                lines.last(),
                "{name}: the end of the program"
            );
        }
    }
}

#[test]
fn a_mill_goes_up_turns_on_and_goes_down_where_it_was() {
    for (name, lines) in programs("expected-mill") {
        let way = Way::of(&lines);
        for k in 0..=100 {
            let at = way.length * f64::from(k) / 101.0;
            let place = way.point(at).unwrap();
            let rest = way.rest(&lines, at).unwrap();
            let pieces = run(&rest.lines, [50.0, 60.0, -2.0]);
            let top = pieces[0].to[2];
            assert!(top >= 1.0, "{name}: it goes up only to {top}");
            assert_eq!(
                pieces[0].from[..2],
                pieces[0].to[..2],
                "{name}: straight up first"
            );
            assert!(
                !pieces[1].works && pieces[1].to[2] == top,
                "{name}: over the material"
            );
            assert!(
                pieces[1].set.starts_with("M3 S"),
                "{name}: the spindle turns before it goes down"
            );
            assert!(
                rest.lines.iter().position(|l| l.starts_with("G4 P"))
                    < rest.lines.iter().position(|l| l.starts_with("G1"))
            );
            assert!(
                pieces[2].works && same(pieces[2].to, place, 1e-3),
                "{name}: down at {place:?}"
            );
            assert_eq!(
                pieces[2].from[..2],
                pieces[2].to[..2],
                "{name}: straight down"
            );
        }
    }
}

#[test]
fn the_place_of_a_broken_job_never_leaves_anything_out() {
    for (name, lines) in all_programs() {
        let pieces = run(&lines, SOMEWHERE);
        let way = Way::of(&lines);
        let mut worked = 0.0;
        let mut starts = Vec::new();
        for piece in &pieces {
            starts.push(worked);
            worked += if piece.works { piece.length() } else { 0.0 };
        }
        // The head is anywhere on one of the moves that the machine holds, the oldest of them or a later one.
        for held in [1, 4, 19] {
            for k in (0..pieces.len()).step_by(pieces.len() / 70 + 1) {
                for later in [0, held / 2, held - 1, held] {
                    // The last time, none of the moves that are answered: the head is one further.
                    let Some(newest) = pieces.get(if later == held { k } else { k + later }) else {
                        continue;
                    };
                    let answered = newest.line + usize::from(later < held);
                    for share in [0.0, 0.3, 0.99] {
                        let piece = &pieces[k];
                        let head = piece.at(piece.length() * share);
                        let truth = starts[k]
                            + if piece.works {
                                piece.length() * share
                            } else {
                                0.0
                            };
                        for seen in [Some(head), None, Some([900.0, 900.0, 0.0])] {
                            let place = way.reached(answered, held, seen);
                            assert!(
                                place <= truth + 0.021,
                                "{name}, line {}: {place} is after {truth}",
                                piece.line
                            );
                        }
                        // And not much more is done again than what the machine held.
                        let oldest = if later == held { k } else { k + later + 1 };
                        let oldest = starts[oldest.saturating_sub(held)];
                        assert!(way.reached(answered, held, Some(head)) >= oldest - 1e-9);
                    }
                }
            }
        }
        assert_eq!(way.reached(lines.len() + 1, 0, None), way.length);
        assert_eq!(way.reached(0, 19, None), 0.0);
    }
}

#[test]
fn a_click_finds_the_pass_that_is_nearest() {
    let lines: Vec<String> = "G21\nG90\nG54\nM4 S0\nG0 X0 Y0\nG1 X100 S500 F600\nG1 Y10\nG1 X0\nG1 Y0\nG1 X100\nG1 Y10\nM5".lines().map(str::to_string).collect();
    let way = Way::of(&lines);
    assert_eq!(way.length, 330.0);
    // The first side is burned twice: 40 mm from its start, or 220 mm further.
    let (far, at) = way.place_near(40.0, -3.0, 0.0).unwrap();
    assert_eq!((far, at), (3.0, 40.0));
    assert_eq!(way.place_near(40.0, -3.0, 200.0).unwrap().1, 260.0);
    assert_eq!(way.point(260.0), Some([40.0, 0.0, 0.0]));
    assert_eq!(
        way.rest(&lines, 260.0).unwrap().lines[3..7],
        ["M4 S0", "G0 X40 Y0", "G1 X100 Y0 S500 F600", "G1 Y10"]
    );

    // The head was seen on a line that was sent and not answered yet, and on one that was.
    let head = Some([50.0, 0.0, 0.0]);
    assert_eq!(way.reached(5, 1, head), 50.0);
    assert_eq!(way.reached(6, 1, head), 50.0);
    // Both passes are possible, so it is the first one.
    assert_eq!(way.reached(10, 6, head), 50.0);

    let nothing = Way::of(&["G21".to_string(), "G0 X1 Y1".to_string(), "M5".to_string()]);
    assert_eq!(
        (nothing.point(0.0), nothing.place_near(0.0, 0.0, 0.0)),
        (None, None)
    );
}

#[test]
fn a_place_of_the_machine_is_found_in_the_drawing() {
    for bits in 0..8 {
        let profile = post::Profile {
            swap_xy: bits & 1 > 0,
            invert_x: bits & 2 > 0,
            invert_y: bits & 4 > 0,
            scale_x: 1.01,
            scale_y: 0.98,
            ..Default::default()
        };
        let (x, y) = post::jog(12.0, -34.0, &profile);
        let (a, b) = post::drawn(x, y, &profile);
        assert!(
            (a - 12.0).abs() < 2e-3 && (b + 34.0).abs() < 2e-3,
            "{a} {b}"
        );
    }
}

#[test]
fn a_mill_that_goes_on_never_plunges_at_the_feed_of_a_slope() {
    let rest = |lines: &[&str], at: f64| {
        let lines: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
        Way::of(&lines).rest(&lines, at).unwrap().lines
    };
    let job = [
        "G21",
        "M3 S1000",
        "G0 Z5",
        "G0 X0 Y0",
        "G0 Z0",
        "G1 X10 Z-1 F800",
        "G1 X30",
        "M5",
    ];
    let lines = rest(&job, 15.0);
    // 1 mm down on a way of 10.05 mm.
    assert!(lines.contains(&"G1 Z-1 F79.603".to_string()), "{lines:?}");
    let mut straight = job.to_vec();
    straight.splice(5..5, ["G1 Z-0.5 F100"]);
    let lines = rest(&straight, 15.0);
    assert!(lines.contains(&"G1 Z-1 F100".to_string()), "{lines:?}");
}
