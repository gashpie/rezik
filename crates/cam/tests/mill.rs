//! The toolpath of a document for a mill: outlines at the radius of the tool, pockets that leave
//! nothing where the tool fits and keep away from the walls, holes, tabs, passes and tool changes.

use cam::mill::{Mill, MillTool, ToolShape};
use doc::{
    Affine, BezPath, Cut, Document, Layer, LayerId, MillOperation, Object, ObjectId, Plot, Tabs,
};
use toolpath::{Op, Point, Toolpath};

const SAFE: f64 = 5.0;

fn tool(number: u32, diameter: f64) -> MillTool {
    MillTool {
        number,
        shape: ToolShape::Flat,
        diameter,
        feed: 600.0,
        plunge: 200.0,
        pass_depth: 1.0,
    }
}

fn mill() -> Mill {
    Mill {
        tools: vec![tool(1, 3.0), tool(2, 6.0)],
        safe_z: SAFE,
        mirrored: true,
    }
}

fn layer(id: u64, operation: MillOperation, tool: u32, depth: f64) -> Layer {
    Layer {
        id: LayerId(id),
        name: format!("layer {id}"),
        color: [0, 0, 0],
        cut: Cut::default(),
        plot: Plot::default(),
        mill: doc::Mill {
            own: false,
            through: false,
            dogbones: false,
            climb: false,
            ramp: 0.0,
            finish: 0.0,
            enabled: true,
            operation,
            tool,
            cutting: None,
            depth,
            tabs: Tabs::default(),
        },
    }
}

fn object(id: u64, layer: u64, paths: Vec<BezPath>, x: f64, y: f64) -> Object {
    Object {
        tabs: None,
        text: None,
        id: ObjectId(id),
        layer: LayerId(layer),
        paths,
        image: None,
        transform: Affine::translate((x, y)),
    }
}

/// A plate of 40 × 30 mm with a round hole of 10 mm in the middle, its corner at (0, 0).
fn plate() -> Vec<BezPath> {
    let mut hole = geom::shapes::ellipse(10.0, 10.0);
    hole.apply_affine(Affine::translate((15.0, 10.0)));
    vec![geom::shapes::rectangle(40.0, 30.0), hole]
}

fn plan(document: &Document) -> Toolpath {
    cam::mill::plan_mill(document, &mill()).unwrap()
}

/// The cuts: every feed with where it comes from.
fn cuts(toolpath: &Toolpath) -> Vec<(Point, Point)> {
    let mut at = Point {
        x: 0.0,
        y: 0.0,
        z: SAFE,
    };
    let mut out = Vec::new();
    for op in &toolpath.ops {
        match op {
            Op::Rapid(to) => at = *to,
            Op::Feed { to, .. } => {
                out.push((at, *to));
                at = *to;
            }
            _ => {}
        }
    }
    out
}

fn segment_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let length = d[0] * d[0] + d[1] * d[1];
    let t = if length > 0.0 {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - d[0] * t).hypot(p[1] - a[1] - d[1] * t)
}

/// The distance from a point to the walls of the plate: its edge and its hole.
fn to_plate(p: [f64; 2]) -> f64 {
    let edge = [[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [0.0, 30.0]];
    let sides = (0..4)
        .map(|k| segment_distance(p, edge[k], edge[(k + 1) % 4]))
        .fold(f64::INFINITY, f64::min);
    sides.min(((p[0] - 20.0).hypot(p[1] - 15.0) - 5.0).abs())
}

fn inside_plate(p: [f64; 2]) -> bool {
    p[0] > 0.0 && p[0] < 40.0 && p[1] > 0.0 && p[1] < 30.0 && (p[0] - 20.0).hypot(p[1] - 15.0) > 5.0
}

/// No move goes sideways in the material or fast into it: a rapid that moves in x or y is at the
/// safe height, and every rapid down ends above the material.
fn safe_moves(toolpath: &Toolpath) {
    let mut at = Point {
        x: 0.0,
        y: 0.0,
        z: SAFE,
    };
    for (k, op) in toolpath.ops.iter().enumerate() {
        if let Op::Rapid(to) = op {
            if to.x != at.x || to.y != at.y {
                assert!(
                    at.z == SAFE && to.z == SAFE,
                    "op {k} goes sideways fast at {at:?}"
                );
            }
            if to.z < at.z {
                assert!(
                    to.z >= 0.0 || k > 0,
                    "op {k} goes fast into the material: {to:?}"
                );
            }
        }
        if let Op::Rapid(to) | Op::Feed { to, .. } = op {
            at = *to;
        }
    }
    assert_eq!(at.z, SAFE, "the job ends with the tool up");
}

#[test]
fn an_outline_outside_keeps_the_radius_from_the_part_and_its_hole() {
    let document = Document {
        stock: Default::default(),
        layers: vec![layer(1, MillOperation::Outside, 1, 3.0)],
        objects: vec![object(2, 1, plate(), 0.0, 0.0)],
    };

    let toolpath = plan(&document);

    safe_moves(&toolpath);
    assert_eq!(toolpath.ops[0], Op::Tool(1));
    let cuts = cuts(&toolpath);
    let deepest: Vec<_> = cuts.iter().filter(|(_, b)| b.z == -3.0).collect();
    assert!(!deepest.is_empty());
    for (_, b) in &deepest {
        let off = to_plate([b.x, b.y]) - 1.5;
        assert!(off.abs() < 0.011, "{b:?} is {off} mm off");
        assert!(!inside_plate([b.x, b.y]), "{b:?} cuts into the part");
    }
    // Three passes: 1, 2 and 3 mm deep.
    let mut depths: Vec<f64> = cuts.iter().map(|(_, b)| b.z).collect();
    depths.sort_by(f64::total_cmp);
    depths.dedup();
    assert_eq!(depths, [-3.0, -2.0, -1.0]);
    // The hole is cut before the outline, while the plate still holds.
    let first = deepest.first().unwrap().1;
    assert!((first.x - 20.0).hypot(first.y - 15.0) < 5.0, "{first:?}");
}

/// The signed area of the path of the tool at one depth, from the first such cut on: more than 0
/// is counter clockwise.
fn turn(cuts: &[(Point, Point)], depth: f64) -> f64 {
    let points: Vec<&Point> = cuts
        .iter()
        .filter(|(a, b)| a.z == depth && b.z == depth)
        .map(|(_, b)| b)
        .collect();
    (0..points.len())
        .map(|k| {
            let (a, b) = (points[k], points[(k + 1) % points.len()]);
            a.x * b.y - b.x * a.y
        })
        .sum::<f64>()
        / 2.0
}

#[test]
fn a_layer_is_milled_conventionally_unless_it_says_climb() {
    let square = || vec![geom::shapes::rectangle(20.0, 20.0)];
    let outside = Document {
        stock: Default::default(),
        layers: vec![layer(1, MillOperation::Outside, 1, 1.0)],
        objects: vec![object(2, 1, square(), 0.0, 0.0)],
    };
    let inside = Document {
        stock: Default::default(),
        layers: vec![layer(1, MillOperation::Inside, 1, 1.0)],
        objects: vec![object(2, 1, square(), 0.0, 0.0)],
    };

    // The mill turns the drawing over, so on its table this is counter clockwise around a part and
    // clockwise in a window: conventional milling with M3.
    assert!(turn(&cuts(&plan(&outside)), -1.0) < 0.0);
    assert!(turn(&cuts(&plan(&inside)), -1.0) > 0.0);
    // Inside the window the path is the radius from its walls.
    for (_, b) in cuts(&plan(&inside)) {
        let wall = b.x.min(b.y).min(20.0 - b.x).min(20.0 - b.y);
        assert!((wall - 1.5).abs() < 1e-9, "{b:?}");
    }
}

#[test]
fn a_pocket_leaves_nothing_where_the_tool_fits_and_keeps_away_from_the_walls() {
    let document = Document {
        stock: Default::default(),
        layers: vec![layer(1, MillOperation::Pocket, 1, 2.0)],
        objects: vec![object(2, 1, plate(), 0.0, 0.0)],
    };

    let toolpath = plan(&document);

    safe_moves(&toolpath);
    let cuts = cuts(&toolpath);
    let deepest: Vec<_> = cuts
        .iter()
        .filter(|(a, b)| a.z == -2.0 && b.z == -2.0)
        .collect();
    // No move at the depth, links included, comes nearer to a wall than the radius.
    for (a, b) in &deepest {
        for k in 0..=20 {
            let t = k as f64 / 20.0;
            let p = [a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t];
            assert!(inside_plate(p), "{p:?} leaves the pocket");
            assert!(to_plate(p) > 1.5 - 0.011, "{p:?} cuts the wall");
        }
    }
    // Every point that the tool can reach whole is under the tool at some time.
    let mut worst = 0.0f64;
    for i in 0..=400 {
        for j in 0..=300 {
            let p = [i as f64 * 0.1, j as f64 * 0.1];
            if !inside_plate(p) || to_plate(p) < 1.5 {
                continue;
            }
            let near = deepest
                .iter()
                .map(|(a, b)| segment_distance(p, [a.x, a.y], [b.x, b.y]))
                .fold(f64::INFINITY, f64::min);
            worst = worst.max(near);
        }
    }
    assert!(worst <= 1.5, "a spot {worst} mm from the tool is left");
}

#[test]
fn a_drill_goes_down_in_the_middle_of_every_shape_a_pass_at_a_time() {
    let document = Document {
        stock: Default::default(),
        layers: vec![layer(1, MillOperation::Drill, 1, 2.5)],
        objects: vec![
            object(2, 1, vec![geom::shapes::ellipse(5.0, 5.0)], 10.0, 10.0),
            object(3, 1, vec![geom::shapes::ellipse(5.0, 5.0)], 30.0, 10.0),
        ],
    };

    let toolpath = plan(&document);

    safe_moves(&toolpath);
    let cuts = cuts(&toolpath);
    // Each feed goes straight down in the middle of a circle.
    for (a, b) in &cuts {
        assert_eq!((a.x, a.y), (b.x, b.y));
        assert!(b.z < a.z);
        assert!([12.5, 32.5].contains(&b.x) && b.y == 12.5, "{b:?}");
    }
    let bottoms: Vec<f64> = cuts.iter().map(|(_, b)| b.z).collect();
    // Three passes to 2.5 mm, in equal steps, in each hole.
    let step = 2.5 / 3.0;
    let expected = [-step, -2.0 * step, -2.5];
    assert_eq!(bottoms.len(), 6);
    for (got, want) in bottoms.iter().zip(expected.iter().chain(&expected)) {
        assert!((got - want).abs() < 1e-9, "{bottoms:?}");
    }
}

#[test]
fn tabs_leave_bridges_in_the_deepest_passes_only() {
    let mut cut = layer(1, MillOperation::Outside, 1, 3.0);
    cut.mill.tabs = Tabs {
        count: 4,
        width: 4.0,
        height: 1.0,
    };
    let document = Document {
        stock: Default::default(),
        layers: vec![cut],
        objects: vec![object(
            2,
            1,
            vec![geom::shapes::rectangle(40.0, 30.0)],
            0.0,
            0.0,
        )],
    };

    let cuts = cuts(&plan(&document));

    // On the tabs the tool stays 1 mm above the bottom, so in the last pass (3 mm) it rises to
    // 2 mm four times, over 4 mm of material and the diameter of the tool.
    let over: Vec<_> = cuts
        .iter()
        .filter(|(a, b)| a.z == -2.0 && b.z == -2.0 && (a.x, a.y) != (b.x, b.y))
        .collect();
    let rises = cuts
        .iter()
        .filter(|(a, b)| a.z == -3.0 && b.z == -2.0)
        .count();
    assert_eq!(rises, 4);
    let lifted: f64 = over
        .iter()
        .map(|(a, b)| (b.x - a.x).hypot(b.y - a.y))
        .sum::<f64>();
    // The passes at 2 mm go all the way round; what is more is the four bridges.
    let ring: f64 = cuts
        .iter()
        .filter(|(a, b)| a.z == -1.0 && b.z == -1.0)
        .map(|(a, b)| (b.x - a.x).hypot(b.y - a.y))
        .sum();
    assert!(
        (lifted - ring - 4.0 * (4.0 + 3.0)).abs() < 1e-6,
        "{lifted} {ring}"
    );
}

#[test]
fn a_layer_with_another_tool_changes_the_tool_with_the_tool_up() {
    let document = Document {
        stock: Default::default(),
        layers: vec![
            layer(1, MillOperation::Engrave, 1, 0.5),
            layer(2, MillOperation::Outside, 2, 1.0),
            layer(3, MillOperation::On, 2, 1.0),
        ],
        objects: vec![
            object(4, 1, vec![geom::shapes::line(10.0, 0.0)], 0.0, 0.0),
            object(5, 2, vec![geom::shapes::rectangle(20.0, 20.0)], 0.0, 0.0),
            object(6, 3, vec![geom::shapes::line(0.0, 10.0)], 50.0, 0.0),
        ],
    };

    let toolpath = plan(&document);

    safe_moves(&toolpath);
    let tools: Vec<_> = toolpath
        .ops
        .iter()
        .enumerate()
        .filter_map(|(k, op)| matches!(op, Op::Tool(_)).then_some(k))
        .collect();
    assert_eq!(tools.len(), 2);
    assert_eq!(toolpath.ops[tools[1]], Op::Tool(2));
    let before = toolpath.ops[..tools[1]]
        .iter()
        .rev()
        .find_map(|op| match op {
            Op::Rapid(to) | Op::Feed { to, .. } => Some(to.z),
            _ => None,
        });
    assert_eq!(before, Some(SAFE));
}

#[test]
fn a_tool_that_the_mill_does_not_have_and_a_depth_of_nothing_are_refused() {
    let unknown = Document {
        stock: Default::default(),
        layers: vec![layer(1, MillOperation::On, 7, 1.0)],
        objects: vec![object(2, 1, vec![geom::shapes::line(10.0, 0.0)], 0.0, 0.0)],
    };
    let shallow = Document {
        stock: Default::default(),
        layers: vec![layer(1, MillOperation::On, 1, 0.0)],
        objects: vec![object(2, 1, vec![geom::shapes::line(10.0, 0.0)], 0.0, 0.0)],
    };

    for document in [unknown, shallow] {
        let error = cam::mill::plan_mill(&document, &mill()).unwrap_err();
        assert!(matches!(error, cam::PlanError::BadMill(_)), "{error}");
    }
}

/// A part with every operation: a text engraved, a pocket, holes and the outline with tabs, with
/// a change of the tool between. A change of the output fails the test.
pub fn sample() -> Document {
    let mut engrave = layer(1, MillOperation::Engrave, 1, 0.3);
    engrave.mill.tool = 1;
    let pocket = layer(2, MillOperation::Pocket, 2, 2.0);
    let drill = layer(3, MillOperation::Drill, 1, 4.0);
    let mut outline = layer(4, MillOperation::Outside, 2, 6.0);
    outline.mill.tabs = Tabs {
        count: 3,
        width: 4.0,
        height: 1.5,
    };
    Document {
        stock: Default::default(),
        layers: vec![engrave, pocket, drill, outline],
        objects: vec![
            object(5, 1, vec![geom::shapes::line(20.0, 0.0)], 10.0, 50.0),
            object(6, 2, vec![geom::shapes::rectangle(30.0, 20.0)], 5.0, 5.0),
            object(7, 3, vec![geom::shapes::ellipse(4.0, 4.0)], 45.0, 10.0),
            object(8, 3, vec![geom::shapes::ellipse(4.0, 4.0)], 45.0, 50.0),
            object(9, 4, vec![geom::shapes::rectangle(60.0, 60.0)], 0.0, 0.0),
        ],
    }
}

#[test]
fn the_sample_part_gives_the_toolpath_that_is_expected() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/mill/part.txt");
    let toolpath = plan(&sample());
    safe_moves(&toolpath);

    let mut snapshots = testkit::Snapshots::new();
    snapshots.check("a part on the mill", &file, &toolpath::to_text(&toolpath));
    snapshots.finish("UPDATE_SNAPSHOTS=1 cargo test -p cam --test mill");
}

#[test]
fn the_preview_has_a_cut_for_each_depth_and_the_time_of_every_move() {
    use toolpath::{Op, Point, Toolpath};
    let at = |x: f64, z: f64| Point { x, y: 0.0, z };
    let feed = |x: f64, z: f64, feed: f64| Op::Feed {
        to: at(x, z),
        power: 255,
        feed,
    };
    let toolpath = Toolpath {
        ops: vec![
            Op::Tool(1),
            // 3000 mm/min over 30 mm: 0.6 s; the Z of 5 mm at 800 mm/min is less.
            Op::Rapid(at(30.0, 5.0)),
            // A plunge of 6 mm at 60 mm/min: 6 s.
            feed(30.0, -1.0, 60.0),
            // 60 mm at 600 mm/min: 6 s, twice.
            feed(90.0, -1.0, 600.0),
            feed(30.0, -1.0, 600.0),
            feed(30.0, -2.0, 60.0),
            feed(90.0, -2.0, 600.0),
        ],
    };

    let preview = cam::mill::preview(&toolpath);

    assert_eq!(
        preview.cuts,
        // A plunge begins the cut at its depth, and the moves at that depth go on with it.
        [
            (
                1.0,
                vec![[30.0, 0.0], [30.0, 0.0], [90.0, 0.0], [30.0, 0.0]]
            ),
            (2.0, vec![[30.0, 0.0], [30.0, 0.0], [90.0, 0.0]]),
        ]
    );
    // 3 s of the spindle, 0.6 + 6 + 12 + 1 + 6.
    assert!((preview.seconds - 28.6).abs() < 1e-9, "{}", preview.seconds);
}

#[test]
fn a_layer_with_its_own_cutting_values_uses_them_and_the_next_one_those_of_the_tool() {
    let mut own = layer(2, MillOperation::On, 1, 1.0);
    own.mill.cutting = Some(doc::Cutting {
        feed: 300.0,
        plunge: 50.0,
        rpm: 7000,
        pass_depth: 0.5,
    });
    let document = Document {
        stock: Default::default(),
        layers: vec![
            layer(1, MillOperation::On, 1, 1.0),
            own,
            layer(3, MillOperation::On, 1, 1.0),
        ],
        objects: (1..=3)
            .map(|k| {
                let line = vec![geom::shapes::line(10.0, 0.0)];
                object(10 + k, k, line, 0.0, 10.0 * k as f64)
            })
            .collect(),
    };

    let toolpath = plan(&document);

    safe_moves(&toolpath);
    let speeds: Vec<usize> = (0..toolpath.ops.len())
        .filter(|&k| matches!(toolpath.ops[k], Op::Spindle(_)))
        .collect();
    assert_eq!(speeds.len(), 2);
    assert_eq!(toolpath.ops[speeds[0]], Op::Spindle(Some(7000)));
    assert_eq!(toolpath.ops[speeds[1]], Op::Spindle(None));
    // The spindle changes its speed above the material.
    for &k in &speeds {
        assert!(
            matches!(toolpath.ops[k - 1], Op::Rapid(to) if to.z == SAFE),
            "{:?}",
            toolpath.ops[k - 1]
        );
    }
    let feeds = |ops: &[Op]| {
        let mut feeds: Vec<f64> = ops
            .iter()
            .filter_map(|op| match op {
                Op::Feed { feed, .. } => Some(*feed),
                _ => None,
            })
            .collect();
        feeds.sort_by(f64::total_cmp);
        feeds
    };
    assert_eq!(feeds(&toolpath.ops[..speeds[0]]), [200.0, 600.0]);
    // Two passes of half a millimetre.
    assert_eq!(
        feeds(&toolpath.ops[speeds[0]..speeds[1]]),
        [50.0, 50.0, 300.0, 300.0]
    );
    assert_eq!(feeds(&toolpath.ops[speeds[1]..]), [200.0, 600.0]);
}

/// A shape on one layer, cut with the tool of 3 mm, with dogbones or without.
fn cornered(points: &str, operation: MillOperation, dogbones: bool) -> Toolpath {
    let mut layer = layer(1, operation, 1, 1.0);
    layer.mill.dogbones = dogbones;
    plan(&Document {
        stock: Default::default(),
        layers: vec![layer],
        objects: vec![object(
            2,
            1,
            vec![BezPath::from_svg(points).unwrap()],
            0.0,
            0.0,
        )],
    })
}

/// How near the middle of the tool comes to a point while it cuts.
fn nearest(toolpath: &Toolpath, p: [f64; 2]) -> f64 {
    cuts(toolpath)
        .iter()
        .filter(|(a, b)| a.z < 0.0 && b.z < 0.0)
        .map(|(a, b)| segment_distance(p, [a.x, a.y], [b.x, b.y]))
        .fold(f64::INFINITY, f64::min)
}

const ELL: &str = "M0,0 L30,0 L30,10 L10,10 L10,30 L0,30 Z";
const ELL_CORNERS: [[f64; 2]; 6] = [
    [0.0, 0.0],
    [30.0, 0.0],
    [30.0, 10.0],
    [10.0, 10.0],
    [10.0, 30.0],
    [0.0, 30.0],
];

#[test]
fn dogbones_clear_the_inside_corners_and_no_others() {
    let radius = 1.5;
    for operation in [
        MillOperation::Outside,
        MillOperation::Inside,
        MillOperation::Pocket,
    ] {
        let with = cornered(ELL, operation, true);
        let without = cornered(ELL, operation, false);
        safe_moves(&with);
        for corner in ELL_CORNERS {
            // Around the part only the corner in the bend is an inside one; in a hole all but it.
            let inside = (corner == [10.0, 10.0]) == (operation == MillOperation::Outside);
            let (near, before) = (nearest(&with, corner), nearest(&without, corner));
            let what = format!("{operation:?} {corner:?}: {near}, without {before}");
            if inside {
                // The edge of the tool is at the corner, and no further.
                assert!((near - radius).abs() < 1e-6, "{what}");
                assert!((before - radius * 2f64.sqrt()).abs() < 1e-6, "{what}");
            } else {
                assert!((near - before).abs() < 1e-9, "{what}");
            }
        }
    }
}

#[test]
fn a_curve_a_sharp_point_and_a_corner_where_the_tool_does_not_fit_get_no_dogbone() {
    for shape in [
        // A circle, and a hole narrower than the tool.
        "M10,0 C10,5.523 5.523,10 0,10 C-5.523,10 -10,5.523 -10,0 C-10,-5.523 -5.523,-10 0,-10 C5.523,-10 10,-5.523 10,0 Z",
        "M0,0 L2,0 L2,2 L0,2 Z",
    ] {
        for operation in [MillOperation::Inside, MillOperation::Pocket] {
            assert_eq!(
                cornered(shape, operation, true),
                cornered(shape, operation, false)
            );
        }
    }
    // The base has its dogbones, the point of 28 degrees has none.
    let sharp = "M0,0 L20,0 L10,40 Z";
    let tip = [10.0, 40.0];
    let (with, without) = (
        cornered(sharp, MillOperation::Inside, true),
        cornered(sharp, MillOperation::Inside, false),
    );
    assert_eq!(nearest(&with, tip), nearest(&without, tip));
    assert!((nearest(&with, [0.0, 0.0]) - 1.5).abs() < 1e-6);
}

/// Two plates of 40 × 30 mm side by side, cut out 3 mm deep with the tool of 3 mm.
fn two_plates(count: u32, first: Option<Vec<doc::Point>>) -> Document {
    let mut cut = layer(1, MillOperation::Outside, 1, 3.0);
    cut.mill.tabs = Tabs {
        count,
        width: 4.0,
        height: 1.0,
    };
    let plate = || vec![geom::shapes::rectangle(40.0, 30.0)];
    let mut left = object(2, 1, plate(), 0.0, 0.0);
    left.tabs = first;
    Document {
        stock: Default::default(),
        layers: vec![cut],
        objects: vec![left, object(3, 1, plate(), 100.0, 0.0)],
    }
}

/// How deep the cut goes in the end at a place of the way of the tool.
fn bottom(toolpath: &Toolpath, p: [f64; 2]) -> f64 {
    cuts(toolpath)
        .iter()
        .filter(|(a, b)| a.z == b.z && segment_distance(p, [a.x, a.y], [b.x, b.y]) < 1e-6)
        .map(|(a, _)| a.z)
        .fold(0.0, f64::min)
}

#[test]
fn tabs_by_hand_are_where_they_were_put_and_the_other_objects_keep_theirs() {
    // One in the middle of the lower side, one at each corner: wherever the way of the tool starts,
    // one of them is over its start.
    let tabs = [
        [20.0, 0.0],
        [0.0, 0.0],
        [40.0, 0.0],
        [40.0, 30.0],
        [0.0, 30.0],
    ];
    let tabs = tabs.map(|[x, y]| doc::Point::new(x, y)).to_vec();
    let toolpath = plan(&two_plates(2, Some(tabs)));
    safe_moves(&toolpath);

    // The tab of 4 mm and the tool on both sides of it: 3.5 mm to each side stay.
    for (x, z) in [
        (16.4, -3.0),
        (16.6, -2.0),
        (20.0, -2.0),
        (23.4, -2.0),
        (23.6, -3.0),
    ] {
        assert_eq!(bottom(&toolpath, [x, -1.5]), z, "at {x}");
    }
    let shallow = |x: f64, y: f64| bottom(&toolpath, [x, y]) == -2.0;
    for (x, y) in [(0.0, -1.5), (40.0, -1.5), (40.0, 31.5), (0.0, 31.5)] {
        // The arc around the corner is longer than the way to its middle on either side.
        assert!(shallow(x, y) || shallow(if x == 0.0 { -1.5 } else { 41.5 }, y.clamp(0.0, 30.0)));
    }

    // The other plate still has the two of the layer.
    let automatic = cam::mill::automatic_tabs(&two_plates(2, Some(Vec::new())), &mill());
    assert_eq!(automatic.len(), 2);
    assert!(
        automatic
            .iter()
            .all(|(id, at)| *id == ObjectId(3) && at[0] >= 100.0)
    );
}

#[test]
fn an_object_with_an_empty_list_has_no_tabs_and_a_layer_without_tabs_can_have_them_by_hand() {
    let none = plan(&two_plates(0, None));
    assert_eq!(plan(&two_plates(0, Some(Vec::new()))), none);
    assert!(cam::mill::automatic_tabs(&two_plates(0, None), &mill()).is_empty());

    let one = plan(&two_plates(0, Some(vec![doc::Point::new(20.0, 0.0)])));
    assert_eq!(bottom(&one, [20.0, -1.5]), -2.0);
    assert_eq!(bottom(&one, [120.0, -1.5]), -3.0);
}

#[test]
fn tabs_by_hand_go_with_the_object() {
    let mut document = two_plates(0, Some(vec![doc::Point::new(20.0, 0.0)]));
    document.objects[0].transform =
        Affine::translate((0.0, 200.0)) * Affine::rotate(std::f64::consts::FRAC_PI_2);
    // The lower side of the plate is now on the right, from (0, 200) up.
    assert_eq!(bottom(&plan(&document), [1.5, 220.0]), -2.0);
}

#[test]
fn automatic_tabs_that_are_taken_over_by_hand_stay_where_they_were() {
    // Not in the corners, where the tool goes round the same point of the outline for a while.
    let automatic = two_plates(4, None);
    let places = cam::mill::automatic_tabs(&automatic, &mill());
    assert_eq!(places.len(), 8);
    let own: Vec<doc::Point> = places
        .iter()
        .filter(|(id, _)| *id == ObjectId(2))
        .map(|(_, [x, y])| doc::Point::new(*x, *y))
        .collect();
    assert_eq!(own.len(), 4);
    let taken = two_plates(4, Some(own));
    let (before, after) = (plan(&automatic), plan(&taken));
    for (_, at) in &places {
        for (x, y) in [
            (at[0] - 1.5, at[1]),
            (at[0] + 1.5, at[1]),
            (at[0], at[1] - 1.5),
            (at[0], at[1] + 1.5),
        ] {
            assert_eq!(bottom(&before, [x, y]), bottom(&after, [x, y]), "{at:?}");
        }
    }
}
