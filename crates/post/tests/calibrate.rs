//! The calibration against a machine that is simulated here: it turns, mirrors and stretches what
//! it is told, the pattern is "cut" with a profile, "looked at", and the computed profile must
//! make the table show the screen.

use post::Profile;
use post::calibrate::{Error, LONG, SHORT, Seen, calibrate, pictures};

/// What a machine does with its coordinates before the user sees them on the table: its axes
/// may be swapped and may point the other way, and it may move more or less than it is told.
#[derive(Clone, Copy, Debug)]
struct Machine {
    swap: bool,
    flip_x: bool,
    flip_y: bool,
    /// Millimetres moved for one millimetre told, of the machine's x and y axes.
    real_x: f64,
    real_y: f64,
}

impl Machine {
    /// Where a move of the drawing ends on the table (x to the right, y towards the user).
    fn table(&self, profile: &Profile, dx: f64, dy: f64) -> (f64, f64) {
        let (mx, my) = post::jog(dx, dy, profile);
        let (mx, my) = (mx * self.real_x, my * self.real_y);
        let (a, b) = if self.swap { (my, mx) } else { (mx, my) };
        (
            if self.flip_x { -a } else { a },
            if self.flip_y { -b } else { b },
        )
    }

    /// What the user answers after the pattern was cut with `profile`.
    fn looked_at(&self, profile: &Profile) -> (Seen, f64, f64) {
        let (xx, xy) = self.table(profile, 1.0, 0.0);
        let (yx, yy) = self.table(profile, 0.0, 1.0);
        // The long side is the one along x of the drawing.
        let long = LONG * xx.hypot(xy);
        let short = SHORT * yx.hypot(yy);
        let swapped = xx.abs() < 0.5;
        // The table shows (±a, ±b), with (a, b) = (y, x) if swapped.
        let seen = if swapped {
            Seen {
                swapped,
                mirrored_x: yx < 0.0,
                mirrored_y: xy < 0.0,
            }
        } else {
            Seen {
                swapped,
                mirrored_x: xx < 0.0,
                mirrored_y: yy < 0.0,
            }
        };
        (seen, long, short)
    }
}

fn bools() -> impl Iterator<Item = (bool, bool, bool)> {
    (0..8).map(|n| (n & 1 != 0, n & 2 != 0, n & 4 != 0))
}

fn close(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3
}

#[test]
fn every_machine_shows_the_screen_after_one_calibration_from_any_profile() {
    let mut cases = 0;
    for (swap, flip_x, flip_y) in bools() {
        for (real_x, real_y) in [(1.0, 1.0), (0.98, 1.03), (1.25, 0.8)] {
            let machine = Machine {
                swap,
                flip_x,
                flip_y,
                real_x,
                real_y,
            };
            for (swap_xy, invert_x, invert_y) in bools() {
                for (scale_x, scale_y) in [(1.0, 1.0), (1.01, 0.97)] {
                    let before = Profile {
                        swap_xy,
                        invert_x,
                        invert_y,
                        scale_x,
                        scale_y,
                        power_max: 255,
                    };
                    let (seen, long, short) = machine.looked_at(&before);

                    let after = calibrate(&before, seen, long, short).unwrap();

                    let what = format!(
                        "{machine:?} from {before:?}: seen {seen:?}, {long} x {short}, gave {after:?}"
                    );
                    assert!(close(machine.table(&after, 1.0, 0.0), (1.0, 0.0)), "{what}");
                    assert!(close(machine.table(&after, 0.0, 1.0), (0.0, 1.0)), "{what}");
                    assert_eq!(after.power_max, 255, "the power is not touched");
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 8 * 3 * 8 * 2);
}

#[test]
fn a_pattern_that_lies_as_on_the_screen_at_the_right_size_changes_nothing() {
    let profile = Profile {
        swap_xy: true,
        invert_x: false,
        invert_y: true,
        scale_x: 1.002,
        scale_y: 0.998,
        power_max: 1000,
    };
    let as_drawn = Seen {
        swapped: false,
        mirrored_x: false,
        mirrored_y: false,
    };

    assert_eq!(calibrate(&profile, as_drawn, LONG, SHORT), Ok(profile));
}

#[test]
fn the_laser_of_the_maintainer_needs_y_inverted() {
    // Its first cut came out upside down (the check of milestone 2).
    let upside_down = Seen {
        swapped: false,
        mirrored_x: false,
        mirrored_y: true,
    };

    let profile = calibrate(&Profile::default(), upside_down, 100.0, 50.0).unwrap();

    assert_eq!(
        profile,
        Profile {
            invert_y: true,
            ..Profile::default()
        }
    );
}

#[test]
fn a_side_that_measures_short_makes_its_axis_go_further() {
    let as_drawn = Seen {
        swapped: false,
        mirrored_x: false,
        mirrored_y: false,
    };

    let profile = calibrate(&Profile::default(), as_drawn, 99.0, 50.5).unwrap();

    assert_eq!(profile.scale_x, 1.0101);
    assert_eq!(profile.scale_y, 0.9901);
}

#[test]
fn a_side_that_is_not_a_length_or_far_from_the_drawn_one_is_refused() {
    let as_drawn = Seen {
        swapped: false,
        mirrored_x: false,
        mirrored_y: false,
    };
    let profile = Profile::default();
    for long in [0.0, -100.0, f64::NAN, f64::INFINITY, 49.0, 201.0] {
        assert_eq!(
            calibrate(&profile, as_drawn, long, 50.0),
            Err(Error::Measure("long")),
            "{long}"
        );
    }
    // The two sides taken for each other: 50 for the long one is at the limit, 100 for the short one too.
    for short in [0.0, f64::NAN, 24.0, 101.0] {
        assert_eq!(
            calibrate(&profile, as_drawn, 100.0, short),
            Err(Error::Measure("short")),
            "{short}"
        );
    }
    assert!(calibrate(&profile, as_drawn, 100.0, 50.0).is_ok());
}

#[test]
fn the_eight_pictures_are_all_different_and_the_first_is_the_screen() {
    let all = pictures();

    assert_eq!(all.len(), 8);
    assert_eq!(all[0].1, [1, 0, 0, 1]);
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            assert_ne!(a.1, b.1);
            assert_ne!(a.0, b.0);
        }
    }
    // A picture is the pattern as a machine would lay it that answers with the same `Seen`.
    for (seen, [a, b, c, d]) in all {
        let (xx, xy) = (f64::from(a), f64::from(c));
        let (yx, yy) = (f64::from(b), f64::from(d));
        let swapped = xx.abs() < 0.5;
        let expected = if swapped {
            Seen {
                swapped,
                mirrored_x: yx < 0.0,
                mirrored_y: xy < 0.0,
            }
        } else {
            Seen {
                swapped,
                mirrored_x: xx < 0.0,
                mirrored_y: yy < 0.0,
            }
        };
        assert_eq!(seen, expected);
    }
}
