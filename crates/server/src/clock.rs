//! The time of a job: how long it should take, how long it still takes and how long it took.

use crate::protocol::JobTime;
use machine::time::Times;
use std::time::{Duration, Instant};

/// With how many seconds of the job as they were counted the count is weighed against what the machine does. More
/// makes the first minutes calmer, less learns sooner that the machine is slower or faster.
const TRUST: f64 = 20.0;

/// Follows a job of one program or, on a mill, of several with a change of the tool between them.
pub struct Clock {
    programs: Vec<Times>,
    /// The program that runs or is next.
    program: usize,
    /// How long the machine has worked, up to `since`, when it began to work again.
    worked: Duration,
    since: Option<Instant>,
    started: Option<Instant>,
    ended: Option<Instant>,
    /// The last thing that is known of the way: where in the counted time the machine was, and how long it had worked then.
    known: (f64, f64),
    /// The feed that the programs are counted with, in % of what is programmed.
    pub percent: u8,
    /// Since when it is so: where in the counted time that was, how long the machine had worked, and how many times
    /// slower than counted it had been.
    base: (f64, f64, f64),
}

impl Clock {
    pub fn new(programs: Vec<Times>) -> Clock {
        Clock {
            programs,
            program: 0,
            worked: Duration::ZERO,
            since: None,
            started: None,
            ended: None,
            known: (0.0, 0.0),
            percent: 100,
            base: (0.0, 0.0, 1.0),
        }
    }

    /// The feed was changed to `percent`: takes the same programs, counted with it, and goes on from the same place in them.
    pub fn recount(&mut self, programs: Vec<Times>, percent: u8, now: Instant) {
        let worked = self.working(now);
        let slower = self.slower();
        let (at, then) = self.known;
        let here = at + (worked - then) / slower - self.before(self.program);
        let place = match (self.programs.get(self.program), programs.get(self.program)) {
            (Some(old), Some(new)) => same_place(old, new, here),
            _ => 0.0,
        };
        self.programs = programs;
        self.percent = percent;
        self.known = (self.before(self.program) + place, worked);
        self.base = (self.known.0, worked, slower);
    }

    /// How many times slower than counted the machine is.
    fn slower(&self) -> f64 {
        let (at, then) = self.known;
        let (base_at, base_then, before) = self.base;
        (then - base_then + TRUST * before) / (at - base_at + TRUST)
    }

    /// A program has started: the first one, or the next one after a change of the tool.
    pub fn start(&mut self, now: Instant) {
        // The same job once more.
        if self.ended.is_some() {
            *self = Clock::new(std::mem::take(&mut self.programs));
        }
        self.started.get_or_insert(now);
        self.since = Some(now);
    }

    /// The machine has answered so many lines of the program.
    pub fn answered(&mut self, lines: usize, now: Instant) {
        let times = self.programs.get(self.program);
        let Some(at) = times.and_then(|t| t.answered.get(lines.checked_sub(1)?)) else {
            return;
        };
        let at = self.before(self.program) + at;
        // Lines that only fill the planner say nothing of the way.
        if at > self.known.0 {
            self.known = (at, self.working(now));
        }
    }

    pub fn pause(&mut self, now: Instant) {
        self.worked += self
            .since
            .take()
            .map_or(Duration::ZERO, |since| now - since);
    }

    pub fn resume(&mut self, now: Instant) {
        self.since.get_or_insert(now);
    }

    /// The program has ended and the tool is changed.
    pub fn change(&mut self, now: Instant) {
        self.pause(now);
        self.program += 1;
        self.known = (self.before(self.program), self.worked.as_secs_f64());
    }

    /// The job has ended, in any way.
    pub fn end(&mut self, now: Instant) {
        if self.started.is_some() && self.ended.is_none() {
            self.pause(now);
            self.ended = Some(now);
        }
    }

    /// The counted time of the programs before this one.
    fn before(&self, program: usize) -> f64 {
        self.programs.iter().take(program).map(|t| t.total).sum()
    }

    fn working(&self, now: Instant) -> f64 {
        (self.worked + self.since.map_or(Duration::ZERO, |since| now - since)).as_secs_f64()
    }

    pub fn time(&self, now: Instant) -> JobTime {
        let total = self.before(self.programs.len());
        let worked = self.working(now);
        let (at, then) = self.known;
        // What is left takes as much more or less than it was counted as what is done.
        let left = (total - at) * self.slower() - (worked - then);
        let since_start = |started: Instant| (self.ended.unwrap_or(now) - started).as_secs_f64();
        let waited = self.started.map_or(0.0, since_start) - worked;
        JobTime {
            estimate: total.ceil() as u32,
            left: if self.ended.is_some() {
                0
            } else {
                left.max(0.0).ceil() as u32
            },
            worked: worked.round() as u32,
            waited: waited.max(0.0).round() as u32,
        }
    }
}

/// Where in `new` is the place that is at the time `at` of `old`, the same program with another feed: by the answered
/// lines around it.
fn same_place(old: &Times, new: &Times, at: f64) -> f64 {
    let line = old.answered.partition_point(|&time| time <= at);
    let around = |times: &Times| {
        let from = line.checked_sub(1).map_or(0.0, |k| times.answered[k]);
        (
            from,
            times.answered.get(line).copied().unwrap_or(times.total),
        )
    };
    let ((from, to), (new_from, new_to)) = (around(old), around(new));
    let part = if to > from {
        (at - from) / (to - from)
    } else {
        0.0
    };
    new_from + (new_to - new_from) * part.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A program of 100 s in which a line is answered every 10 s.
    fn program() -> Times {
        Times {
            total: 100.0,
            answered: (1..=10).map(|k| f64::from(k) * 10.0).collect(),
            end: [0.0; 3],
        }
    }

    fn times(clock: &Clock, now: Instant) -> [u32; 4] {
        let JobTime {
            estimate,
            left,
            worked,
            waited,
        } = clock.time(now);
        [estimate, left, worked, waited]
    }

    #[test]
    fn it_counts_down_also_between_the_answers_and_learns_how_fast_the_machine_is() {
        let start = Instant::now();
        let after = |s: u64| start + Duration::from_secs(s);
        let mut clock = Clock::new(vec![program()]);
        assert_eq!(times(&clock, after(5)), [100, 100, 0, 0]);
        clock.start(start);
        assert_eq!(times(&clock, after(7)), [100, 93, 7, 0]);
        // As it was counted.
        clock.answered(1, after(10));
        assert_eq!(times(&clock, after(12)), [100, 88, 12, 0]);
        // Twice as slow as it was counted: 50 s of the program are left, which is nearly 100.
        clock.answered(5, after(100));
        let [_, left, ..] = times(&clock, after(100));
        assert!((80..=100).contains(&left), "{left}");
        clock.answered(10, after(200));
        clock.end(after(200));
        assert_eq!(times(&clock, after(999)), [100, 0, 200, 0]);
    }

    #[test]
    fn after_a_change_of_the_feed_the_rest_is_counted_with_it() {
        let start = Instant::now();
        let after = |s: f64| start + Duration::from_secs_f64(s);
        let twice_as_fast = || Times {
            total: 50.0,
            answered: (1..=10).map(|k| f64::from(k) * 5.0).collect(),
            end: [0.0; 3],
        };
        let mut clock = Clock::new(vec![program()]);
        clock.start(start);
        clock.answered(4, after(40.0));
        // In the middle of the fifth line.
        clock.recount(vec![twice_as_fast()], 200, after(45.0));
        let [_, left, worked, _] = times(&clock, after(45.0));
        assert_eq!([left, worked], [28, 45]);
        assert_eq!(times(&clock, after(55.0))[1], 18);
        // What was before the change does not make the machine look slower or faster.
        clock.answered(8, after(62.5));
        assert!((10..=11).contains(&times(&clock, after(62.5))[1]));
        // And back.
        clock.recount(vec![program()], 100, after(62.5));
        assert!((20..=21).contains(&times(&clock, after(62.5))[1]));
        // The same job once more starts as it is counted then.
        clock.end(after(80.0));
        clock.start(after(100.0));
        assert_eq!(times(&clock, after(100.0))[1], 100);
    }

    #[test]
    fn a_pause_and_a_change_of_the_tool_are_counted_apart() {
        let start = Instant::now();
        let after = |s: u64| start + Duration::from_secs(s);
        let mut clock = Clock::new(vec![program(), program()]);
        clock.start(start);
        clock.pause(after(50));
        assert_eq!(times(&clock, after(80)), [200, 150, 50, 30]);
        clock.resume(after(80));
        clock.change(after(130));
        assert_eq!(times(&clock, after(190)), [200, 100, 100, 90]);
        clock.start(after(190));
        assert_eq!(times(&clock, after(200)), [200, 90, 110, 90]);
        clock.end(after(290));
        assert_eq!(times(&clock, after(999)), [200, 0, 200, 90]);
        // Once more from the start.
        clock.start(after(1000));
        assert_eq!(times(&clock, after(1001)), [200, 199, 1, 0]);
    }
}
