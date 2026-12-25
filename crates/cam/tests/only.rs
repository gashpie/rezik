//! A job of only some objects: each is cut as it is in the job of the whole drawing.

use cam::mill::{Mill, MillTool, ToolShape, plan_mill, plan_only};
use doc::{Affine, BezPath, Document, Layer, LayerId, MillOperation, Object, ObjectId, Tabs};
use toolpath::{Op, Toolpath};

fn rectangle(x: f64, y: f64, w: f64, h: f64) -> BezPath {
    Affine::translate((x, y)) * geom::shapes::rectangle(w, h)
}

/// The shapes are objects with the ids from 1, on one layer that a laser cuts and a mill cuts out.
fn drawing(shapes: Vec<BezPath>) -> Document {
    let mut layer = Layer {
        id: LayerId(100),
        name: "a".into(),
        color: [0; 3],
        cut: Default::default(),
        plot: Default::default(),
        mill: Default::default(),
    };
    layer.cut.enabled = true;
    layer.cut.feed = 600.0;
    layer.cut.power_percent = 50.0;
    layer.mill.enabled = true;
    layer.mill.operation = MillOperation::Outside;
    layer.mill.tool = 1;
    layer.mill.depth = 1.0;
    let object = |(k, path)| Object {
        id: ObjectId(k as u64 + 1),
        layer: layer.id,
        paths: vec![path],
        image: None,
        transform: Affine::IDENTITY,
        tabs: None,
        text: None,
    };
    Document {
        stock: Default::default(),
        objects: shapes.into_iter().enumerate().map(object).collect(),
        layers: vec![layer.clone()],
    }
}

fn mill() -> Mill {
    Mill {
        safe_z: 5.0,
        mirrored: true,
        tools: vec![MillTool {
            number: 1,
            shape: ToolShape::Flat,
            diameter: 2.0,
            feed: 600.0,
            plunge: 200.0,
            pass_depth: 1.0,
        }],
    }
}

/// The bounds of what is cut in the material, rounded to hundredths.
fn bounds(toolpath: &Toolpath) -> [f64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for op in &toolpath.ops {
        if let Op::Feed { to, power, .. } = op
            && *power > 0
        {
            b = [
                b[0].min(to.x),
                b[1].min(to.y),
                b[2].max(to.x),
                b[3].max(to.y),
            ];
        }
    }
    b.map(|v| (v * 100.0).round() / 100.0)
}

fn milled(document: &Document, only: &[u64]) -> Toolpath {
    let only: Vec<ObjectId> = only.iter().map(|&id| ObjectId(id)).collect();
    plan_only(document, &mill(), Some(&only)).unwrap().0
}

fn burned(document: &Document, only: &[u64]) -> Toolpath {
    let only: Vec<ObjectId> = only.iter().map(|&id| ObjectId(id)).collect();
    cam::plan_only(document, Some(&only)).unwrap()
}

fn plate() -> Document {
    drawing(vec![
        rectangle(0.0, 0.0, 40.0, 40.0),
        rectangle(10.0, 10.0, 20.0, 20.0),
    ])
}

#[test]
fn a_hole_alone_is_cut_inside_its_line_and_a_part_outside() {
    let mut document = plate();
    document.layers[0].cut.kerf = 0.2;
    assert_eq!(bounds(&burned(&document, &[2])), [10.1, 10.1, 29.9, 29.9]);
    assert_eq!(bounds(&burned(&document, &[1])), [-0.1, -0.1, 40.1, 40.1]);
    for finish in [0.0, 0.2] {
        document.layers[0].mill.finish = finish;
        assert_eq!(bounds(&milled(&document, &[2])), [11.0, 11.0, 29.0, 29.0]);
        assert_eq!(
            bounds(&milled(&document, &[1]))[..2],
            [-1.0 - finish, -1.0 - finish]
        );
    }
    document.layers[0].mill.operation = MillOperation::Inside;
    document.layers[0].mill.finish = 0.0;
    assert_eq!(bounds(&milled(&document, &[2])), [9.0, 9.0, 31.0, 31.0]);
}

#[test]
fn all_the_objects_chosen_are_the_whole_job_and_none_is_nothing() {
    let mut document = plate();
    document.layers[0].cut.kerf = 0.2;
    document.layers[0].cut.lead = 2.0;
    document.layers[0].mill.tabs = Tabs {
        count: 2,
        width: 3.0,
        height: 0.5,
    };
    assert_eq!(
        burned(&document, &[1, 2]),
        cam::plan_document(&document).unwrap()
    );
    assert!(burned(&document, &[]).ops.is_empty());
    for operation in [
        MillOperation::Outside,
        MillOperation::Inside,
        MillOperation::On,
        MillOperation::Pocket,
        MillOperation::Drill,
        MillOperation::Engrave,
    ] {
        document.layers[0].mill.operation = operation;
        assert_eq!(
            milled(&document, &[1, 2]),
            plan_mill(&document, &mill()).unwrap(),
            "{operation:?}"
        );
        assert!(milled(&document, &[]).ops.is_empty(), "{operation:?}");
    }
}

#[test]
fn a_pocket_keeps_the_islands_that_were_not_chosen() {
    let mut document = plate();
    document.layers[0].mill.operation = MillOperation::Pocket;
    assert_eq!(
        milled(&document, &[1]),
        plan_mill(&document, &mill()).unwrap()
    );
    // An island alone is no area to be cleared.
    assert!(milled(&document, &[2]).ops.is_empty());
}

#[test]
fn lines_and_shapes_on_the_line_are_only_those_that_were_chosen() {
    let mut line = BezPath::new();
    line.move_to((50.0, 0.0));
    line.line_to((60.0, 0.0));
    let mut document = drawing(vec![rectangle(0.0, 0.0, 10.0, 10.0), line]);
    for operation in [MillOperation::On, MillOperation::Engrave] {
        document.layers[0].mill.operation = operation;
        assert_eq!(bounds(&milled(&document, &[2])), [50.0, 0.0, 60.0, 0.0]);
        assert_eq!(bounds(&milled(&document, &[1])), [0.0, 0.0, 10.0, 10.0]);
    }
    // A tab that was put on another shape by hand comes to none of these.
    document.layers[0].mill.operation = MillOperation::On;
    document.objects[0].tabs = Some(vec![doc::Point::new(10.0, 5.0)]);
    document.objects[1].paths = vec![rectangle(12.0, 0.0, 10.0, 10.0)];
    let one = milled(&document, &[2]);
    document.objects.remove(0);
    assert_eq!(one, plan_mill(&document, &mill()).unwrap());
}

#[test]
fn a_lead_in_keeps_away_from_a_part_that_is_not_cut() {
    let mut document = drawing(vec![
        rectangle(0.0, 0.0, 20.0, 20.0),
        rectangle(-22.0, -22.0, 20.0, 64.0),
        rectangle(0.0, -22.0, 20.0, 20.0),
    ]);
    document.layers[0].cut.lead = 3.0;
    let first = |toolpath: &Toolpath| match toolpath.ops[0] {
        Op::Rapid(p) => [p.x, p.y],
        ref other => panic!("{other:?}"),
    };
    let [x, y] = first(&burned(&document, &[1]));
    let inside = |[x0, y0, x1, y1]: [f64; 4]| x > x0 && x < x1 && y > y0 && y < y1;
    assert!(
        !inside([-22.0, -22.0, -2.0, 42.0]) && !inside([0.0, -22.0, 20.0, -2.0]),
        "{x} {y}"
    );
    // Without the neighbours it would begin at the first corner, where they are.
    document.objects.truncate(1);
    assert_ne!(first(&burned(&document, &[1])), [x, y]);
}

#[test]
fn a_layer_that_nothing_was_chosen_of_may_have_a_tool_that_is_missing() {
    let mut document = plate();
    let mut other = document.layers[0].clone();
    other.id = LayerId(101);
    other.mill.tool = 9;
    document.layers.push(other);
    document.objects[1].layer = LayerId(101);
    assert!(plan_mill(&document, &mill()).is_err());
    assert!(!milled(&document, &[1]).ops.is_empty());
}
