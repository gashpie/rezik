//! The way of a mill down into the material and its finishing pass, tried on a block of material: a grid of heights
//! from which every move takes what is under the tool.

use cam::mill::{Mill, MillTool, ToolShape, plan_noting};
use doc::{Affine, Document, Layer, LayerId, MillOperation, Object, ObjectId, Tabs};
use toolpath::{Op, Point, Toolpath};

const RADIUS: f64 = 1.5;
const PASS: f64 = 1.0;
const DEPTH: f64 = 3.0;
/// The size of a cell of the grid, and the place of its corner, in mm.
const CELL: f64 = 0.2;
const CORNER: f64 = -6.0;
const SIDE: usize = 300;

fn mill(mirrored: bool) -> Mill {
    Mill {
        tools: vec![MillTool {
            number: 1,
            shape: ToolShape::Flat,
            diameter: 2.0 * RADIUS,
            feed: 600.0,
            plunge: 200.0,
            pass_depth: PASS,
        }],
        safe_z: 5.0,
        mirrored,
    }
}

type Shape = (f64, [f64; 2], bool);

/// Squares (or circles) with their side and their middle.
fn drawing(settings: doc::Mill, shapes: &[Shape]) -> Document {
    let object = |(k, &(size, [x, y], round)): (usize, &Shape)| Object {
        id: ObjectId(k as u64 + 2),
        layer: LayerId(1),
        paths: vec![if round {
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
        layers: vec![Layer {
            id: LayerId(1),
            name: "part".to_string(),
            color: [0; 3],
            cut: Default::default(),
            plot: Default::default(),
            mill: doc::Mill {
                enabled: true,
                depth: DEPTH,
                ..settings
            },
        }],
        objects: shapes.iter().enumerate().map(object).collect(),
    }
}

/// The material, and what was seen while it was cut.
struct Block {
    heights: Vec<f64>,
    /// The most that was taken at once, of the cells well under the tool.
    deepest_bite: f64,
    /// The steepest way down into material, as a tangent.
    steepest: f64,
}

impl Block {
    fn cell(p: [f64; 2]) -> usize {
        let at = |v: f64| ((v - CORNER) / CELL) as usize;
        at(p[1]) * SIDE + at(p[0])
    }

    fn height(&self, p: [f64; 2]) -> f64 {
        self.heights[Block::cell(p)]
    }

    fn cut(toolpath: &Toolpath) -> Block {
        let mut block = Block {
            heights: vec![0.0; SIDE * SIDE],
            deepest_bite: 0.0,
            steepest: 0.0,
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
            let flat = (to.x - at.x).hypot(to.y - at.y);
            let steps = (flat.max((to.z - at.z).abs()) / 0.1).ceil().max(1.0);
            let mut taken = false;
            for k in 0..=steps as usize {
                let t = k as f64 / steps;
                let p = [
                    at.x + (to.x - at.x) * t,
                    at.y + (to.y - at.y) * t,
                    at.z + (to.z - at.z) * t,
                ];
                taken |= block.stamp(p);
            }
            assert!(
                !(taken && fast),
                "a fast move in the material: {at:?} to {to:?}"
            );
            if taken && to.z < at.z {
                block.steepest = block.steepest.max((at.z - to.z) / flat);
            }
            at = to;
        }
        block
    }

    /// Takes what is under the tool, and says whether there was anything.
    fn stamp(&mut self, [x, y, z]: [f64; 3]) -> bool {
        let mut taken = false;
        let cells = |v: f64, by: f64| ((v + by - CORNER) / CELL) as usize;
        for j in cells(y, -RADIUS)..=cells(y, RADIUS) {
            for i in cells(x, -RADIUS)..=cells(x, RADIUS) {
                let middle = |k: usize| CORNER + (k as f64 + 0.5) * CELL;
                let far = (middle(i) - x).hypot(middle(j) - y);
                let height = &mut self.heights[j * SIDE + i];
                if far < RADIUS && *height > z + 1e-9 {
                    if far < RADIUS - CELL {
                        taken = true;
                        self.deepest_bite = self.deepest_bite.max(*height - z);
                    }
                    *height = z;
                }
            }
        }
        taken
    }
}

/// How far a point is inside the square or the circle (less than 0 is outside).
fn inside(p: [f64; 2], (size, [x, y], round): Shape) -> f64 {
    let (dx, dy) = ((p[0] - x).abs(), (p[1] - y).abs());
    if round {
        size / 2.0 - dx.hypot(dy)
    } else {
        size / 2.0 - dx.max(dy)
    }
}

fn points() -> impl Iterator<Item = [f64; 2]> {
    let at = |k: usize| CORNER + (k as f64 + 0.5) * CELL;
    (10..SIDE - 10).flat_map(move |j| (10..SIDE - 10).map(move |i| [at(i), at(j)]))
}

const PART: [Shape; 2] = [(30.0, [15.0, 15.0], false), (16.0, [15.0, 15.0], true)];

#[test]
fn a_ramp_goes_down_no_steeper_than_asked_and_cuts_the_same_part() {
    for ramp in [2.0, 10.0] {
        for (finish, count) in [(0.0, 0), (0.0, 3), (0.3, 0), (0.3, 3)] {
            for mirrored in [false, true] {
                let settings = doc::Mill {
                    ramp,
                    finish,
                    tabs: Tabs {
                        count,
                        width: 4.0,
                        height: 1.2,
                    },
                    ..Default::default()
                };
                let document = drawing(settings, &PART);
                let (toolpath, straight) = plan_noting(&document, &mill(mirrored)).unwrap();
                let what = format!("ramp {ramp}, finish {finish}, {count} tabs");
                assert!(straight.is_empty(), "{what}");
                let block = Block::cut(&toolpath);
                let steepest = block.steepest.atan().to_degrees();
                assert!(steepest <= ramp + 0.01, "{what}: {steepest} degrees");
                assert!(steepest > 0.0, "{what}");
                // A bridge that is left in the last pass is 0.2 mm under the pass before.
                let bite = if finish == 0.0 { PASS } else { DEPTH };
                assert!(
                    block.deepest_bite <= bite + 0.05,
                    "{what}: {} mm at once",
                    block.deepest_bite
                );
                let mut bridged = 0;
                for p in points() {
                    let height = block.height(p);
                    // How far into the part: not in its hole.
                    let part = inside(p, PART[0]).min(-inside(p, PART[1]));
                    if part > CELL {
                        assert_eq!(height, 0.0, "{what}: the part at {p:?}");
                    } else if part < -CELL && part > -2.0 * RADIUS + CELL {
                        // The corners of the square are cut round.
                        let corner = inside(p, (30.0, [15.0, 15.0], false)) < 0.0
                            && [0, 1].iter().all(|&k| !(0.0..=30.0).contains(&p[k]));
                        assert!(height >= -DEPTH - 1e-9, "{what}: too deep at {p:?}");
                        if height > -DEPTH + 1e-9 && !corner {
                            assert!(
                                count > 0 && height >= -DEPTH + 1.2 - 1e-9,
                                "{what}: {height} left at {p:?}"
                            );
                            bridged += 1;
                        }
                    }
                }
                // Each of the 6 bridges is 4 mm long and as wide as the tool, less the edges that were not looked at.
                let area = f64::from(bridged) * CELL * CELL;
                let wanted = 2.0 * f64::from(count) * 4.0 * (2.0 * RADIUS - 2.0 * CELL);
                assert!(
                    (area - wanted).abs() <= 0.35 * wanted,
                    "{what}: bridges of {area}, not {wanted} mm2"
                );
            }
        }
    }
}

#[test]
fn a_pocket_goes_down_on_a_ramp_and_its_walls_are_finished() {
    // One that the rings fill, one with a tiny ring in the middle, and a round one.
    let pockets = [
        (14.0, [5.0, 5.0], false),
        (10.3, [25.0, 5.0], false),
        (12.0, [5.0, 25.0], true),
    ];
    for finish in [0.0, 0.3] {
        let settings = doc::Mill {
            operation: MillOperation::Pocket,
            ramp: 3.0,
            finish,
            ..Default::default()
        };
        let (toolpath, straight) = plan_noting(&drawing(settings, &pockets), &mill(false)).unwrap();
        assert!(straight.is_empty(), "finish {finish}");
        let block = Block::cut(&toolpath);
        assert!(
            block.steepest.atan().to_degrees() <= 3.01,
            "finish {finish}"
        );
        for p in points() {
            let height = block.height(p);
            let deep = pockets
                .iter()
                .map(|&pocket| inside(p, pocket))
                .fold(f64::MIN, f64::max);
            // The round tool leaves the corners.
            let corner = pockets.iter().any(|&(size, [x, y], round)| {
                let far = size / 2.0 - RADIUS;
                !round && (p[0] - x).abs() > far && (p[1] - y).abs() > far
            });
            if deep < -CELL {
                assert_eq!(height, 0.0, "finish {finish}: outside at {p:?}");
            } else if deep > CELL && !corner {
                assert_eq!(height, -DEPTH, "finish {finish}: at {p:?}");
            }
        }
    }
}

#[test]
fn where_there_is_no_room_it_goes_straight_down_and_says_so() {
    let settings = doc::Mill {
        operation: MillOperation::Inside,
        ramp: 3.0,
        ..Default::default()
    };
    // The way of the tool in a hole of 3.2 mm is a circle of 0.2 mm.
    let tight = drawing(settings.clone(), &[(3.2, [15.0, 15.0], true)]);
    assert_eq!(plan_noting(&tight, &mill(false)).unwrap().1, [LayerId(1)]);
    // Without a ramp there is nothing to say.
    let none = doc::Mill {
        ramp: 0.0,
        ..settings
    };
    let without = drawing(none, &[(3.2, [15.0, 15.0], true)]);
    assert!(plan_noting(&without, &mill(false)).unwrap().1.is_empty());
}

#[test]
fn a_neck_as_wide_as_the_tool_is_not_finished_at_the_full_depth_at_once() {
    // The holes of 3.2 mm have room for the tool, but not for the cuts that leave 0.3 mm at the walls.
    let settings = doc::Mill {
        operation: MillOperation::Inside,
        finish: 0.3,
        ..Default::default()
    };
    let toolpath = plan_noting(
        &drawing(settings, &[(3.2, [15.0, 15.0], true)]),
        &mill(false),
    )
    .unwrap()
    .0;
    let block = Block::cut(&toolpath);
    assert!(block.deepest_bite <= PASS + 0.05, "{}", block.deepest_bite);
    assert_eq!(block.height([15.0, 15.0]), -DEPTH);
}

#[test]
fn an_open_line_and_an_engraving_go_down_there_and_back() {
    let mut line = geom::shapes::line(20.0, 0.0);
    line.apply_affine(Affine::translate((5.0, 15.0)));
    let settings = doc::Mill {
        operation: MillOperation::Engrave,
        ramp: 5.0,
        ..Default::default()
    };
    let mut document = drawing(settings, &[(1.0, [0.0, 0.0], false)]);
    document.objects[0].paths = vec![line];
    document.objects[0].transform = Affine::IDENTITY;
    let (toolpath, straight) = plan_noting(&document, &mill(false)).unwrap();
    assert!(straight.is_empty());
    let block = Block::cut(&toolpath);
    assert!(block.steepest.atan().to_degrees() <= 5.01);
    assert!(block.deepest_bite <= PASS + 0.05);
    for x in [5.0, 15.0, 25.0] {
        assert_eq!(block.height([x, 15.0]), -DEPTH);
    }
}

/// The finishing way comes into the slot, where the tool does not fit with what is left for it, so the two ways are not
/// equally long and their tabs would be in other places.
#[test]
fn tabs_hold_a_part_with_a_slot_that_only_the_finishing_pass_fits_into() {
    let u = "M0,0 H40 V40 H21.65 V10 H18.35 V40 H0 Z";
    for by_hand in [None, Some(vec![doc::Point::new(40.0, 12.0)])] {
        for count in [2, 3, 4] {
            let settings = doc::Mill {
                operation: MillOperation::Outside,
                finish: 0.3,
                tabs: Tabs {
                    count,
                    width: 4.0,
                    height: 1.2,
                },
                ..Default::default()
            };
            let mut document = drawing(settings, &[(40.0, [20.0, 20.0], false)]);
            document.objects[0].paths = vec![doc::BezPath::from_svg(u).unwrap()];
            document.objects[0].tabs = by_hand.clone();
            let (toolpath, _) = plan_noting(&document, &mill(true)).unwrap();
            let block = Block::cut(&toolpath);
            // From the sheet over all that is not cut through.
            let stays = |cell: usize| block.heights[cell] > -DEPTH + 0.1;
            let mut seen = vec![false; SIDE * SIDE];
            let mut next = vec![0];
            while let Some(cell) = next.pop() {
                if seen[cell] || !stays(cell) {
                    continue;
                }
                seen[cell] = true;
                let (x, y) = (cell % SIDE, cell / SIDE);
                next.extend((x > 0).then(|| cell - 1));
                next.extend((x + 1 < SIDE).then(|| cell + 1));
                next.extend((y > 0).then(|| cell - SIDE));
                next.extend((y + 1 < SIDE).then(|| cell + SIDE));
            }
            let held = seen[Block::cell([5.0, 5.0])];
            assert!(held, "{count} tabs, by hand {by_hand:?}: the part is loose");
        }
    }
}
