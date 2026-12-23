//! The layouts are measured here by code of its own, on the objects of the changed document.

use doc::{
    Affine, Axis, BezPath, Document, Editor, Image, Layer, LayerId, Object, ObjectId, Point, Rect,
};
use nest::{Error, Goal, Layout, Part, Settings, Turn, command, nest, parts};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

fn path(points: &[(f64, f64)], closed: bool) -> BezPath {
    let mut path = BezPath::new();
    path.move_to(points[0]);
    points[1..].iter().for_each(|p| path.line_to(*p));
    if closed {
        path.close_path();
    }
    path
}

fn rectangle(x: f64, y: f64, w: f64, h: f64) -> BezPath {
    path(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)], true)
}

fn circle(x: f64, y: f64, r: f64) -> BezPath {
    Affine::translate((x - r, y - r)) * geom::shapes::ellipse(2.0 * r, 2.0 * r)
}

/// A document of these curves, every one an object, with the ids from 1.
fn drawing(curves: Vec<BezPath>) -> Document {
    let layer = Layer {
        id: LayerId(1000),
        name: "outline".into(),
        color: [0; 3],
        cut: Default::default(),
        plot: Default::default(),
        mill: Default::default(),
    };
    let objects = curves
        .into_iter()
        .enumerate()
        .map(|(k, path)| Object {
            tabs: None,
            id: ObjectId(k as u64 + 1),
            layer: layer.id,
            paths: vec![path],
            image: None,
            transform: Affine::IDENTITY,
        })
        .collect();
    Document {
        stock: Default::default(),
        layers: vec![layer],
        objects,
    }
}

fn ids(document: &Document) -> Vec<ObjectId> {
    document.objects.iter().map(|o| o.id).collect()
}

/// The parts of the drawing as the numbers of their objects.
fn grouped(curves: Vec<BezPath>) -> Vec<Vec<u64>> {
    let document = drawing(curves);
    parts(&document, &ids(&document), false)
        .iter()
        .map(|p| p.objects.iter().map(|id| id.0).collect())
        .collect()
}

fn settings() -> Settings {
    Settings {
        width: 200.0,
        length: None,
        along: Axis::Horizontal,
        edge: 5.0,
        gap: 2.0,
        pieces: 1,
        turn: Turn::Quarter,
        goal: Goal::Length,
        seconds: 0.3,
    }
}

fn lay_out(document: &Document, settings: &Settings) -> Result<(Vec<Part>, Layout), Error> {
    let parts = parts(document, &ids(document), false);
    nest(&parts, settings, &AtomicBool::new(false)).map(|layout| (parts, layout))
}

/// Points along a curve after its matrix, at most half a millimetre from each other.
fn dots(object: &Object) -> Vec<Point> {
    let mut dots = Vec::new();
    for path in &object.paths {
        for line in geom::flatten_transformed(path, object.transform, "") {
            let n = line.points.len();
            for k in 0..if line.closed { n } else { n - 1 } {
                let (a, b) = (
                    Point::from((line.points[k][0], line.points[k][1])),
                    line.points[(k + 1) % n],
                );
                let b = Point::new(b[0], b[1]);
                let steps = (a.distance(b) / 0.5).ceil().max(1.0) as usize;
                dots.extend((0..=steps).map(|s| a.lerp(b, s as f64 / steps as f64)));
            }
        }
    }
    dots
}

/// Carries the layout out and measures it: every two pieces the gap apart and none in another, everything on
/// the material. `first` is the outline of each part.
fn measure(document: &Document, settings: &Settings) -> Layout {
    let (parts, layout) = lay_out(document, settings).unwrap();
    assert_eq!(layout.places.len(), parts.len() * settings.pieces);
    let mut editor = Editor::new(document.clone());
    let (change, created) = command(&mut editor, &parts, &layout);
    assert_eq!(
        created.len(),
        document.objects.len() * (settings.pieces - 1)
    );
    editor.apply(change).unwrap();
    let after = editor.document();
    assert_eq!(
        after.objects.len(),
        document.objects.len() * settings.pieces
    );

    let (length, width) = match settings.along {
        Axis::Horizontal => (layout.length, layout.width),
        Axis::Vertical => (layout.width, layout.length),
    };
    assert!(layout.width <= settings.width + 0.1);
    let edge = settings.edge - 0.1;
    let free = Rect::new(edge, edge, length - edge, width - edge);
    let placed: Vec<(&Object, Vec<Point>)> = after.objects.iter().map(|o| (o, dots(o))).collect();
    for (k, (object, dots)) in placed.iter().enumerate() {
        assert!(
            dots.iter().all(|p| free.contains(*p)),
            "{:?} is not on the material",
            object.id
        );
        for (other, others) in &placed[..k] {
            for p in dots {
                assert!(
                    !geom::hit::inside(&other.paths[0], other.transform, *p),
                    "one part in another"
                );
                // Between the dots of the other the nearest point of its line may be a little nearer.
                let nearest = others
                    .iter()
                    .map(|q| p.distance_squared(*q))
                    .fold(f64::INFINITY, f64::min)
                    .sqrt();
                assert!(
                    nearest >= settings.gap - 1e-6,
                    "{:?} and {:?}: {nearest}",
                    object.id,
                    other.id
                );
            }
            assert!(
                !geom::hit::inside(&object.paths[0], object.transform, others[0]),
                "one part in another"
            );
        }
    }
    layout
}

#[test]
fn a_plate_with_its_holes_and_engraving_is_one_part() {
    let curves = vec![
        rectangle(0.0, 0.0, 50.0, 30.0),
        circle(10.0, 10.0, 3.0),
        // An open line of an engraving, and a disc inside the hole.
        path(&[(20.0, 10.0), (40.0, 12.0)], false),
        circle(10.0, 10.0, 1.0),
        // Another plate, which touches the first one, and a line of its own beside them.
        rectangle(50.0, 0.0, 20.0, 30.0),
        path(&[(0.0, 50.0), (30.0, 60.0)], false),
    ];
    assert_eq!(grouped(curves), [vec![1, 2, 3, 4], vec![5], vec![6]]);
}

#[test]
fn shapes_that_cross_stay_together_and_those_that_only_look_close_do_not() {
    // A cross of two bars, none with a corner in the other.
    let cross = vec![
        rectangle(0.0, 10.0, 30.0, 5.0),
        rectangle(10.0, 0.0, 5.0, 30.0),
    ];
    assert_eq!(grouped(cross), [vec![1, 2]]);
    // A square in the notch of a U is not in the U, though it is in the rectangle around it.
    let u = path(
        &[
            (0., 0.),
            (40., 0.),
            (40., 30.),
            (30., 30.),
            (30., 10.),
            (10., 10.),
            (10., 30.),
            (0., 30.),
        ],
        true,
    );
    assert_eq!(
        grouped(vec![u, rectangle(15.0, 15.0, 10.0, 10.0)]),
        [vec![1], vec![2]]
    );
    // Two copies that lie exactly over each other are two parts.
    assert_eq!(
        grouped(vec![rectangle(0., 0., 9., 9.), rectangle(0., 0., 9., 9.)]),
        [vec![1], vec![2]]
    );
}

#[test]
fn everything_together_makes_one_part_and_an_object_without_curves_none() {
    let mut document = drawing(vec![
        rectangle(0., 0., 5., 5.),
        rectangle(20., 0., 5., 5.),
        BezPath::new(),
    ]);
    let found = parts(&document, &ids(&document), true);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].objects, [ObjectId(1), ObjectId(2)]);

    // An image is a rectangle, and what lies on it goes with it.
    document.objects[2].image = Some(Image {
        width: 1,
        height: 1,
        pixels: vec![0].into(),
        width_mm: 10.0,
        height_mm: 10.0,
    });
    let found = parts(&document, &ids(&document), false);
    assert_eq!(
        found.iter().map(|p| p.objects.len()).collect::<Vec<_>>(),
        [2, 1]
    );
}

#[test]
fn pieces_of_a_part_move_with_all_that_lies_in_it() {
    let document = drawing(vec![
        rectangle(100.0, 100.0, 40.0, 20.0),
        circle(110.0, 110.0, 3.0),
    ]);
    let settings = Settings {
        pieces: 5,
        ..settings()
    };
    let (parts, layout) = lay_out(&document, &settings).unwrap();
    let mut editor = Editor::new(document.clone());
    let (change, created) = command(&mut editor, &parts, &layout);
    editor.apply(change).unwrap();

    let after = editor.document();
    assert_eq!(after.objects.len(), 10);
    assert_eq!(
        created,
        after.objects[2..].iter().map(|o| o.id).collect::<Vec<_>>()
    );
    for pair in after.objects.chunks(2) {
        // The hole is where it was in the plate, also when the plate has turned.
        assert_eq!(pair[0].transform, pair[1].transform);
        assert!(
            (pair[0].transform.determinant() - 1.0).abs() < 1e-9,
            "nothing is mirrored or resized"
        );
    }
    // One step back.
    assert!(editor.undo());
    assert_eq!(editor.document(), &document);
    assert!(!editor.can_undo());
}

#[test]
fn random_sets_of_parts_never_overlap_leave_the_material_or_break_the_gap() {
    // A small generator, so that a failure can be run again.
    let mut state = 7u64;
    let mut random = move |from: f64, to: f64| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        from + (to - from) * ((state >> 33) as f64 / (1u64 << 31) as f64)
    };
    let mut sets = Vec::new();
    for k in 0..24 {
        let count = random(1.0, 14.0) as usize;
        let curves = (0..count)
            .map(|j| {
                // Each at a place of its own, turned by any angle.
                let (w, h) = (random(3.0, 60.0), random(3.0, 60.0));
                let shape = match random(0.0, 5.0) as usize {
                    0 => rectangle(0.0, 0.0, w, h),
                    1 => circle(0.0, 0.0, w / 2.0),
                    2 => path(
                        &[
                            (0., 0.),
                            (w, 0.),
                            (w, h / 4.),
                            (w / 4., h / 4.),
                            (w / 4., h),
                            (0., h),
                        ],
                        true,
                    ),
                    3 => path(&[(0., 0.), (w, h)], false),
                    _ => {
                        let points: Vec<_> = (0..14)
                            .map(|i| {
                                let (sin, cos) =
                                    (i as f64 / 14.0 * std::f64::consts::TAU).sin_cos();
                                let r = random(0.2, 0.5) * w;
                                (r * cos, r * sin)
                            })
                            .collect();
                        path(&points, true)
                    }
                };
                Affine::translate((200.0 * j as f64, 0.0))
                    * Affine::rotate(random(0.0, 6.0))
                    * shape
            })
            .collect();
        let settings = Settings {
            gap: [0.0, 0.5, 2.0, 7.0][k % 4],
            edge: [0.0, 3.0, 10.0][k % 3],
            along: [Axis::Horizontal, Axis::Vertical][k % 2],
            turn: [Turn::Quarter, Turn::Freely, Turn::Half, Turn::Not][k / 2 % 4],
            pieces: 1 + k % 3,
            goal: [Goal::Area, Goal::Length][k / 3 % 2],
            ..settings()
        };
        sets.push((drawing(curves), settings));
    }
    // A few at a time, each has threads of its own.
    for some in sets.chunks(6) {
        std::thread::scope(|scope| {
            for (document, settings) in some {
                scope.spawn(|| measure(document, settings));
            }
        });
    }
}

/// Ten L shapes of two bars, two of which make a block of 47 x 52 mm.
fn ten_l() -> Document {
    let l = path(
        &[
            (0., 0.),
            (15., 0.),
            (15., 25.),
            (30., 25.),
            (30., 50.),
            (0., 50.),
        ],
        true,
    );
    drawing(
        (0..10)
            .map(|k| Affine::translate((100.0 * k as f64, 0.0)) * l.clone())
            .collect(),
    )
}

#[test]
fn the_smallest_area_is_a_compact_block_and_the_shortest_layout_is_pressed_across_too() {
    let document = ten_l();
    let parts: f64 = 10.0 * (30.0 * 50.0 - 15.0 * 25.0);
    let settings = Settings {
        width: 600.0,
        seconds: 3.0,
        ..settings()
    };
    let shortest = measure(&document, &settings);
    let smallest = measure(
        &document,
        &Settings {
            goal: Goal::Area,
            ..settings.clone()
        },
    );
    let size = |layout: &Layout| (layout.length - 10.0, layout.width - 10.0);
    println!("{:?} {:?}", size(&shortest), size(&smallest));
    // One row across the material, five pairs without room to spare between them.
    let (length, width) = size(&shortest);
    assert!(length < 33.0 && width < 520.0, "{length} x {width}");
    let (length, width) = size(&smallest);
    assert!(
        length.max(width) < 2.0 * length.min(width),
        "{length} x {width}"
    );
    // Usually over 0.8; a slow computer gets less far in the time.
    assert!(parts / (length * width) > 0.65, "{length} x {width}");
}

#[test]
fn parts_exactly_as_wide_as_the_material_fit_in() {
    // Two and the gap between them fill the width to the last hundredth; a disc has its simplified outline.
    let document = drawing(vec![
        rectangle(0., 0., 30., 50.),
        rectangle(100., 0., 30., 50.),
        circle(300., 0., 51.),
    ]);
    let settings = Settings {
        width: 102.0,
        edge: 0.0,
        turn: Turn::Not,
        seconds: 1.0,
        ..settings()
    };
    let layout = measure(&document, &settings);
    assert!(layout.length < 200.0, "{}", layout.length);
}

#[test]
fn a_shape_of_thousands_of_points_is_read_quickly() {
    let rough: Vec<_> = (0..5000)
        .map(|k| {
            let (sin, cos) = (k as f64 / 5000.0 * std::f64::consts::TAU).sin_cos();
            let r = 30.0 + (k % 2) as f64 * 0.3;
            (r * cos, r * sin)
        })
        .collect();
    let start = Instant::now();
    lay_out(
        &drawing(vec![path(&rough, true), rectangle(100., 0., 20., 20.)]),
        &settings(),
    )
    .unwrap();
    assert!(
        start.elapsed() < Duration::from_secs(15),
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn an_outline_that_crosses_itself_is_laid_out_by_the_line_around_it() {
    let bow = path(&[(0., 0.), (30., 20.), (30., 0.), (0., 25.)], true);
    lay_out(
        &drawing(vec![bow, rectangle(100., 0., 20., 20.)]),
        &settings(),
    )
    .unwrap();
}

#[test]
fn what_cannot_be_laid_out_is_refused_with_the_reason() {
    let plate = drawing(vec![
        circle(500.0, 0.0, 5.0),
        rectangle(0.0, 0.0, 195.0, 300.0),
    ]);
    // 190 mm are free: too wide standing and lying, and it names the part.
    assert_eq!(
        lay_out(&plate, &settings()).unwrap_err(),
        Error::TooWide(vec![ObjectId(2)])
    );
    assert!(
        lay_out(
            &plate,
            &Settings {
                edge: 2.5,
                ..settings()
            }
        )
        .is_ok()
    );
    // A long one fits when it may turn.
    let long = drawing(vec![rectangle(0.0, 0.0, 20.0, 250.0)]);
    assert!(matches!(
        lay_out(
            &long,
            &Settings {
                turn: Turn::Half,
                ..settings()
            }
        ),
        Err(Error::TooWide(_))
    ));
    assert!(lay_out(&long, &settings()).is_ok());

    // On a sheet, and it says how long the sheet would have to be.
    let squares = drawing(vec![rectangle(0.0, 0.0, 90.0, 90.0)]);
    let sheet = Settings {
        length: Some(250.0),
        pieces: 5,
        ..settings()
    };
    match lay_out(&squares, &sheet) {
        Err(Error::TooLong(length)) => assert!((284.0..286.0).contains(&length), "{length}"),
        other => panic!("{:?}", other.map(|(_, layout)| layout)),
    }
    assert!(
        lay_out(
            &squares,
            &Settings {
                length: Some(285.0),
                ..sheet.clone()
            }
        )
        .is_ok()
    );

    assert_eq!(
        lay_out(&drawing(vec![]), &settings()).unwrap_err(),
        Error::NoParts
    );
    assert_eq!(
        lay_out(
            &squares,
            &Settings {
                pieces: 3000,
                ..settings()
            }
        )
        .unwrap_err(),
        Error::TooManyPieces(3000)
    );
    for wrong in [
        Settings {
            width: f64::NAN,
            ..settings()
        },
        Settings {
            edge: 100.0,
            ..settings()
        },
        Settings {
            gap: -1.0,
            ..settings()
        },
        Settings {
            seconds: 0.0,
            ..settings()
        },
        Settings {
            pieces: 0,
            ..settings()
        },
        Settings {
            length: Some(0.0),
            ..settings()
        },
    ] {
        assert!(
            matches!(lay_out(&squares, &wrong), Err(Error::BadSettings(_))),
            "{wrong:?}"
        );
    }
}

#[test]
fn it_can_be_cancelled() {
    let document = drawing(
        (0..20)
            .map(|k| rectangle(100.0 * k as f64, 0.0, 10.0 + k as f64, 15.0))
            .collect(),
    );
    let parts = parts(&document, &ids(&document), false);
    let cancelled = AtomicBool::new(false);
    let start = Instant::now();
    std::thread::scope(|scope| {
        let work = scope.spawn(|| {
            nest(
                &parts,
                &Settings {
                    seconds: 60.0,
                    ..settings()
                },
                &cancelled,
            )
        });
        std::thread::sleep(Duration::from_millis(500));
        cancelled.store(true, Ordering::Relaxed);
        assert_eq!(work.join().unwrap().unwrap_err(), Error::Cancelled);
    });
    assert!(
        start.elapsed() < Duration::from_secs(20),
        "{:?}",
        start.elapsed()
    );
}
