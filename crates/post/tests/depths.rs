//! The test piece for the pocket that came out too deep (`docs/acceptance/m11-functions.md`): what Rezik asks the mill for
//! is right in the G-code itself, so what is measured on the piece is the mill.

use doc::{Affine, Cutting, Document, Layer, LayerId, MillOperation, Object, ObjectId, project};
use std::path::Path;

const DEPTHS: [f64; 4] = [0.5, 1.0, 1.5, 3.0];
/// A pocket and the wall between two of them, in mm.
const POCKET: f64 = 12.0;
const WALL: f64 = 4.0;
const FLAT: f64 = 3.175;

/// The corner of a pocket: the depths from the left, in one pass at the bottom and in passes of 0.25 mm above.
fn corner(column: usize, row: usize) -> [f64; 2] {
    [column, row].map(|k| WALL + k as f64 * (POCKET + WALL))
}

fn piece() -> Document {
    let mut document = Document::default();
    for (row, name) in ["one pass", "passes of 0.25 mm"].into_iter().enumerate() {
        for (column, depth) in DEPTHS.into_iter().enumerate() {
            let id = (row * DEPTHS.len() + column) as u64 + 1;
            document.layers.push(Layer {
                id: LayerId(id),
                name: format!("{depth} mm, {name}"),
                color: [31, 119, 180],
                cut: doc::Cut::default(),
                plot: doc::Plot::default(),
                mill: doc::Mill {
                    enabled: true,
                    operation: MillOperation::Pocket,
                    tool: 1,
                    depth,
                    own: true,
                    cutting: Some(Cutting {
                        feed: 400.0,
                        plunge: 100.0,
                        rpm: 1000,
                        pass_depth: if row == 0 { depth } else { 0.25 },
                    }),
                    ..Default::default()
                },
            });
            let [x, y] = corner(column, row);
            document.objects.push(Object {
                id: ObjectId(id + 100),
                layer: LayerId(id),
                paths: vec![geom::shapes::rectangle(POCKET, POCKET)],
                image: None,
                // y of a document goes down, and the piece lies above the origin.
                transform: Affine::translate((x, -y - POCKET)),
                tabs: None,
                text: None,
            });
        }
    }
    document
}

#[test]
fn the_test_piece_is_as_deep_in_the_g_code_as_it_says() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/acceptance/samples/mill-depths.rezik");
    let mut snapshots = testkit::Snapshots::new();
    snapshots.check("mill-depths", &file, &project::save(&piece()));
    snapshots.finish("UPDATE_SNAPSHOTS=1 cargo test -p post --test depths");

    let mill = cam::mill::Mill {
        tools: vec![cam::mill::MillTool {
            number: 1,
            shape: cam::mill::ToolShape::Flat,
            diameter: FLAT,
            feed: 600.0,
            plunge: 200.0,
            pass_depth: 1.0,
        }],
        safe_z: 5.0,
        mirrored: false,
    };
    let toolpath = cam::mill::plan_mill(&piece(), &mill).unwrap();
    let spindle = post::Spindle { tool: 1, rpm: 1000 };
    let programs = post::mill(&toolpath, &post::Profile::default(), &[spindle]).unwrap();
    assert_eq!(programs.len(), 1, "one tool does it all");

    // The heights of the piece, a cell for every 0.25 mm, from the G-code alone.
    let cells = |mm: f64| (mm / 0.25) as usize;
    let (wide, high) = (cells(68.0), cells(36.0));
    let mut heights = vec![0.0_f64; wide * high];
    let mut at: [f64; 3] = [0.0, 0.0, 5.0];
    for line in &programs[0] {
        let from = at;
        for word in line.split_whitespace().skip(1) {
            if let Some(axis) = "XYZ".find(&word[..1]) {
                at[axis] = word[1..].parse().unwrap();
            }
        }
        let length = (0..3).map(|k| (at[k] - from[k]).abs()).fold(0.0, f64::max);
        let steps = (length / 0.2).ceil().max(1.0);
        for step in 0..=steps as usize {
            let mut p: [f64; 3] =
                std::array::from_fn(|k| from[k] + (at[k] - from[k]) * step as f64 / steps);
            p[1] = -p[1];
            if p[2] >= 0.0 {
                continue;
            }
            for j in cells(p[1] - 2.0)..=cells(p[1] + 2.0) {
                for i in cells(p[0] - 2.0)..=cells(p[0] + 2.0) {
                    let middle = |k: usize| (k as f64 + 0.5) * 0.25;
                    if (middle(i) - p[0]).hypot(middle(j) - p[1]) < FLAT / 2.0 {
                        heights[j * wide + i] = heights[j * wide + i].min(p[2]);
                    }
                }
            }
        }
    }
    for row in 0..2 {
        for (column, depth) in DEPTHS.into_iter().enumerate() {
            let [x, y] = corner(column, row);
            // All of the floor but the corners, which the round tool leaves.
            for (dx, dy) in [
                (6.0, 6.0),
                (0.3, 6.0),
                (11.7, 6.0),
                (6.0, 0.3),
                (6.0, 11.7),
                (3.0, 9.0),
            ] {
                let height = heights[cells(y + dy) * wide + cells(x + dx)];
                assert_eq!(height, -depth, "the pocket {column}, {row} at {dx}, {dy}");
            }
            for (dx, dy) in [(-0.3, 6.0), (12.3, 6.0), (6.0, -0.3), (6.0, 12.3)] {
                assert_eq!(heights[cells(y + dy) * wide + cells(x + dx)], 0.0, "a wall");
            }
        }
    }
}
