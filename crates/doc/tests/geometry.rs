use doc::{
    Affine, Align, Axis, Command, Cut, Document, Editor, ObjectId, align, distribute, import_svg,
    pick, pick_inside,
};
use kurbo::{Point, Rect};

const DRAWING: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
  <g id="cut"><path d="M 0 0 H 10 V 10 H 0 Z"/><path d="M 20 0 H 30 V 10 H 20 Z"/></g>
  <g id="mark"><path d="M 0 20 H 30"/></g>
</svg>"#;

fn imported() -> Editor {
    let mut editor = Editor::new(Document::default());
    let command = import_svg(&mut editor, DRAWING).unwrap();
    editor.apply(command).unwrap();
    editor
}

fn names(document: &Document) -> Vec<&str> {
    document.layers.iter().map(|l| l.name.as_str()).collect()
}

#[test]
fn an_import_makes_a_layer_for_every_group_off_and_in_the_colours_of_the_palette() {
    let editor = imported();
    let document = editor.document();

    assert_eq!(names(document), ["cut", "mark"]);
    assert!(
        document.layers.iter().all(|l| l.cut == Cut::default()),
        "nothing is cut until it is switched on"
    );
    assert_eq!(document.layers[0].color, [0x1f, 0x77, 0xb4]);
    assert_eq!(document.layers[1].color, [0xd6, 0x27, 0x28]);
    assert_eq!(
        document.objects.len(),
        3,
        "one object for every path element"
    );
    assert!(
        document
            .objects
            .iter()
            .all(|o| o.transform == Affine::IDENTITY)
    );
    assert_eq!(document.objects[2].layer, document.layers[1].id);
}

#[test]
fn a_second_import_joins_a_layer_of_the_same_name_and_is_one_step_of_undo() {
    let mut editor = imported();
    let mut cut = editor.document().layers[0].clone();
    cut.cut.enabled = true;
    editor.apply(Command::UpdateLayer(cut)).unwrap();
    let before = editor.document().clone();

    let command = import_svg(
        &mut editor,
        DRAWING.replace("\"mark\"", "\"engrave\"").as_str(),
    )
    .unwrap();
    editor.apply(command).unwrap();

    assert_eq!(names(editor.document()), ["cut", "mark", "engrave"]);
    assert!(
        editor.document().layers[0].cut.enabled,
        "the layer that was there keeps its settings"
    );
    assert_eq!(editor.document().objects.len(), 6);
    assert_eq!(editor.document().layers[2].color, [0x2c, 0xa0, 0x2c]);
    assert!(editor.undo());
    assert_eq!(editor.document(), &before);
}

#[test]
fn a_file_that_is_not_an_svg_is_an_error_and_takes_no_ids() {
    let mut editor = Editor::new(Document::default());

    assert!(import_svg(&mut editor, "not svg").is_err());
}

fn ids(document: &Document) -> Vec<ObjectId> {
    document.objects.iter().map(|o| o.id).collect()
}

#[test]
fn a_click_picks_the_object_on_top_and_finds_an_object_where_it_was_moved_to() {
    let mut editor = imported();
    let [first, second, line] = ids(editor.document())[..] else {
        panic!()
    };

    assert_eq!(
        pick(editor.document(), Point::new(5.0, 5.0), 0.5),
        Some(first)
    );
    assert_eq!(
        pick(editor.document(), Point::new(15.0, 20.2), 0.5),
        Some(line)
    );
    assert_eq!(pick(editor.document(), Point::new(50.0, 50.0), 0.5), None);

    // The second square is put over the first one: it is above it, so it is picked.
    editor
        .apply(Command::Transform {
            ids: vec![second],
            by: Affine::translate((-20.0, 0.0)),
        })
        .unwrap();
    assert_eq!(
        pick(editor.document(), Point::new(5.0, 5.0), 0.5),
        Some(second)
    );
    assert_eq!(pick(editor.document(), Point::new(25.0, 5.0), 0.5), None);
}

#[test]
fn a_rectangle_picks_only_the_objects_that_are_wholly_inside_it() {
    let editor = imported();
    let [first, second, _] = ids(editor.document())[..] else {
        panic!()
    };

    assert_eq!(
        pick_inside(editor.document(), Rect::new(-1.0, -1.0, 31.0, 11.0)),
        [first, second]
    );
    assert_eq!(
        pick_inside(editor.document(), Rect::new(-1.0, -1.0, 25.0, 11.0)),
        [first]
    );
}

#[test]
fn aligning_is_one_step_that_moves_the_objects_and_can_be_undone() {
    let mut editor = imported();
    let before = editor.document().clone();
    let all = ids(editor.document());
    // The right edge of them all. usvg reads in f32, so it is not exactly 30.
    let edge = before
        .objects
        .iter()
        .map(|o| geom::bounds(&o.paths, o.transform).unwrap().x1)
        .fold(f64::MIN, f64::max);

    editor
        .apply(align(editor.document(), &all, Align::Right).unwrap())
        .unwrap();

    let rights: Vec<f64> = editor
        .document()
        .objects
        .iter()
        .map(|o| geom::bounds(&o.paths, o.transform).unwrap().x1)
        .collect();
    assert!(
        rights.iter().all(|r| (r - edge).abs() < 1e-9),
        "{rights:?} against {edge}"
    );
    assert!(editor.undo());
    assert_eq!(editor.document(), &before);
}

#[test]
fn distributing_spreads_the_objects_out_as_one_step() {
    let mut editor = imported();
    let [first, second, line] = ids(editor.document())[..] else {
        panic!()
    };
    editor
        .apply(Command::Transform {
            ids: vec![line],
            by: Affine::translate((40.0, 0.0)),
        })
        .unwrap();

    editor
        .apply(distribute(editor.document(), &[first, second, line], Axis::Horizontal).unwrap())
        .unwrap();

    let b: Vec<Rect> = editor
        .document()
        .objects
        .iter()
        .map(|o| geom::bounds(&o.paths, o.transform).unwrap())
        .collect();
    assert!(
        ((b[1].x0 - b[0].x1) - (b[2].x0 - b[1].x1)).abs() < 1e-9,
        "{b:?}"
    );
}

#[test]
fn aligning_an_object_that_is_not_there_is_an_error() {
    let editor = imported();

    assert_eq!(
        align(editor.document(), &[ObjectId(999)], Align::Left),
        Err(doc::Error::UnknownObject(ObjectId(999)))
    );
}

#[test]
fn a_click_on_an_outline_wins_over_the_inside_of_a_shape_on_top() {
    // A line under a large closed square that is above it: a click on the line picks the line,
    // a click inside the square away from the line picks the square.
    let mut editor = Editor::new(Document::default());
    let drawing = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
      <g id="a"><path d="M 10 20 H 30"/><path d="M 0 0 H 100 V 50 H 0 Z"/></g></svg>"#;
    let command = import_svg(&mut editor, drawing).unwrap();
    editor.apply(command).unwrap();
    let [line, square] = ids(editor.document())[..] else {
        panic!()
    };

    assert_eq!(
        pick(editor.document(), Point::new(20.0, 20.2), 0.5),
        Some(line)
    );
    assert_eq!(
        pick(editor.document(), Point::new(60.0, 30.0), 0.5),
        Some(square)
    );
    assert_eq!(
        pick(editor.document(), Point::new(100.2, 25.0), 0.5),
        Some(square)
    );
}
