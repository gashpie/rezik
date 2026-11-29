//! The compensation of a drag knife, checked against a model of the knife: a tip that is dragged
//! behind the holder at the distance of the offset.

use cam::knife::{Knife, compensate};

const OFFSET: f64 = 0.25;

fn knife(overcut: f64) -> Knife {
    Knife {
        offset: OFFSET,
        overcut,
    }
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// How far `point` is from the nearest place of a path.
fn off_path(point: [f64; 2], path: &[[f64; 2]]) -> f64 {
    path.windows(2)
        .map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let t = (((point[0] - a[0]) * dx + (point[1] - a[1]) * dy) / (dx * dx + dy * dy))
                .clamp(0.0, 1.0);
            distance(point, [a[0] + t * dx, a[1] + t * dy])
        })
        .fold(f64::INFINITY, f64::min)
}

/// Where the tip of the blade goes when the holder goes along `holder`: the tip starts behind the
/// holder against `heading`, and is dragged, always at the distance of the offset.
fn dragged(holder: &[[f64; 2]], heading: [f64; 2]) -> Vec<[f64; 2]> {
    let mut tip = [
        holder[0][0] - heading[0] * OFFSET,
        holder[0][1] - heading[1] * OFFSET,
    ];
    let mut trace = vec![tip];
    for pair in holder.windows(2) {
        let steps = (distance(pair[0], pair[1]) / 0.002).ceil().max(1.0) as usize;
        for k in 1..=steps {
            let t = k as f64 / steps as f64;
            let at = [
                pair[0][0] + (pair[1][0] - pair[0][0]) * t,
                pair[0][1] + (pair[1][1] - pair[0][1]) * t,
            ];
            let back = distance(tip, at);
            tip = [
                at[0] + (tip[0] - at[0]) / back * OFFSET,
                at[1] + (tip[1] - at[1]) / back * OFFSET,
            ];
            trace.push(tip);
        }
    }
    trace
}

/// The worst distance of the dragged tip from the drawn path, and of the corners of the path
/// from the way of the tip.
fn errors(path: &[[f64; 2]], holder: &[[f64; 2]], heading: [f64; 2]) -> (f64, f64) {
    let trace = dragged(holder, heading);
    let off = trace
        .iter()
        .map(|&tip| off_path(tip, path))
        .fold(0.0, f64::max);
    let corners = path
        .iter()
        .map(|&corner| {
            trace
                .iter()
                .map(|&tip| distance(tip, corner))
                .fold(f64::INFINITY, f64::min)
        })
        .fold(0.0, f64::max);
    (off, corners)
}

fn closed(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut path = points.to_vec();
    path.push(points[0]);
    path
}

const SQUARE: [[f64; 2]; 4] = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
/// A star with sharp points and deep corners that turn the other way.
const STAR: [[f64; 2]; 8] = [
    [0.0, 5.0],
    [2.0, 2.0],
    [5.0, 0.0],
    [8.0, 2.0],
    [10.0, 5.0],
    [6.0, 4.0],
    [5.0, 9.0],
    [4.0, 4.0],
];

#[test]
fn the_tip_follows_a_square_and_reaches_its_corners() {
    let mut heading = Some([1.0, 0.0]);
    let holder = compensate(&SQUARE, true, &knife(0.0), &mut heading);

    let (off, corners) = errors(&closed(&SQUARE), &holder, [1.0, 0.0]);

    assert!(off < 0.02, "the tip leaves the path by {off} mm");
    assert!(corners < 0.02, "a corner is missed by {corners} mm");
    // The blade ends pointing along the last side.
    assert_eq!(heading, Some([0.0, -1.0]));
}

#[test]
fn without_the_compensation_the_same_knife_cuts_the_corners_round() {
    // The teeth of the test above: the holder on the path itself.
    let (_, corners) = errors(&closed(&SQUARE), &closed(&SQUARE), [1.0, 0.0]);

    assert!(corners > 0.05, "{corners}");
}

#[test]
fn sharp_corners_in_both_directions_are_cut_to_their_points() {
    let holder = compensate(&STAR, true, &knife(0.0), &mut None);
    let first = [(2.0f64 / 13f64.sqrt()), -(3.0f64 / 13f64.sqrt())];

    let (off, corners) = errors(&closed(&STAR), &holder, first);

    assert!(off < 0.02, "the tip leaves the path by {off} mm");
    assert!(corners < 0.02, "a corner is missed by {corners} mm");
}

#[test]
fn a_blade_that_points_another_way_is_turned_on_the_first_point() {
    // The cut before left the blade pointing up, and this one begins to the right.
    let line = [[0.0, 0.0], [10.0, 0.0]];
    let mut heading = Some([0.0, 1.0]);

    let holder = compensate(&line, false, &knife(0.0), &mut heading);

    // The holder comes down above the start, so that the tip is on it, and swings to the right.
    assert!(distance(holder[0], [0.0, OFFSET]) < 1e-9, "{:?}", holder[0]);
    assert!(distance(*holder.last().unwrap(), [10.0 + OFFSET, 0.0]) < 1e-9);
    let (off, ends) = errors(&line, &holder, [0.0, 1.0]);
    assert!(off < 0.02 && ends < 0.02, "{off} {ends}");
    assert_eq!(heading, Some([1.0, 0.0]));

    // Had the blade not been turned, the cut would begin beside its start.
    let straight = compensate(&line, false, &knife(0.0), &mut None);
    let trace = dragged(&straight, [0.0, 1.0]);
    assert!(distance(trace[0], [0.0, 0.0]) > 0.2);
}

#[test]
fn a_closed_path_is_cut_on_past_its_start_by_the_overcut() {
    let holder = compensate(&SQUARE, true, &knife(1.5), &mut None);

    // The tip ends 1.5 mm along the first side again.
    let trace = dragged(&holder, [1.0, 0.0]);
    let end = *trace.last().unwrap();
    assert!(distance(end, [1.5, 0.0]) < 0.02, "{end:?}");
    // The whole way is on the path.
    let (off, corners) = errors(&closed(&SQUARE), &holder, [1.0, 0.0]);
    assert!(off < 0.02 && corners < 0.02, "{off} {corners}");

    // An overcut that is longer than a side goes on around the corner.
    let holder = compensate(&SQUARE, true, &knife(12.0), &mut None);
    let end = *dragged(&holder, [1.0, 0.0]).last().unwrap();
    assert!(distance(end, [10.0, 2.0]) < 0.02, "{end:?}");

    // An open path has no overcut.
    let open = compensate(&[[0.0, 0.0], [10.0, 0.0]], false, &knife(1.5), &mut None);
    assert!(distance(*open.last().unwrap(), [10.0 + OFFSET, 0.0]) < 1e-9);
}

#[test]
fn a_curve_made_of_short_lines_is_followed_without_a_point_for_every_small_turn() {
    // A circle of the radius 5 mm in 360 pieces.
    let circle: Vec<[f64; 2]> = (0..360)
        .map(|k| {
            let angle = (k as f64).to_radians();
            [5.0 * angle.cos(), 5.0 * angle.sin()]
        })
        .collect();

    let holder = compensate(&circle, true, &knife(0.0), &mut None);

    let (off, _) = errors(&closed(&circle), &holder, [0.0, 1.0]);
    assert!(off < 0.03, "the tip leaves the circle by {off} mm");
    // One point of the holder for one of the circle, and not an arc at each.
    assert!(holder.len() <= circle.len() + 3, "{}", holder.len());
}

#[test]
fn no_offset_leaves_the_path_as_it_is_drawn() {
    let none = Knife {
        offset: 0.0,
        overcut: 0.0,
    };

    assert_eq!(compensate(&SQUARE, true, &none, &mut None), closed(&SQUARE));
    assert_eq!(
        compensate(&SQUARE[..2], false, &none, &mut None),
        SQUARE[..2].to_vec()
    );
    // A point that is there twice is there once, and a single point is not a cut.
    let twice = [[0.0, 0.0], [0.0, 0.0], [5.0, 0.0]];
    assert_eq!(compensate(&twice, false, &knife(0.0), &mut None).len(), 2);
    assert_eq!(
        compensate(&[[1.0, 1.0]], false, &knife(0.0), &mut None),
        [[1.0, 1.0]]
    );
}
