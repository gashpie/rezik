mod common;

use common::random_document;
use doc::project::{self, ProjectError};
use doc::{
    Affine, Command, Cut, Document, Editor, Engrave, Fill, Image, Kind, Layer, LayerId, Object,
    ObjectId, Shading, import_svg,
};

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
        text.starts_with("{\n  \"format\": \"rezik-project\",\n  \"version\": 6,"),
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
        project::load(&with(|t| t.replace("\"version\": 6,", "\"version\": 7,"))).unwrap_err();

    assert_eq!(error, ProjectError::NewerVersion(7));
    assert!(error.to_string().contains("newer"), "{error}");
}

#[test]
fn a_file_that_is_not_a_project_or_is_damaged_is_refused() {
    let cases: Vec<(String, &str)> = vec![
        ("{}".to_string(), "not a project"),
        ("not json".to_string(), "not a project"),
        (
            with(|t| t.replace("rezik-project", "something-else")),
            "not a project",
        ),
        (
            with(|t| t.replace("\"version\": 6,", "\"version\": 0,")),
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

/// A project as version 1 of the format wrote it, before images and kinds of layers.
const VERSION_1: &str = r##"{
  "format": "rezik-project",
  "version": 1,
  "layers": [
    { "id": 1, "name": "cut", "color": "#1f77b4",
      "cut": { "enabled": true, "power_percent": 80.0, "feed": 600.0, "passes": 2 } }
  ],
  "objects": [
    { "id": 2, "layer": 1, "transform": [1.0, 0.0, 0.0, 1.0, 5.0, 0.0], "paths": ["M0,0 L10,0 L10,10 Z"] }
  ]
}"##;

#[test]
fn a_project_of_version_1_still_opens_and_its_layers_cut() {
    let document = project::load(VERSION_1).unwrap();

    assert_eq!(document.layers[0].cut.kind, Kind::Cut);
    assert_eq!(document.layers[0].cut.passes, 2);
    assert_eq!(document.objects[0].image, None);
    assert_eq!(document.objects[0].paths.len(), 1);
    // Saved again, it is of the version of today.
    assert!(project::save(&document).contains("\"version\": 6,"));
}

#[test]
fn a_project_of_version_2_still_opens_and_its_layers_are_off_for_the_plotter() {
    // The sample `layers` of cam as the release 0.1 saved it.
    let old = include_str!("projects/version-2.rezik");
    assert!(old.contains("\"version\": 2,") && !old.contains("plot"));

    let document = project::load(old).unwrap();

    assert!(document.layers.len() >= 2);
    for layer in &document.layers {
        assert_eq!(layer.plot, doc::Plot::default());
        assert!(!layer.plot.enabled);
    }
    assert!(document.layers.iter().any(|layer| layer.cut.enabled));
}

#[test]
fn what_the_plotter_does_with_a_layer_is_saved_and_read_back() {
    let mut document = project::load(VERSION_1).unwrap();
    document.layers[0].plot = doc::Plot {
        own: false,
        enabled: true,
        tool: doc::Tool::Pen,
        passes: 3,
        fill: Some(doc::Fill {
            gap: 1.5,
            angle: 45.0,
            rings: false,
        }),
    };

    let text = project::save(&document);
    let read = project::load(&text).unwrap();

    assert_eq!(read, document);
    assert!(text.contains("\"tool\": \"pen\""), "{text}");
    // A knife with no fill is written without one.
    document.layers[0].plot = doc::Plot {
        enabled: true,
        ..doc::Plot::default()
    };
    let text = project::save(&document);
    assert!(
        text.contains("\"tool\": \"knife\"") && !text.contains("\"fill\""),
        "{text}"
    );
    assert_eq!(project::load(&text).unwrap(), document);
    // A tool that is not known is a mistake of the file.
    assert!(project::load(&text.replace("\"knife\"", "\"brush\"")).is_err());
}

#[test]
fn what_the_mill_does_with_a_layer_is_saved_and_read_back() {
    let mut document = project::load(VERSION_1).unwrap();
    // An older project is off for the mill.
    assert_eq!(document.layers[0].mill, doc::Mill::default());
    document.layers[0].mill = doc::Mill {
        own: true,
        through: true,
        dogbones: true,
        climb: true,
        ramp: 3.0,
        finish: 0.2,
        enabled: true,
        operation: doc::MillOperation::Pocket,
        tool: 3,
        cutting: Some(doc::Cutting {
            feed: 450.0,
            plunge: 90.0,
            rpm: 8000,
            pass_depth: 0.4,
        }),
        depth: 4.5,
        tabs: doc::Tabs {
            count: 4,
            width: 5.0,
            height: 1.5,
        },
    };

    let text = project::save(&document);

    assert_eq!(project::load(&text).unwrap(), document);
    assert!(text.contains("\"operation\": \"pocket\""), "{text}");
    assert!(project::load(&text.replace("\"pocket\"", "\"lathe\"")).is_err());
    document.layers[0].mill.operation = doc::MillOperation::VCarve;
    let text = project::save(&document);
    assert!(text.contains("\"operation\": \"vcarve\""), "{text}");
    assert_eq!(project::load(&text).unwrap(), document);
}

#[test]
fn a_project_of_version_4_still_opens_and_its_layers_cut_as_the_tool_does() {
    let mut document = project::load(VERSION_1).unwrap();
    document.layers[0].mill.enabled = true;
    let old = project::save(&document).replace("\"version\": 6,", "\"version\": 4,");
    assert!(old.contains("\"version\": 4,") && !old.contains("cutting"));

    assert_eq!(project::load(&old).unwrap(), document);
}

#[test]
fn the_materials_are_saved_and_read_back() {
    let mut document = project::load(VERSION_1).unwrap();
    assert_eq!(document.stock, doc::Stocks::default());
    document.stock.cut = doc::Stock {
        material: Some("Plywood".to_string()),
        thickness: 4.0,
    };
    assert_eq!(project::load(&project::save(&document)).unwrap(), document);
}

#[test]
fn values_of_an_older_project_are_its_own_unless_they_are_those_of_a_new_layer() {
    let own = |text: &str| {
        let layer = project::load(text).unwrap().layers.remove(0);
        (layer.cut.own, layer.plot.own, layer.mill.own)
    };
    assert_eq!(own(VERSION_1), (true, false, false));
    let new = VERSION_1
        .replace("80.0", "10.0")
        .replace("\"passes\": 2", "\"passes\": 1");
    assert_eq!(own(&new), (false, false, false));
}

#[test]
fn a_project_saved_under_the_old_name_of_the_program_still_opens() {
    let old = VERSION_1.replace("rezik-project", "vojeto-project");
    assert_ne!(old, VERSION_1);

    let document = project::load(&old).unwrap();

    assert_eq!(document.objects[0].paths.len(), 1);
    // Saved again, it has the name of today.
    assert!(project::save(&document).contains("\"format\": \"rezik-project\""));
    // Any other name is still not a project.
    assert!(project::load(&VERSION_1.replace("rezik-project", "other-project")).is_err());
}

fn with_image() -> Document {
    let mut document = drawing();
    let id = LayerId(900);
    let engrave = Engrave {
        lines_per_mm: 8.0,
        shading: Shading::Grey,
        overscan: 1.5,
    };
    let cut = Cut {
        kerf: 0.15,
        inside: true,
        lead: 1.5,
        air: true,
        tabs: Default::default(),
        own: false,
        enabled: true,
        power_percent: 30.0,
        feed: 3000.0,
        passes: 1,
        kind: Kind::Engrave(engrave),
    };
    document.layers.push(Layer {
        plot: doc::Plot::default(),
        mill: doc::Mill::default(),
        id,
        name: "photo".to_string(),
        color: [1, 2, 3],
        cut,
    });
    let pixels: Vec<u8> = (0..=255).chain(0..44).collect();
    document.objects.push(Object {
        tabs: None,
        text: Some(doc::Text {
            content: "Dĺžka\n30 mm".to_string(),
            font: "Noto Sans Bold".to_string(),
            height: 7.1,
            spacing: -2.5,
            line_spacing: 90.0,
            align: doc::TextAlign::Center,
        }),
        id: ObjectId(901),
        layer: id,
        paths: Vec::new(),
        image: Some(Image {
            width: 30,
            height: 10,
            pixels: pixels.into(),
            width_mm: 3.0,
            height_mm: 1.0,
        }),
        transform: Affine::translate((7.0, 1.0 / 3.0)),
    });
    document
}

#[test]
fn an_image_and_the_way_its_layer_engraves_come_back_exactly() {
    let document = with_image();

    let text = project::save(&document);

    assert_eq!(project::load(&text).unwrap(), document);
    assert!(text.contains("\"type\": \"engrave\""), "{text}");
    assert!(text.contains("\"shading\": \"grey\""), "{text}");
}

#[test]
fn tabs_placed_by_hand_are_saved_and_an_object_without_them_says_nothing() {
    let mut document = drawing();
    assert!(!project::save(&document).contains("\"tabs\": ["));
    document.objects[0].tabs = Some(vec![doc::Point::new(1.25, -3.0)]);
    document.objects[1].tabs = Some(Vec::new());

    assert_eq!(project::load(&project::save(&document)).unwrap(), document);
}

#[test]
fn a_layer_that_fills_comes_back_exactly() {
    let mut document = drawing();
    document.layers[0].cut.kind = Kind::Fill(Fill {
        gap: 0.15,
        angle: 45.0,
        rings: true,
    });

    let text = project::save(&document);

    assert_eq!(project::load(&text).unwrap(), document);
    assert!(text.contains("\"type\": \"fill\""), "{text}");
    assert_eq!(
        Fill::default(),
        Fill {
            rings: false,
            gap: 0.1,
            angle: 0.0
        }
    );
}

#[test]
fn an_image_that_is_damaged_is_refused() {
    let text = project::save(&with_image());
    let cases = [
        text.replace("\"width\": 30", "\"width\": 31"),
        text.replacen("\"pixels\": \"AAEC", "\"pixels\": \"!AEC", 1),
        text.replace("\"shading\": \"grey\"", "\"shading\": \"sepia\""),
    ];
    for bad in cases {
        assert_ne!(bad, text, "the test did not change the text");
        let error = project::load(&bad).unwrap_err().to_string();
        assert!(
            error.contains("image") || error.contains("not a project"),
            "{error}"
        );
    }
}
