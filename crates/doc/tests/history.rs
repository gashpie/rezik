use doc::{Affine, BezPath, Command, Cut, Document, Editor, Layer, Object};

fn editor_with_a_layer() -> Editor {
    let mut editor = Editor::new(Document::default());
    let id = editor.new_layer_id();
    let layer = Layer {
        plot: doc::Plot::default(),
        mill: doc::Mill::default(),
        id,
        name: "cut".to_string(),
        color: [0, 0, 0],
        cut: Cut::default(),
    };
    editor.apply(Command::InsertLayer(0, layer)).unwrap();
    editor
}

fn add_object(editor: &mut Editor) -> doc::ObjectId {
    let id = editor.new_object_id();
    let layer = editor.document().layers[0].id;
    let paths = vec![BezPath::from_svg("M 0 0 L 1 1").unwrap()];
    let len = editor.document().objects.len();
    editor
        .apply(Command::Insert(vec![(
            len,
            Object {
                tabs: None,
                text: None,
                id,
                layer,
                paths,
                image: None,
                transform: Affine::IDENTITY,
            },
        )]))
        .unwrap();
    id
}

#[test]
fn undo_and_redo_go_back_and_forth_over_the_history() {
    let mut editor = editor_with_a_layer();
    let start = editor.document().clone();
    let id = add_object(&mut editor);
    let added = editor.document().clone();
    editor
        .apply(Command::Transform {
            ids: vec![id],
            by: Affine::translate((3.0, 4.0)),
        })
        .unwrap();
    let moved = editor.document().clone();

    assert!(editor.undo());
    assert_eq!(editor.document(), &added);
    assert!(editor.undo());
    assert_eq!(editor.document(), &start);
    assert!(editor.redo());
    assert!(editor.redo());
    assert_eq!(editor.document(), &moved);
    assert!(!editor.redo(), "nothing more to redo");
}

#[test]
fn there_is_nothing_to_undo_in_a_new_editor_and_nothing_to_redo() {
    let mut editor = Editor::new(Document::default());

    assert!(!editor.can_undo() && !editor.can_redo());
    assert!(!editor.undo());
    assert!(!editor.redo());
    assert_eq!(editor.revision(), 0);
}

#[test]
fn a_new_command_after_an_undo_drops_what_could_have_been_redone() {
    let mut editor = editor_with_a_layer();
    let id = add_object(&mut editor);
    editor
        .apply(Command::Transform {
            ids: vec![id],
            by: Affine::rotate(1.0),
        })
        .unwrap();
    editor.undo();
    assert!(editor.can_redo());

    editor
        .apply(Command::Transform {
            ids: vec![id],
            by: Affine::scale(2.0),
        })
        .unwrap();

    assert!(!editor.can_redo());
    assert!(!editor.redo());
}

#[test]
fn a_command_that_fails_is_not_in_the_history_and_changes_nothing() {
    let mut editor = editor_with_a_layer();
    let revision = editor.revision();
    let before = editor.document().clone();

    assert!(
        editor
            .apply(Command::Remove(vec![doc::ObjectId(999)]))
            .is_err()
    );

    assert_eq!(editor.document(), &before);
    assert_eq!(editor.revision(), revision);
    assert!(editor.undo(), "only the layer is in the history");
    assert!(!editor.undo());
}

#[test]
fn the_revision_grows_with_every_change_also_with_undo_and_redo() {
    let mut editor = editor_with_a_layer();
    let mut seen = vec![editor.revision()];
    add_object(&mut editor);
    seen.push(editor.revision());
    editor.undo();
    seen.push(editor.revision());
    editor.redo();
    seen.push(editor.revision());

    assert!(seen.windows(2).all(|pair| pair[1] > pair[0]), "{seen:?}");
}

#[test]
fn an_id_is_never_given_twice_also_not_after_an_undo() {
    let mut editor = editor_with_a_layer();
    let first = add_object(&mut editor);
    editor.undo();

    let second = editor.new_object_id();

    assert_ne!(first, second);
}

#[test]
fn an_editor_of_an_opened_document_gives_ids_above_the_ones_it_has() {
    let mut editor = editor_with_a_layer();
    add_object(&mut editor);
    let highest = editor.document().objects[0]
        .id
        .0
        .max(editor.document().layers[0].id.0);

    let mut opened = Editor::new(editor.document().clone());

    assert!(opened.new_object_id().0 > highest);
    assert!(opened.new_layer_id().0 > highest);
}
