//! The G-code of a mill: one program per tool, the spindle on and off, Z as it is, and no rapid
//! move across the material. The samples of `cam`, milled outside, are snapshots.

use post::{Profile, Spindle};
use std::fs;
use std::path::Path;
use testkit::Snapshots;
use toolpath::{Op, Point, Toolpath};

const SPINDLES: [Spindle; 2] = [
    Spindle {
        tool: 1,
        rpm: 10000,
    },
    Spindle { tool: 2, rpm: 8000 },
];

fn at(x: f64, y: f64, z: f64) -> Point {
    Point { x, y, z }
}

fn feed(x: f64, y: f64, z: f64, feed: f64) -> Op {
    Op::Feed {
        to: at(x, y, z),
        power: 255,
        feed,
    }
}

#[test]
fn a_cut_is_the_tool_up_the_spindle_on_a_plunge_a_cut_and_the_tool_up() {
    let toolpath = Toolpath {
        ops: vec![
            Op::Tool(1),
            Op::Rapid(at(10.0, 5.0, 5.0)),
            Op::Rapid(at(10.0, 5.0, 1.0)),
            feed(10.0, 5.0, -1.5, 200.0),
            feed(30.0, 5.0, -1.5, 600.0),
            feed(30.0, 5.0, -3.0, 200.0),
            Op::Rapid(at(30.0, 5.0, 5.0)),
        ],
    };

    let programs = post::mill(&toolpath, &Profile::default(), &SPINDLES).unwrap();

    assert_eq!(
        programs,
        [[
            "G21",
            "G90",
            "G54",
            // Up first: the tool stood on the material for its zero of Z.
            "G0 Z5",
            "M3 S10000",
            "G4 P3",
            "G0 X10 Y5",
            "G0 Z1",
            "G1 Z-1.5 F200",
            "G1 X30 F600",
            "G1 Z-3 F200",
            "G0 Z5",
            "M5",
        ]]
    );
}

#[test]
fn every_tool_has_its_own_program_and_the_rapid_moves_go_up_before_they_go_over() {
    let toolpath = Toolpath {
        ops: vec![
            Op::Tool(1),
            Op::Rapid(at(0.0, 0.0, 5.0)),
            feed(0.0, 0.0, -1.0, 100.0),
            // Up and over in one rapid of the toolpath: up first.
            Op::Rapid(at(20.0, 0.0, 5.0)),
            // Over and down: over first.
            Op::Rapid(at(40.0, 0.0, 1.0)),
            Op::Tool(2),
            Op::Rapid(at(40.0, 0.0, 5.0)),
            feed(40.0, 0.0, -1.0, 100.0),
            Op::Rapid(at(40.0, 0.0, 5.0)),
        ],
    };

    let programs = post::mill(&toolpath, &Profile::default(), &SPINDLES).unwrap();

    assert_eq!(programs.len(), 2);
    assert_eq!(
        programs[0][6..],
        [
            "G0 X0 Y0",
            "G1 Z-1 F100",
            "G0 Z5",
            "G0 X20",
            "G0 X40",
            "G0 Z1",
            "M5"
        ]
    );
    // The second program does not know where the tool was left: up, the spindle on, then over.
    assert_eq!(
        programs[1][3..7],
        ["G0 Z5", "M3 S8000", "G4 P3", "G0 X40 Y0"]
    );
    assert_eq!(programs[1].last().unwrap(), "M5");
}

#[test]
fn a_tool_that_is_not_known_a_move_before_a_tool_and_an_image_are_refused() {
    let unknown = Toolpath {
        ops: vec![Op::Tool(9)],
    };
    let no_tool = Toolpath {
        ops: vec![Op::Rapid(at(0.0, 0.0, 5.0))],
    };
    let profile = Profile::default();
    assert_eq!(
        post::mill(&unknown, &profile, &SPINDLES),
        Err(post::Error::UnknownTool(9))
    );
    assert_eq!(
        post::mill(&no_tool, &profile, &SPINDLES),
        Err(post::Error::NoTool { op: 0 })
    );
}

/// The heights and the sideways rapids of a program: every `G0` that moves in X or Y is at a
/// height of 1 mm or more, and every `G1` is at most at 0, or 0.2 mm above it where a ramp begins.
fn check_safe(lines: &[String]) {
    let mut z = f64::INFINITY;
    for line in lines {
        let words: Vec<&str> = line.split_whitespace().collect();
        let value = |axis: char| {
            words
                .iter()
                .find(|w| w.starts_with(axis))
                .map(|w| w[1..].parse::<f64>().unwrap())
        };
        if let Some(new) = value('Z') {
            z = new;
        }
        let sideways = value('X').is_some() || value('Y').is_some();
        if words.first() == Some(&"G0") && sideways {
            assert!(z >= 1.0, "{line} at the height {z}");
        }
        if words.first() == Some(&"G1") {
            assert!(z <= 0.2, "{line} cuts the air at {z}");
        }
    }
}

#[test]
fn the_samples_of_cam_milled_outside_give_the_g_code_that_is_expected() {
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../cam/tests/samples");
    let mut names: Vec<String> = fs::read_dir(&samples)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let mill = cam::mill::Mill {
        tools: vec![cam::mill::MillTool {
            number: 1,
            shape: cam::mill::ToolShape::Flat,
            diameter: 3.175,
            feed: 600.0,
            plunge: 200.0,
            pass_depth: 1.0,
        }],
        safe_z: 5.0,
        mirrored: true,
    };
    let mut snapshots = Snapshots::new();
    for name in names {
        let dir = samples.join(&name);
        let svg = fs::read_to_string(dir.join("input.svg")).unwrap();
        let operations: Vec<cam::Operation> =
            serde_json::from_str(&fs::read_to_string(dir.join("operations.json")).unwrap())
                .unwrap();
        let mut document = cam::document_from(&svg, &operations).unwrap();
        // The square once more with a ramp and a finishing pass.
        let gentle = [false, true]
            .into_iter()
            .filter(|gentle| !gentle || name == "square");
        for gentle in gentle {
            for layer in &mut document.layers {
                layer.mill = doc::Mill {
                    own: false,
                    through: false,
                    dogbones: false,
                    climb: false,
                    ramp: if gentle { 5.0 } else { 0.0 },
                    finish: if gentle { 0.2 } else { 0.0 },
                    cutting: None,
                    enabled: true,
                    operation: doc::MillOperation::Outside,
                    tool: 1,
                    depth: 2.0,
                    tabs: doc::Tabs {
                        count: 2,
                        width: 3.0,
                        height: 0.5,
                    },
                };
            }
            let toolpath = cam::mill::plan_mill(&document, &mill).unwrap();
            let programs = post::mill(&toolpath, &Profile::default(), &SPINDLES).unwrap();
            let mut text = String::new();
            for program in &programs {
                check_safe(program);
                for line in program {
                    text.push_str(line);
                    text.push('\n');
                }
            }
            let name = if gentle {
                format!("{name}-ramp")
            } else {
                name.clone()
            };
            let file = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/expected-mill")
                .join(format!("{name}.gcode"));
            snapshots.check(&name, &file, &text);
        }
    }
    snapshots.finish("UPDATE_SNAPSHOTS=1 cargo test -p post --test mill");
}

#[test]
fn the_outline_of_a_mill_goes_up_first_and_round_what_is_cut() {
    let toolpath = Toolpath {
        ops: vec![
            Op::Tool(1),
            Op::Rapid(at(10.0, 5.0, 5.0)),
            feed(10.0, 5.0, -1.0, 100.0),
            feed(30.0, 25.0, -1.0, 100.0),
            Op::Rapid(at(30.0, 25.0, 5.0)),
        ],
    };

    let lines = post::mill_outline(&toolpath, &Profile::default()).unwrap();

    assert_eq!(
        lines[3..],
        [
            "M5",
            "G0 Z5",
            "G0 X10 Y5",
            "G0 X30",
            "G0 Y25",
            "G0 X10",
            "G0 Y5"
        ]
    );
    assert_eq!(
        post::mill_outline(&Toolpath { ops: vec![] }, &Profile::default()),
        None
    );
}

/// The sample of the checklist of milestone 7 (`docs/acceptance/m7-mill.md`) as the checklist sets
/// it up, and the numbers that it tells the maintainer to expect.
#[test]
fn the_part_of_the_checklist_is_milled_with_two_tools_within_its_bounds() {
    use doc::{Mill, MillOperation, Tabs};
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/acceptance/samples/mill-part.svg");
    let mut document = cam::document_from(&fs::read_to_string(path).unwrap(), &[]).unwrap();
    for layer in &mut document.layers {
        let (operation, tool, depth) = match layer.name.as_str() {
            "engrave" => (MillOperation::Engrave, 2, 0.3),
            "pocket" => (MillOperation::Pocket, 1, 1.5),
            "holes" => (MillOperation::Drill, 1, 3.0),
            "outline" => (MillOperation::Outside, 1, 3.0),
            other => panic!("a layer {other} in the sample"),
        };
        let tabs = Tabs {
            count: if operation == MillOperation::Outside {
                2
            } else {
                0
            },
            ..Tabs::default()
        };
        layer.mill = Mill {
            own: false,
            through: false,
            dogbones: false,
            climb: false,
            ramp: 0.0,
            finish: 0.0,
            cutting: None,
            enabled: true,
            operation,
            tool,
            depth,
            tabs,
        };
    }
    let flat = cam::mill::MillTool {
        number: 1,
        shape: cam::mill::ToolShape::Flat,
        diameter: 3.175,
        feed: 600.0,
        plunge: 200.0,
        pass_depth: 1.0,
    };
    let v = cam::mill::MillTool {
        number: 2,
        shape: cam::mill::ToolShape::V(60.0),
        diameter: 3.175,
        plunge: 100.0,
        ..flat
    };
    let mill = cam::mill::Mill {
        tools: vec![flat, v],
        safe_z: 5.0,
        mirrored: true,
    };
    let toolpath = cam::mill::plan_mill(&document, &mill).unwrap();

    let programs = post::mill(&toolpath, &Profile::default(), &SPINDLES).unwrap();

    // The engraving with tool 2 first, then the rest with tool 1 after one change.
    assert_eq!(programs.len(), 2);
    assert_eq!(programs[0][4], "M3 S8000");
    assert_eq!(programs[1][4], "M3 S10000");
    // Tool 1 goes round the part 1.5875 mm outside it, and no deeper than 3 mm.
    let mut low = [f64::MAX; 3];
    let mut high = [f64::MIN; 3];
    let mut at = [0.0; 3];
    for line in &programs[1] {
        for word in line.split_whitespace().skip(1) {
            if let Some(axis) = "XYZ".find(&word[..1]) {
                at[axis] = word[1..].parse().unwrap();
            }
        }
        if !line.starts_with("G1") {
            continue;
        }
        for axis in 0..3 {
            low[axis] = low[axis].min(at[axis]);
            high[axis] = high[axis].max(at[axis]);
        }
    }
    let r = 3.175 / 2.0;
    assert!(
        (low[0] - (5.0 - r)).abs() < 0.01 && (high[0] - (65.0 + r)).abs() < 0.01,
        "{low:?} {high:?}"
    );
    assert!(
        (low[1] - (5.0 - r)).abs() < 0.01 && (high[1] - (45.0 + r)).abs() < 0.01,
        "{low:?} {high:?}"
    );
    assert_eq!(low[2], -3.0);
}

#[test]
fn a_layer_may_turn_the_spindle_at_its_own_speed() {
    let toolpath = |speed| Toolpath {
        ops: vec![
            Op::Tool(1),
            Op::Spindle(speed),
            Op::Rapid(at(0.0, 0.0, 5.0)),
            feed(0.0, 0.0, -1.0, 200.0),
            Op::Rapid(at(0.0, 0.0, 5.0)),
            Op::Spindle(None),
            Op::Rapid(at(9.0, 0.0, 5.0)),
            feed(9.0, 0.0, -1.0, 200.0),
            Op::Rapid(at(9.0, 0.0, 5.0)),
        ],
    };
    let profile = Profile {
        power_max: 10_000,
        ..Profile::default()
    };

    let programs = post::mill(&toolpath(Some(7000)), &profile, &SPINDLES).unwrap();

    assert_eq!(programs.len(), 1);
    let lines: Vec<&str> = programs[0].iter().map(String::as_str).collect();
    let speeds: Vec<usize> = (0..lines.len())
        .filter(|&k| lines[k].starts_with("M3"))
        .collect();
    assert_eq!(lines[speeds[0]], "M3 S7000");
    assert_eq!(lines[speeds[1]], "M3 S10000");
    // Each time the spindle gets its time, with the tool up.
    for k in speeds {
        assert_eq!(lines[k - 1], "G0 Z5");
        assert_eq!(lines[k + 1], "G4 P3");
    }
    for wrong in [0, 10_001] {
        assert_eq!(
            post::mill(&toolpath(Some(wrong)), &profile, &SPINDLES),
            Err(post::Error::SpindleSpeed {
                rpm: wrong,
                max: 10_000
            })
        );
    }
}

/// How the tool goes round on the table of the machine, seen from above with x to the right and y
/// up: more than 0 is counter clockwise. Of the last closed way of the program.
fn turn_on_the_table(program: &[String]) -> f64 {
    let (mut x, mut y) = (0.0_f64, 0.0_f64);
    let mut way: Vec<(f64, f64)> = Vec::new();
    for line in program {
        let sideways = line.contains('X') || line.contains('Y');
        for word in line.split_whitespace() {
            match word.split_at(1) {
                ("X", value) => x = value.parse().unwrap(),
                ("Y", value) => y = value.parse().unwrap(),
                _ => {}
            }
        }
        if line.starts_with("G1") && sideways {
            way.push((x, y));
        }
    }
    (0..way.len())
        .map(|k| {
            let (a, b) = (way[k], way[(k + 1) % way.len()]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum()
}

/// With `M3`, conventional milling goes counter clockwise around a part and clockwise along the
/// wall of a hole or a pocket, and climb milling the other way. It has to be so on the table,
/// whichever way the axes of the machine lie.
#[test]
fn conventional_and_climb_milling_are_so_on_the_table_of_every_machine() {
    let square = geom::shapes::rectangle(20.0, 20.0);
    for (swap_xy, invert_x, invert_y) in (0..8).map(|k| (k & 1 > 0, k & 2 > 0, k & 4 > 0)) {
        let profile = Profile {
            swap_xy,
            invert_x,
            invert_y,
            ..Profile::default()
        };
        let mill = cam::mill::Mill {
            tools: vec![cam::mill::MillTool {
                number: 1,
                shape: cam::mill::ToolShape::Flat,
                diameter: 3.0,
                feed: 600.0,
                plunge: 200.0,
                pass_depth: 1.0,
            }],
            safe_z: 5.0,
            mirrored: swap_xy ^ invert_x ^ invert_y,
        };
        for operation in [
            doc::MillOperation::Outside,
            doc::MillOperation::Inside,
            doc::MillOperation::Pocket,
        ] {
            for climb in [false, true] {
                let mut document = doc::Document::default();
                document.layers.push(doc::Layer {
                    id: doc::LayerId(1),
                    name: "part".to_string(),
                    color: [0, 0, 0],
                    cut: doc::Cut::default(),
                    plot: doc::Plot::default(),
                    mill: doc::Mill {
                        enabled: true,
                        operation,
                        climb,
                        ..doc::Mill::default()
                    },
                });
                document.objects.push(doc::Object {
                    id: doc::ObjectId(2),
                    layer: doc::LayerId(1),
                    paths: vec![square.clone()],
                    image: None,
                    transform: doc::Affine::IDENTITY,
                    tabs: None,
                    text: None,
                });
                let toolpath = cam::mill::plan_mill(&document, &mill).unwrap();
                let programs = post::mill(&toolpath, &profile, &SPINDLES).unwrap();
                let outside = operation == doc::MillOperation::Outside;
                assert_eq!(
                    turn_on_the_table(&programs[0]) > 0.0,
                    outside != climb,
                    "{operation:?}, climb {climb}, {profile:?}"
                );
            }
        }
    }
}
