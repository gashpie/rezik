//! Carving with a V bit, tried on a block of material: a grid of heights from which the cone of the bit takes what is in it.
//! What must come out is known without the code that is tested: the groove is as deep as the outline is far, up to the greatest depth.

use cam::mill::{Mill, MillTool, ToolShape, plan_mill};
use doc::{
    Affine, BezPath, Document, Layer, LayerId, MillOperation, Object, ObjectId, Text, TextAlign,
};
use toolpath::{Op, Point, Toolpath};

const FONT: &[u8] = include_bytes!("../../text/tests/fonts/NotoSans-subset.ttf");
const CELL: f64 = 0.05;

fn mill(angle: f64, pass_depth: f64) -> Mill {
    Mill {
        tools: vec![MillTool {
            number: 1,
            shape: ToolShape::V(angle),
            diameter: 6.0,
            feed: 600.0,
            plunge: 200.0,
            pass_depth,
        }],
        safe_z: 5.0,
        mirrored: true,
    }
}

fn drawing(paths: Vec<BezPath>, depth: f64) -> Document {
    Document {
        stock: Default::default(),
        layers: vec![Layer {
            id: LayerId(1),
            name: "sign".to_string(),
            color: [0; 3],
            cut: Default::default(),
            plot: Default::default(),
            mill: doc::Mill {
                enabled: true,
                operation: MillOperation::VCarve,
                tool: 1,
                depth,
                ..Default::default()
            },
        }],
        objects: paths
            .into_iter()
            .enumerate()
            .map(|(k, path)| Object {
                id: ObjectId(k as u64 + 2),
                layer: LayerId(1),
                paths: vec![path],
                image: None,
                transform: Affine::IDENTITY,
                tabs: None,
                text: None,
            })
            .collect(),
    }
}

fn letters(content: &str, height: f64) -> Vec<BezPath> {
    let text = Text {
        content: content.to_string(),
        font: String::new(),
        height,
        spacing: 0.0,
        line_spacing: 100.0,
        align: TextAlign::Left,
    };
    text::outlines(&text, FONT, 0).unwrap().paths
}

fn polygon(points: &[(f64, f64)]) -> BezPath {
    let mut path = BezPath::new();
    path.move_to(points[0]);
    points[1..].iter().for_each(|&p| path.line_to(p));
    path.close_path();
    path
}

/// The straight pieces of all the outlines.
fn pieces(paths: &[BezPath]) -> Vec<[[f64; 2]; 2]> {
    paths
        .iter()
        .flat_map(|path| geom::flatten_transformed(path, Affine::IDENTITY, ""))
        .flat_map(|path| {
            let points = path.points;
            (0..points.len())
                .map(|k| [points[k], points[(k + 1) % points.len()]])
                .collect::<Vec<_>>()
        })
        .collect()
}

/// How far a point is from the outlines, below 0 outside the shape.
fn depth_in(pieces: &[[[f64; 2]; 2]], p: [f64; 2]) -> f64 {
    let mut odd = false;
    let mut far = f64::INFINITY;
    for [a, b] in pieces {
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1])
        {
            odd = !odd;
        }
        let d = [b[0] - a[0], b[1] - a[1]];
        let t =
            ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-18);
        let t = t.clamp(0.0, 1.0);
        far = far.min((p[0] - a[0] - d[0] * t).hypot(p[1] - a[1] - d[1] * t));
    }
    if odd { far } else { -far }
}

struct Block {
    heights: Vec<f64>,
    corner: [f64; 2],
    size: [usize; 2],
}

impl Block {
    /// Every move is made in steps of 0.05 mm with the cone of the bit.
    fn cut(toolpath: &Toolpath, bounds: [f64; 4], slope: f64) -> Block {
        let size =
            [bounds[2] - bounds[0], bounds[3] - bounds[1]].map(|v| (v / CELL).ceil() as usize + 1);
        let mut block = Block {
            heights: vec![0.0; size[0] * size[1]],
            corner: [bounds[0], bounds[1]],
            size,
        };
        let mut at = Point {
            x: 0.0,
            y: 0.0,
            z: 5.0,
        };
        for op in &toolpath.ops {
            let (to, fast) = match op {
                Op::Rapid(to) => (*to, true),
                Op::Feed { to, .. } => (*to, false),
                _ => continue,
            };
            let length = (to.x - at.x).hypot(to.y - at.y).max((to.z - at.z).abs());
            let steps = (length / 0.05).ceil().max(1.0);
            for k in 0..=steps as usize {
                let t = k as f64 / steps;
                let (x, y, z) = (
                    at.x + (to.x - at.x) * t,
                    at.y + (to.y - at.y) * t,
                    at.z + (to.z - at.z) * t,
                );
                if z >= 0.0 {
                    continue;
                }
                assert!(
                    !fast || to.x == at.x && to.y == at.y && to.z > at.z,
                    "a fast move in the material"
                );
                let reach = -z * slope;
                let low = |v: f64, k: usize| {
                    (((v - reach - block.corner[k]) / CELL).ceil().max(0.0)) as usize
                };
                let high = |v: f64, k: usize| {
                    (((v + reach - block.corner[k]) / CELL).floor().max(0.0) as usize)
                        .min(size[k] - 1)
                };
                for j in low(y, 1)..=high(y, 1) {
                    for i in low(x, 0)..=high(x, 0) {
                        let p = block.place(i, j);
                        let height = z + (p[0] - x).hypot(p[1] - y) / slope;
                        let cell = &mut block.heights[j * size[0] + i];
                        *cell = cell.min(height);
                    }
                }
            }
            at = to;
        }
        block
    }

    fn place(&self, i: usize, j: usize) -> [f64; 2] {
        [
            self.corner[0] + i as f64 * CELL,
            self.corner[1] + j as f64 * CELL,
        ]
    }
}

/// How far wrong the edges and the depths are at most, in mm: what stayed at the top inside the outline, what was cut
/// outside of it, and the most that is too high and too deep.
fn measure(paths: Vec<BezPath>, angle: f64, depth: f64, pass: f64) -> [f64; 4] {
    let slope = (angle.to_radians() / 2.0).tan();
    let outlines = pieces(&paths);
    let toolpath = plan_mill(&drawing(paths, depth), &mill(angle, pass)).unwrap();
    let ends = outlines.iter().flatten();
    let mut bounds = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for [x, y] in ends {
        bounds = [
            bounds[0].min(*x),
            bounds[1].min(*y),
            bounds[2].max(*x),
            bounds[3].max(*y),
        ];
    }
    let bounds = [
        bounds[0] - 1.0,
        bounds[1] - 1.0,
        bounds[2] + 1.0,
        bounds[3] + 1.0,
    ];
    let block = Block::cut(&toolpath, bounds, slope);
    let mut worst = [0.0_f64; 4];
    for j in 0..block.size[1] {
        for i in 0..block.size[0] {
            let inside = depth_in(&outlines, block.place(i, j));
            let height = block.heights[j * block.size[0] + i];
            let wanted = -(inside.max(0.0) / slope).min(depth).min(3.0 / slope);
            if inside > 0.0 && height >= -1e-9 {
                worst[0] = worst[0].max(inside);
            }
            if inside < 0.0 && height < -1e-3 {
                worst[1] = worst[1].max(-inside);
            }
            worst[2] = worst[2].max(height - wanted);
            worst[3] = worst[3].max(wanted - height);
        }
    }
    worst
}

fn good(what: &str, worst: [f64; 4], floor: f64) {
    println!("{what}: {worst:.3?}");
    assert!(
        worst[0] < 0.1 && worst[1] < 0.05,
        "{what}: the edge is wrong by {worst:?}"
    );
    assert!(
        worst[2] < floor && worst[3] < 0.06,
        "{what}: the depth is wrong by {worst:?}"
    );
}

#[test]
fn letters_are_as_they_are_drawn() {
    for content in ["Rež", "gB8"] {
        for angle in [60.0, 90.0] {
            good(
                &format!("{content} {angle}"),
                measure(letters(content, 10.0), angle, 5.0, 5.0),
                0.1,
            );
        }
    }
}

#[test]
fn corners_are_sharp_and_a_wide_shape_has_a_flat_floor() {
    let star: Vec<(f64, f64)> = (0..10)
        .map(|k| {
            let radius = if k % 2 == 0 { 8.0 } else { 3.0 };
            let (sin, cos) = (f64::from(k) * std::f64::consts::PI / 5.0).sin_cos();
            (radius * sin, radius * cos)
        })
        .collect();
    good(
        "a star",
        measure(vec![polygon(&star)], 60.0, 10.0, 10.0),
        0.1,
    );
    let square = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
    good(
        "a square with a floor",
        measure(vec![polygon(&square)], 60.0, 1.5, 0.5),
        0.25,
    );
    good(
        "a square as deep as the bit",
        measure(vec![polygon(&square)], 90.0, 20.0, 1.0),
        0.25,
    );
    good(
        "a circle",
        measure(vec![geom::shapes::ellipse(6.0, 6.0)], 60.0, 10.0, 1.0),
        0.1,
    );
    let mut ring = geom::shapes::ellipse(12.0, 12.0);
    ring.extend(Affine::translate((4.0, 4.0)) * geom::shapes::ellipse(4.0, 4.0));
    good("a ring", measure(vec![ring], 60.0, 10.0, 1.0), 0.1);
}

#[test]
fn only_a_v_bit_carves() {
    let mut flat = mill(60.0, 1.0);
    flat.tools[0].shape = ToolShape::Flat;
    let square = polygon(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)]);
    let error = plan_mill(&drawing(vec![square], 1.0), &flat).unwrap_err();
    assert!(error.to_string().contains("V bit"), "{error}");
}

#[test]
#[ignore = "a measurement: cargo test --release -p cam --test vcarve -- --ignored --nocapture"]
fn a_page_of_text() {
    let line = "Rezik reže nápisy do dreva a gB8 ";
    let page = vec![line.repeat(2); 40].join("\n");
    let document = drawing(letters(&page, 4.0), 2.0);
    let since = std::time::Instant::now();
    let toolpath = plan_mill(&document, &mill(60.0, 1.0)).unwrap();
    println!(
        "{} letters, {} moves, {:.2} s",
        page.len(),
        toolpath.ops.len(),
        since.elapsed().as_secs_f64()
    );
}

#[test]
fn shapes_that_overlap_and_a_floor_without_an_end_are_refused_and_do_not_hang() {
    let path = |d: &str| BezPath::from_svg(d).unwrap();
    let square = path("M0,0 H10 V10 H0 Z");
    let refused = |paths: Vec<BezPath>, operation, angle, word: &str| {
        let mut document = drawing(paths, 2.0);
        document.layers[0].mill.operation = operation;
        let error = plan_mill(&document, &mill(angle, 2.0)).unwrap_err();
        assert!(error.to_string().contains(word), "{error}");
    };
    for operation in [MillOperation::VCarve, MillOperation::Pocket] {
        for other in [
            "M5,2 H16 V8 H5 Z",
            "M5,2 V8 H16 V2 Z",
            "M5,5 H15 V15 H5 Z",
            "M5,0 H15 V10 H5 Z",
        ] {
            refused(
                vec![square.clone(), path(other)],
                operation,
                60.0,
                "overlap",
            );
        }
    }
    let bow = path("M0,0 L10,10 L10,0 L0,10 Z");
    refused(vec![bow], MillOperation::VCarve, 60.0, "overlap");
    let sheet = path("M0,0 H610 V360 H0 Z");
    refused(vec![sheet], MillOperation::VCarve, 60.0, "too wide");
    // Shapes that only touch are not in each other's way.
    let beside = path("M10,0 H20 V10 H10 Z");
    for operation in [MillOperation::VCarve, MillOperation::Pocket] {
        let mut document = drawing(vec![square.clone(), beside.clone()], 2.0);
        document.layers[0].mill.operation = operation;
        plan_mill(&document, &mill(60.0, 2.0)).unwrap();
    }
}
