//! Engraving an image: it is sampled into lines across its place in the drawing, one line for
//! every 1 / lines_per_mm, and each line is a raster line of the toolpath.

use cam::raster::engrave;
use doc::{Affine, Cut, Document, Engrave, Image, Kind, Layer, LayerId, Object, ObjectId, Shading};
use toolpath::{Op, Point, RasterLine};

fn image(width: u32, height: u32, pixels: &[u8], width_mm: f64, height_mm: f64) -> Image {
    assert_eq!(pixels.len() as u32, width * height);
    Image {
        width,
        height,
        pixels: pixels.into(),
        width_mm,
        height_mm,
    }
}

fn settings(lines_per_mm: f64, shading: Shading, overscan: f64) -> Engrave {
    Engrave {
        lines_per_mm,
        shading,
        overscan,
    }
}

fn at(x: f64, y: f64) -> Point {
    Point { x, y, z: 0.0 }
}

fn line(start: (f64, f64), end: (f64, f64), step: f64, power: &[u8]) -> Op {
    Op::Raster(RasterLine {
        start: at(start.0, start.1),
        end: at(end.0, end.1),
        step,
        feed: 3000.0,
        power: power.to_vec(),
    })
}

/// The ops with their numbers rounded to a micrometre, so that 0.1 + 0.2 is 0.3.
fn rounded(ops: Vec<Op>) -> Vec<Op> {
    let r = |p: Point| {
        at(
            (p.x * 1000.0).round() / 1000.0,
            (p.y * 1000.0).round() / 1000.0,
        )
    };
    ops.into_iter()
        .map(|op| match op {
            Op::Rapid(p) => Op::Rapid(r(p)),
            Op::Feed { to, power, feed } => Op::Feed {
                to: r(to),
                power,
                feed,
            },
            Op::Raster(l) => Op::Raster(RasterLine {
                start: r(l.start),
                end: r(l.end),
                ..l
            }),
            other => other,
        })
        .collect()
}

const CHECKER: [u8; 4] = [0, 255, 255, 0];

#[test]
fn a_line_is_cut_to_its_dark_part_and_every_other_line_runs_back() {
    // Black, white / white, black, a millimetre each.
    let picture = image(2, 2, &CHECKER, 2.0, 2.0);

    let ops = engrave(
        &picture,
        Affine::IDENTITY,
        &settings(1.0, Shading::Threshold, 0.0),
        255,
        3000.0,
    )
    .unwrap();

    assert_eq!(
        rounded(ops),
        [
            Op::Rapid(at(0.0, 0.5)),
            line((0.0, 0.5), (1.0, 0.5), 1.0, &[255]),
            Op::Rapid(at(2.0, 1.5)),
            line((2.0, 1.5), (1.0, 1.5), 1.0, &[255]),
        ]
    );
}

#[test]
fn shades_of_grey_become_shares_of_the_power() {
    // Black to white in four steps, at 80 percent, which is 204 of 255.
    let picture = image(4, 1, &[0, 85, 170, 255], 4.0, 1.0);

    let ops = engrave(
        &picture,
        Affine::IDENTITY,
        &settings(1.0, Shading::Grey, 0.0),
        204,
        3000.0,
    )
    .unwrap();

    assert_eq!(
        rounded(ops),
        [
            Op::Rapid(at(0.0, 0.5)),
            line((0.0, 0.5), (3.0, 0.5), 1.0, &[204, 136, 68])
        ]
    );
}

#[test]
fn the_head_runs_past_both_ends_with_the_laser_dark() {
    let picture = image(2, 2, &CHECKER, 2.0, 2.0);
    let dark = |x: f64, y: f64| Op::Feed {
        to: at(x, y),
        power: 0,
        feed: 3000.0,
    };

    let ops = engrave(
        &picture,
        Affine::IDENTITY,
        &settings(1.0, Shading::Threshold, 2.5),
        255,
        3000.0,
    )
    .unwrap();

    assert_eq!(
        rounded(ops),
        [
            Op::Rapid(at(-2.5, 0.5)),
            dark(0.0, 0.5),
            line((0.0, 0.5), (1.0, 0.5), 1.0, &[255]),
            dark(3.5, 0.5),
            // Back: from the right of the dark part to its left.
            Op::Rapid(at(4.5, 1.5)),
            dark(2.0, 1.5),
            line((2.0, 1.5), (1.0, 1.5), 1.0, &[255]),
            dark(-1.5, 1.5),
        ]
    );
}

#[test]
fn more_lines_per_millimetre_sample_every_pixel_more_often() {
    let picture = image(2, 2, &CHECKER, 2.0, 2.0);

    let ops = rounded(
        engrave(
            &picture,
            Affine::IDENTITY,
            &settings(2.0, Shading::Threshold, 0.0),
            255,
            3000.0,
        )
        .unwrap(),
    );

    let lines: Vec<&RasterLine> = ops
        .iter()
        .filter_map(|op| {
            if let Op::Raster(l) = op {
                Some(l)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(lines.len(), 4);
    assert!(lines.iter().all(|l| l.step == 0.5 && l.power == [255, 255]));
    assert_eq!(
        lines.iter().map(|l| l.start.y).collect::<Vec<_>>(),
        [0.25, 0.75, 1.25, 1.75]
    );
    assert_eq!((lines[0].start.x, lines[0].end.x), (0.0, 1.0));
    assert_eq!(
        (lines[3].start.x, lines[3].end.x),
        (2.0, 1.0),
        "the fourth line runs back"
    );
}

#[test]
fn the_matrix_of_the_object_puts_the_image_in_its_place() {
    let picture = image(2, 2, &CHECKER, 2.0, 2.0);
    // Twice as large, and 10 mm to the right.
    let placed = Affine::translate((10.0, 0.0)) * Affine::scale(2.0);

    let ops = rounded(
        engrave(
            &picture,
            placed,
            &settings(1.0, Shading::Threshold, 0.0),
            255,
            3000.0,
        )
        .unwrap(),
    );

    assert_eq!(ops.len(), 8, "four lines, each a rapid and a raster line");
    assert_eq!(ops[1], line((10.0, 0.5), (12.0, 0.5), 1.0, &[255, 255]));
    assert_eq!(ops[5], line((12.0, 2.5), (14.0, 2.5), 1.0, &[255, 255]));
}

#[test]
fn a_turned_image_is_engraved_turned() {
    // Black on the left, white on the right, turned by a quarter: black is now at the top.
    let picture = image(2, 1, &[0, 255], 2.0, 1.0);
    let quarter = Affine::rotate(std::f64::consts::FRAC_PI_2);

    let ops = rounded(
        engrave(
            &picture,
            quarter,
            &settings(1.0, Shading::Threshold, 0.0),
            255,
            3000.0,
        )
        .unwrap(),
    );

    assert_eq!(
        ops,
        [
            Op::Rapid(at(-1.0, 0.5)),
            line((-1.0, 0.5), (0.0, 0.5), 1.0, &[255])
        ]
    );
}

fn burning(ops: &[Op]) -> usize {
    ops.iter()
        .map(|op| {
            if let Op::Raster(l) = op {
                l.power.iter().filter(|&&p| p > 0).count()
            } else {
                0
            }
        })
        .sum()
}

#[test]
fn dithering_burns_as_many_dots_as_the_image_is_dark() {
    let dither = settings(1.0, Shading::Dither, 0.0);
    let flat = |shade: u8| image(16, 16, &[shade; 256], 16.0, 16.0);

    let black = engrave(&flat(0), Affine::IDENTITY, &dither, 200, 3000.0).unwrap();
    assert_eq!(burning(&black), 256);

    assert!(
        engrave(&flat(255), Affine::IDENTITY, &dither, 200, 3000.0)
            .unwrap()
            .is_empty(),
        "white burns nothing"
    );

    // A quarter dark: 64 of the 256 dots, and each at full power or not at all.
    let quarter = engrave(&flat(191), Affine::IDENTITY, &dither, 200, 3000.0).unwrap();
    assert!(
        (60..=68).contains(&burning(&quarter)),
        "{} dots",
        burning(&quarter)
    );
    let powers: Vec<u8> = quarter
        .iter()
        .flat_map(|op| {
            if let Op::Raster(l) = op {
                l.power.clone()
            } else {
                vec![]
            }
        })
        .collect();
    assert!(powers.iter().all(|&p| p == 0 || p == 200));

    // Half dark is a pattern in which no two dots of a line are next to each other for long.
    let half = engrave(&flat(128), Affine::IDENTITY, &dither, 200, 3000.0).unwrap();
    assert!(
        (120..=136).contains(&burning(&half)),
        "{} dots",
        burning(&half)
    );
}

#[test]
fn a_threshold_burns_what_is_darker_than_the_middle() {
    let picture = image(4, 1, &[0, 127, 128, 255], 4.0, 1.0);

    let ops = engrave(
        &picture,
        Affine::IDENTITY,
        &settings(1.0, Shading::Threshold, 0.0),
        99,
        3000.0,
    )
    .unwrap();

    assert_eq!(
        rounded(ops)[1],
        line((0.0, 0.5), (2.0, 0.5), 1.0, &[99, 99])
    );
}

#[test]
fn settings_that_cannot_be_engraved_are_errors() {
    let picture = image(2, 2, &CHECKER, 2.0, 2.0);
    for lines in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(
            engrave(
                &picture,
                Affine::IDENTITY,
                &settings(lines, Shading::Grey, 0.0),
                255,
                3000.0
            )
            .is_err(),
            "{lines}"
        );
    }
    assert!(
        engrave(
            &picture,
            Affine::IDENTITY,
            &settings(1.0, Shading::Grey, -1.0),
            255,
            3000.0
        )
        .is_err()
    );
    // Two metres square at 100 lines per millimetre would be 40,000 million samples.
    let huge = Affine::scale(1000.0);
    let error = engrave(
        &picture,
        huge,
        &settings(100.0, Shading::Grey, 0.0),
        255,
        3000.0,
    )
    .unwrap_err();
    assert!(error.to_string().contains("too"), "{error}");
}

#[test]
fn an_image_squeezed_to_nothing_is_nothing() {
    let picture = image(2, 2, &CHECKER, 2.0, 2.0);
    let flat = Affine::scale_non_uniform(1.0, 0.0);

    assert!(
        engrave(
            &picture,
            flat,
            &settings(1.0, Shading::Grey, 0.0),
            255,
            3000.0
        )
        .unwrap()
        .is_empty()
    );
}

fn layer(id: u64, kind: Kind, passes: u32) -> Layer {
    let cut = Cut {
        kerf: 0.0,
        inside: false,
        lead: 0.0,
        air: false,
        tabs: Default::default(),
        own: false,
        enabled: true,
        power_percent: 100.0,
        feed: 3000.0,
        passes,
        kind,
    };
    Layer {
        plot: doc::Plot::default(),
        mill: doc::Mill::default(),
        id: LayerId(id),
        name: format!("layer {id}"),
        color: [0, 0, 0],
        cut,
    }
}

fn picture_on(id: u64, layer: u64) -> Object {
    Object {
        tabs: None,
        text: None,
        id: ObjectId(id),
        layer: LayerId(layer),
        paths: Vec::new(),
        image: Some(image(2, 2, &CHECKER, 2.0, 2.0)),
        transform: Affine::IDENTITY,
    }
}

fn square_on(id: u64, layer: u64) -> Object {
    Object {
        tabs: None,
        text: None,
        id: ObjectId(id),
        layer: LayerId(layer),
        paths: vec![geom::shapes::rectangle(10.0, 10.0)],
        image: None,
        transform: Affine::IDENTITY,
    }
}

#[test]
fn a_layer_engraves_its_images_or_cuts_its_curves_and_leaves_the_other_kind_out() {
    let engraving = Kind::Engrave(settings(1.0, Shading::Threshold, 0.0));
    let document = Document {
        stock: Default::default(),
        layers: vec![layer(1, engraving, 1), layer(2, Kind::Cut, 1)],
        // An image and a square on each of the two layers.
        objects: vec![
            picture_on(10, 1),
            square_on(11, 1),
            picture_on(20, 2),
            square_on(21, 2),
        ],
    };

    let ops = cam::plan_document(&document).unwrap().ops;

    let rasters = ops.iter().filter(|op| matches!(op, Op::Raster(_))).count();
    let cuts = ops
        .iter()
        .filter(|op| matches!(op, Op::Feed { .. }))
        .count();
    assert_eq!(
        (rasters, cuts),
        (2, 4),
        "one image engraved and one square cut"
    );
    assert!(
        matches!(ops[1], Op::Raster(_)),
        "the layer that engraves comes first"
    );
}

#[test]
fn passes_engrave_the_image_again() {
    let engraving = Kind::Engrave(settings(1.0, Shading::Threshold, 0.0));
    let once = Document {
        stock: Default::default(),
        layers: vec![layer(1, engraving.clone(), 1)],
        objects: vec![picture_on(10, 1)],
    };
    let twice = Document {
        stock: Default::default(),
        layers: vec![layer(1, engraving, 2)],
        objects: vec![picture_on(10, 1)],
    };

    let one = cam::plan_document(&once).unwrap().ops;
    let two = cam::plan_document(&twice).unwrap().ops;

    assert_eq!(two, [one.clone(), one].concat());
}

#[test]
fn the_power_of_the_layer_is_the_power_of_black() {
    let engraving = Kind::Engrave(settings(1.0, Shading::Threshold, 0.0));
    let mut half = layer(1, engraving, 1);
    half.cut.power_percent = 50.0;
    half.cut.feed = 1234.0;
    let document = Document {
        stock: Default::default(),
        layers: vec![half],
        objects: vec![picture_on(10, 1)],
    };

    let ops = cam::plan_document(&document).unwrap().ops;

    let Op::Raster(first) = &ops[1] else {
        panic!("{:?}", ops[1])
    };
    assert_eq!(first.power, [128]);
    assert_eq!(first.feed, 1234.0);
}

/// A document with the sample image `tests/images/shades-12x8.png` on a layer that engraves it
/// at 40 percent, 10 lines per millimetre and with 1 mm of overscan.
fn sample(shading: Shading) -> Document {
    let png = include_bytes!("images/shades-12x8.png");
    let mut editor = doc::Editor::new(Document::default());
    let command = doc::import_image(&mut editor, png).unwrap();
    editor.apply(command).unwrap();
    let mut layer = editor.document().layers[0].clone();
    let kind = Kind::Engrave(settings(10.0, shading, 1.0));
    layer.cut = Cut {
        kerf: 0.0,
        inside: false,
        lead: 0.0,
        air: false,
        tabs: Default::default(),
        own: false,
        enabled: true,
        power_percent: 40.0,
        feed: 3000.0,
        passes: 1,
        kind,
    };
    editor.apply(doc::Command::UpdateLayer(layer)).unwrap();
    editor.document().clone()
}

/// The toolpath of the sample image in both ways of shading. A change of the engraving shows as a
/// changed file, which is updated only on purpose.
#[test]
fn the_sample_image_gives_the_toolpath_that_is_expected() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/images");
    let mut snapshots = testkit::Snapshots::new();
    for (name, shading) in [("grey", Shading::Grey), ("dither", Shading::Dither)] {
        let toolpath = cam::plan_document(&sample(shading)).unwrap();
        snapshots.check(
            name,
            &dir.join(format!("shades-12x8.{name}.txt")),
            &toolpath::to_text(&toolpath),
        );
    }
    snapshots.finish("UPDATE_SNAPSHOTS=1 cargo test -p cam --test raster");
}
