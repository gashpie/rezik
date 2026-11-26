mod common;

use common::random_document;
use doc::project::{self, ProjectError};
use doc::{Affine, Command, Document, Editor, import_svg};

const DRAWING: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
  <g id="cut"><circle cx="20" cy="20" r="10"/><path d="M 40 0 H 50 V 10 H 40 Z M 60 0 L 70 5"/></g>
</svg>"#;

fn drawing() -> Document {
    let mut editor = Editor::new(Document::default());
    let command = import_svg(&mut editor, DRAWING).unwrap();
    editor.apply(command).unwrap();
    let id = editor.document().objects[0].id;
    editor
        .apply(Command::Transform {
            ids: vec![id],
            by: Affine::rotate(0.1) * Affine::scale(1.0 / 3.0),
        })
        .unwrap();
    editor.document().clone()
}

#[test]
fn a_saved_project_opens_as_exactly_the_same_document() {
    let document = drawing();

    let text = project::save(&document);

    assert_eq!(project::load(&text).unwrap(), document);
}

#[test]
fn random_documents_come_back_to_the_last_bit_of_every_number() {
    let mut with_objects = 0;
    for seed in 1..=40 {
        let document = random_document(seed, 150);
        // A random sequence may remove every layer, and with it every object.
        if document.objects.is_empty() {
            continue;
        }
        with_objects += 1;

        let back =
            project::load(&project::save(&document)).unwrap_or_else(|e| panic!("seed {seed}: {e}"));

        assert_eq!(back, document, "seed {seed}");
    }
    assert!(
        with_objects >= 25,
        "only {with_objects} of 40 documents had objects"
    );
}

#[test]
fn an_empty_document_is_a_project_too() {
    assert_eq!(
        project::load(&project::save(&Document::default())).unwrap(),
        Document::default()
    );
}

#[test]
fn the_file_says_what_it_is_and_its_version_first() {
    let text = project::save(&drawing());

    assert!(
        text.starts_with("{\n  \"format\": \"vojeto-project\",\n  \"version\": 1,"),
        "{text}"
    );
    assert!(text.ends_with('\n'));
}

/// The text of a small project with one change in it.
fn with(change: impl Fn(&str) -> String) -> String {
    change(&project::save(&drawing()))
}

#[test]
fn a_file_of_a_newer_version_is_refused_with_a_message_that_says_so() {
    let error =
        project::load(&with(|t| t.replace("\"version\": 1,", "\"version\": 2,"))).unwrap_err();

    assert_eq!(error, ProjectError::NewerVersion(2));
    assert!(error.to_string().contains("newer"), "{error}");
}

#[test]
fn a_file_that_is_not_a_project_or_is_damaged_is_refused() {
    let cases: Vec<(String, &str)> = vec![
        ("{}".to_string(), "not a project"),
        ("not json".to_string(), "not a project"),
        (
            with(|t| t.replace("vojeto-project", "something-else")),
            "not a project",
        ),
        (
            with(|t| t.replace("\"version\": 1,", "\"version\": 0,")),
            "version",
        ),
        (with(|t| t.replace("\"name\"", "\"nmae\"")), "not a project"),
        (
            with(|t| t.replacen("\"layer\": ", "\"layer\": 999", 1)),
            "layer",
        ),
        (with(|t| t.replacen("\"#1f77b4\"", "\"red\"", 1)), "colour"),
        (with(|t| t.replacen("\"M", "\"Q", 1)), "path"),
    ];
    for (text, says) in cases {
        let error = project::load(&text).expect_err(&text);
        assert!(
            error.to_string().contains(says),
            "{error} should say {says:?}"
        );
    }
}

#[test]
fn a_file_with_an_id_twice_is_refused() {
    let document = drawing();
    let mut text = project::save(&document);
    let first = document.objects[0].id.0;
    let second = document.objects[1].id.0;
    text = text.replace(&format!("\"id\": {second},"), &format!("\"id\": {first},"));

    assert!(
        project::load(&text)
            .unwrap_err()
            .to_string()
            .contains("twice")
    );
}
