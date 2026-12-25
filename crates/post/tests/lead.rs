//! The lead-in of a laser and its air: the mark of the start is never on a part.

use doc::{Affine, Document, Layer, LayerId, Object, ObjectId};
use toolpath::Op;

type Shape = (&'static str, f64, [f64; 2]);

fn layer(id: u64, cut: doc::Cut) -> Layer {
    Layer {
        id: LayerId(id),
        name: format!("layer {id}"),
        color: [0, 0, 0],
        cut: doc::Cut {
            enabled: true,
            ..cut
        },
        plot: doc::Plot::default(),
        mill: doc::Mill::default(),
    }
}

/// Shapes with their middle at a point, each an object of its own.
fn drawing(cut: doc::Cut, shapes: &[Shape]) -> Document {
    let object = |(k, &(shape, size, [x, y])): (usize, &Shape)| Object {
        id: ObjectId(k as u64 + 10),
        layer: LayerId(1),
        paths: vec![if shape == "circle" {
            geom::shapes::ellipse(size, size)
        } else {
            geom::shapes::rectangle(size, size)
        }],
        image: None,
        transform: Affine::translate((x - size / 2.0, y - size / 2.0)),
        tabs: None,
        text: None,
    };
    Document {
        stock: Default::default(),
        objects: shapes.iter().enumerate().map(object).collect(),
        layers: vec![layer(1, cut)],
    }
}

/// The lines that the beam burns, each cut on its own.
fn cuts(document: &Document) -> Vec<Vec<[f64; 2]>> {
    let mut cuts: Vec<Vec<[f64; 2]>> = Vec::new();
    for op in cam::plan_document(document).unwrap().ops {
        match op {
            Op::Rapid(to) => cuts.push(vec![[to.x, to.y]]),
            Op::Feed { to, .. } => cuts.last_mut().unwrap().push([to.x, to.y]),
            _ => {}
        }
    }
    cuts
}

fn far(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let length = (d[0] * d[0] + d[1] * d[1]).max(1e-12);
    let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / length).clamp(0.0, 1.0);
    (p[0] - a[0] - d[0] * t).hypot(p[1] - a[1] - d[1] * t)
}

/// Whether the point is on a part: inside an odd number of the shapes, as they are drawn.
fn on_part(p: [f64; 2], shapes: &[Shape]) -> bool {
    let holds = |&&(shape, size, [x, y]): &&Shape| {
        let (dx, dy) = (p[0] - x, p[1] - y);
        match shape {
            "circle" => dx.hypot(dy) < size / 2.0,
            _ => dx.abs().max(dy.abs()) < size / 2.0,
        }
    };
    shapes.iter().filter(holds).count() % 2 == 1
}

#[test]
fn no_lead_in_burns_a_part() {
    // A frame with a hole and a pin in it, a hole that is hardly larger than the beam, and two parts 1 mm from each other.
    let shapes = [
        ("square", 40.0, [0.0, 0.0]),
        ("circle", 20.0, [0.0, 0.0]),
        ("circle", 15.0, [0.0, 0.0]),
        ("circle", 0.6, [16.0, 16.0]),
        ("square", 10.0, [25.6, -10.0]),
        ("circle", 10.0, [25.6, 5.0]),
    ];
    for kerf in [0.0, 0.2] {
        for lead in [0.5, 2.0, 5.0] {
            let document = drawing(
                doc::Cut {
                    kerf,
                    lead,
                    ..Default::default()
                },
                &shapes,
            );
            let cuts = cuts(&document);
            assert_eq!(cuts.len(), shapes.len());
            // A closed cut goes on from where the lead-in came to it, and ends there.
            let led = |cut: &&Vec<[f64; 2]>| cut[0] != cut[cut.len() - 1];
            let with_lead: Vec<_> = cuts.iter().filter(led).collect();
            assert!(
                with_lead.len() >= 3,
                "kerf {kerf}, lead {lead}: {}",
                with_lead.len()
            );
            assert!(with_lead.iter().all(|cut| cut[1] == cut[cut.len() - 1]));
            for x in -110..150 {
                for y in -110..110 {
                    let p = [f64::from(x) * 0.21, f64::from(y) * 0.21];
                    if !on_part(p, &shapes) {
                        continue;
                    }
                    for cut in &with_lead {
                        let gap = far(p, cut[0], cut[1]);
                        // The outline is divided within 0.01 mm.
                        assert!(
                            gap > kerf / 2.0 - 0.015,
                            "kerf {kerf}, lead {lead}: {gap} mm from {p:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn it_begins_where_the_shape_does_when_there_is_room() {
    let cut = doc::Cut {
        lead: 3.0,
        ..Default::default()
    };
    let document = drawing(cut, &[("square", 10.0, [5.0, 5.0])]);
    let [cut] = &cuts(&document)[..] else {
        panic!("one square")
    };
    assert_eq!(cut[1], [0.0, 0.0]);
    let d = 3.0 / 2.0_f64.sqrt();
    assert!(
        (cut[0][0] + d).abs() < 1e-9 && (cut[0][1] + d).abs() < 1e-9,
        "{:?}",
        cut[0]
    );
    // The line on the drawing has it too.
    let mut shown = document.clone();
    shown.layers[0].cut.kerf = 0.001;
    let burned = cam::burned(&shown, None);
    assert!(far(burned[0].points[0], cut[0], cut[1]) < 0.01);
}

#[test]
fn a_hole_that_is_too_small_and_a_line_begin_on_themselves() {
    let cut = doc::Cut {
        lead: 3.0,
        ..Default::default()
    };
    let shapes = [("square", 40.0, [0.0, 0.0]), ("circle", 2.0, [0.0, 0.0])];
    let cuts = cuts(&drawing(cut, &shapes));
    let hole = cuts.iter().find(|cut| cut[0][0].abs() < 2.0).unwrap();
    assert_eq!(hole[0], hole[hole.len() - 1]);
}

#[test]
fn it_does_not_begin_on_a_tab() {
    let mut document = drawing(
        doc::Cut {
            lead: 2.0,
            tabs: doc::LaserTabs {
                count: 0,
                width: 1.0,
            },
            ..Default::default()
        },
        &[("square", 10.0, [5.0, 5.0])],
    );
    document.objects[0].tabs = Some(vec![doc::Point::new(0.0, 0.0)]);
    assert_ne!(cuts(&document)[0][1], [0.0, 0.0]);
}

#[test]
fn the_air_goes_with_its_layers_and_is_off_at_the_end() {
    let mut document = drawing(doc::Cut::default(), &[("square", 10.0, [5.0, 5.0]); 3]);
    let air = |air| doc::Cut {
        air,
        ..Default::default()
    };
    document.layers = vec![
        layer(1, air(false)),
        layer(2, air(true)),
        layer(3, air(false)),
        layer(4, air(true)),
        layer(5, air(true)),
    ];
    let lines = |document: &Document| {
        let toolpath = cam::plan_document(document).unwrap();
        post::gcode(&toolpath, &post::Profile::default()).unwrap()
    };
    let air_of = |lines: &[String]| -> Vec<String> {
        lines
            .iter()
            .filter(|line| ["M8", "M9", "M5"].contains(&line.as_str()))
            .cloned()
            .collect()
    };
    // The layer 3 is empty.
    for (object, layer) in document.objects.iter_mut().zip([1, 2, 5]) {
        object.layer = LayerId(layer);
    }
    assert_eq!(air_of(&lines(&document)), ["M8", "M5", "M9"]);
    document.objects[2].layer = LayerId(3);
    assert_eq!(air_of(&lines(&document)), ["M8", "M9", "M5"]);
}
