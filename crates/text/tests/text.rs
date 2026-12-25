//! Texts in a small part of Noto Sans.

use doc::{Affine, BezPath, Point, Rect, Text, TextAlign};
use text::{Error, outlines};

const FONT: &[u8] = include_bytes!("fonts/NotoSans-subset.ttf");

fn text(content: &str) -> Text {
    Text {
        content: content.to_string(),
        font: String::new(),
        height: 10.0,
        spacing: 0.0,
        line_spacing: 100.0,
        align: TextAlign::Left,
    }
}

fn paths(text: &Text) -> Vec<BezPath> {
    let made = outlines(text, FONT, 0).unwrap();
    assert_eq!(made.missing, "");
    made.paths
}

fn bounds(paths: &[BezPath]) -> Rect {
    geom::bounds(paths, Affine::IDENTITY).unwrap()
}

/// How many times the paths of a text go around a point; what is cut out is 1 or -1, a hole is 0.
fn winding(paths: &[BezPath], x: f64, y: f64) -> i32 {
    use doc::Shape as _;
    paths
        .iter()
        .map(|path| path.winding(Point::new(x, y)))
        .sum()
}

fn parts(path: &BezPath) -> usize {
    path.subpaths().count()
}

#[test]
fn the_height_is_of_a_capital_letter() {
    let h = bounds(&paths(&text("H")));
    assert!((h.y0 + 10.0).abs() < 1e-3 && h.y1.abs() < 1e-3, "{h:?}");
    let larger = bounds(&paths(&Text {
        height: 35.0,
        ..text("H")
    }));
    assert!((larger.height() - 35.0).abs() < 1e-3);
    assert!((larger.width() / h.width() - 3.5).abs() < 1e-3);
}

#[test]
fn letters_have_their_holes_and_accents() {
    for (letter, pieces, all) in [
        ("H", 1, 1),
        ("O", 1, 2),
        ("B", 1, 3),
        ("8", 1, 3),
        ("i", 2, 2),
        ("ž", 2, 2),
        ("ô", 2, 3),
        ("ď", 2, 3),
    ] {
        let paths = paths(&text(letter));
        assert_eq!(paths.len(), pieces, "{letter}");
        assert_eq!(paths.iter().map(parts).sum::<usize>(), all, "{letter}");
    }
    let o = paths(&text("O"));
    let middle = bounds(&o).center();
    assert_eq!(winding(&o, middle.x, middle.y), 0);
    let slovak = text("áäčďéíĺľňóôŕšťúýž");
    assert_eq!(outlines(&slovak, FONT, 0).unwrap().missing, "");
}

#[test]
fn what_overlaps_is_joined_and_the_rest_keeps_its_curves() {
    use doc::PathEl;
    let curved = |paths: &[BezPath]| {
        paths
            .iter()
            .flat_map(|p| p.elements())
            .any(|el| matches!(el, PathEl::QuadTo(..) | PathEl::CurveTo(..)))
    };
    assert!(curved(&paths(&text("OO"))));

    // Letters over each other: one piece, and no point of it is counted twice.
    let apart = paths(&text("OO"));
    let near = Text {
        spacing: -30.0,
        ..text("OO")
    };
    let joined = paths(&near);
    assert_eq!((apart.len(), joined.len()), (2, 1));
    let one = bounds(&paths(&text("O")));
    let shift = bounds(&joined).width() - one.width();
    let single = paths(&text("O"));
    let mut both = 0;
    for i in 0..60 {
        for j in 0..40 {
            let (x, y) = (f64::from(i) * 0.313 - 0.5, 0.7 - f64::from(j) * 0.297);
            // On the outline itself the polygon of the joined letters differs by a hair.
            if [0.0, shift].iter().any(|&by| {
                single.iter().any(|path| {
                    geom::hit::on_outline(path, Affine::IDENTITY, Point::new(x - by, y), 0.02)
                })
            }) {
                continue;
            }
            let (a, b) = (
                winding(&single, x, y) != 0,
                winding(&single, x - shift, y) != 0,
            );
            assert_eq!(
                winding(&joined, x, y).abs(),
                i32::from(a || b),
                "at {x}, {y}"
            );
            both += i32::from(a && b);
        }
    }
    assert!(both > 5, "they do not overlap");
}

#[test]
fn letters_as_tight_as_can_be_are_still_joined() {
    for spacing in [-100.0, -80.0, -61.8, -45.0, -20.0, -7.0] {
        assert!(
            !paths(&Text {
                spacing,
                ..text("HOAVT ižô@8B xe")
            })
            .is_empty()
        );
    }
}

#[test]
fn lines_are_aligned_and_spaced() {
    let two = |align, line_spacing| {
        let text = Text {
            align,
            line_spacing,
            ..text("HHH\nH")
        };
        let mut paths = paths(&text);
        let last = bounds(&paths.split_off(3));
        (bounds(&paths), last)
    };
    let (long, short) = two(TextAlign::Left, 100.0);
    assert!((long.x0 - short.x0).abs() < 1e-6 && short.y0 > long.y1);
    let (long, short) = two(TextAlign::Center, 100.0);
    // By the width of the letters with the space that each has at its sides.
    assert!(long.center().x.abs() < 0.1 && short.center().x.abs() < 0.1);
    let (long, short) = two(TextAlign::Right, 100.0);
    assert!((long.x1 - short.x1).abs() < 1e-6 && long.x1 < 0.0);
    let (_, further) = two(TextAlign::Left, 200.0);
    assert!((further.y1 - 2.0 * short.y1).abs() < 1e-6);

    let wide = bounds(&paths(&Text {
        spacing: 50.0,
        ..text("HHH")
    }));
    assert!((wide.width() - bounds(&paths(&text("HHH"))).width() - 10.0).abs() < 1e-3);
}

#[test]
fn missing_letters_are_named_and_bad_texts_refused() {
    let made = outlines(&text("HжOж漢"), FONT, 0).unwrap();
    assert_eq!((made.missing.as_str(), made.paths.len()), ("ж漢", 2));
    assert_eq!(
        outlines(&text("жж"), FONT, 0),
        Err(Error::Nothing("ж".to_string()))
    );
    assert_eq!(
        outlines(&text(" \n\t"), FONT, 0),
        Err(Error::Nothing(String::new()))
    );
    assert_eq!(
        outlines(&text(&"H".repeat(5001)), FONT, 0),
        Err(Error::TooLong)
    );
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            outlines(
                &Text {
                    height: bad,
                    ..text("H")
                },
                FONT,
                0
            ),
            Err(Error::BadSize)
        );
    }
    assert_eq!(outlines(&text("H"), b"not a font", 0), Err(Error::NotAFont));
    assert_eq!(outlines(&text("H"), FONT, 7), Err(Error::NotAFont));
    // Half a font: any answer, but no crash.
    for end in (0..FONT.len()).step_by(97) {
        let _ = outlines(&text("HOž"), &FONT[..end], 0);
    }
}
