//! What the layouts are made for. How good they get depends on the time that the solver has, so this is a
//! program of its own: the tests of one program run at the same time and take it from each other.

use doc::{Affine, BezPath, Document, Layer, LayerId, Object, ObjectId};
use nest::{Goal, Settings, Turn, nest, parts};
use std::sync::atomic::AtomicBool;

/// Ten L shapes of two bars, two of which make a block of 47 x 52 mm.
fn ten_l() -> Document {
    let mut l = BezPath::new();
    l.move_to((0., 0.));
    for p in [(15., 0.), (15., 25.), (30., 25.), (30., 50.), (0., 50.)] {
        l.line_to(p);
    }
    l.close_path();
    let layer = Layer {
        id: LayerId(1000),
        name: "outline".into(),
        color: [0; 3],
        cut: Default::default(),
        plot: Default::default(),
        mill: Default::default(),
    };
    let objects = (0..10)
        .map(|k| Object {
            tabs: None,
            text: None,
            id: ObjectId(k + 1),
            layer: layer.id,
            paths: vec![l.clone()],
            image: None,
            transform: Affine::translate((100.0 * k as f64, 0.0)),
        })
        .collect();
    Document {
        stock: Default::default(),
        layers: vec![layer],
        objects,
    }
}

#[test]
fn the_smallest_area_is_a_compact_block_and_the_shortest_layout_is_pressed_across_too() {
    let document = ten_l();
    let ids: Vec<ObjectId> = document.objects.iter().map(|o| o.id).collect();
    let parts = parts(&document, &ids, false);
    // Without the free edge. That the parts keep the gap and lie on the material is measured in `nest.rs`.
    let size = |goal| {
        let settings = Settings {
            width: 600.0,
            length: None,
            along: doc::Axis::Horizontal,
            edge: 5.0,
            gap: 2.0,
            pieces: 1,
            turn: Turn::Quarter,
            goal,
            seconds: 3.0,
        };
        let layout = nest(&parts, &settings, &AtomicBool::new(false)).unwrap();
        (layout.length - 10.0, layout.width - 10.0)
    };

    // One row across the material, five pairs without room to spare between them.
    let (length, width) = size(Goal::Length);
    println!("shortest {length} x {width}");
    assert!(length < 33.0 && width < 520.0, "{length} x {width}");

    // Usually 1 : 2 with less than a fifth wasted, on a slow computer less good. It must not be a row
    // across the material again, which is 1 : 17.
    let (length, width) = size(Goal::Area);
    println!("smallest {length} x {width}");
    assert!(
        length.max(width) < 8.0 * length.min(width),
        "{length} x {width}"
    );
    let area = 10.0 * (30.0 * 50.0 - 15.0 * 25.0);
    assert!(area / (length * width) > 0.6, "{length} x {width}");
}
