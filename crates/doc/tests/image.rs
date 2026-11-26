use doc::{
    Affine, Command, Cut, Document, Editor, Engrave, Kind, Point, import_image, import_svg,
    object_bounds, pick,
};

const GREY: &[u8] = include_bytes!("images/grey-4x2.png");
const RGBA: &[u8] = include_bytes!("images/rgba-3x1.png");
const JPEG: &[u8] = include_bytes!("images/ramp-16x8.jpg");

fn imported(bytes: &[u8]) -> Editor {
    let mut editor = Editor::new(Document::default());
    let command = import_image(&mut editor, bytes).unwrap();
    editor.apply(command).unwrap();
    editor
}

#[test]
fn a_grey_png_is_read_pixel_for_pixel_at_ten_pixels_per_millimetre() {
    let editor = imported(GREY);
    let object = &editor.document().objects[0];
    let image = object.image.as_ref().unwrap();

    assert_eq!((image.width, image.height), (4, 2));
    assert_eq!(&image.pixels[..], [0, 85, 170, 255, 255, 170, 85, 0]);
    assert_eq!((image.width_mm, image.height_mm), (0.4, 0.2));
    assert!(object.paths.is_empty());
    assert_eq!(object.transform, Affine::IDENTITY);
}

#[test]
fn colour_becomes_grey_and_what_is_transparent_becomes_white() {
    let editor = imported(RGBA);
    let pixels = &editor.document().objects[0].image.as_ref().unwrap().pixels;

    // Opaque red, wholly transparent black, half transparent black.
    assert!((53..=55).contains(&pixels[0]), "red is {}", pixels[0]);
    assert_eq!(pixels[1], 255, "nothing is burnt where there is nothing");
    assert!(
        (126..=128).contains(&pixels[2]),
        "half transparent black is {}",
        pixels[2]
    );
}

#[test]
fn a_jpeg_is_read_too() {
    let editor = imported(JPEG);
    let image = editor.document().objects[0].image.as_ref().unwrap();

    assert_eq!((image.width, image.height), (16, 8));
    // Black at the top and white at the bottom.
    let row = |r: usize| u32::from(image.pixels[r * 16 + 8]);
    assert!(row(0) < 40 && row(7) > 215, "{} {}", row(0), row(7));
    assert!((0..7).all(|r| row(r) <= row(r + 1) + 4));
}

#[test]
fn an_image_goes_on_a_layer_that_engraves_which_is_made_once_and_is_off() {
    let mut editor = imported(GREY);
    {
        let document = editor.document();
        assert_eq!(document.layers.len(), 1);
        assert_eq!(document.layers[0].name, "image");
        assert_eq!(
            document.layers[0].cut,
            Cut {
                kind: Kind::Engrave(Engrave::default()),
                ..Cut::default()
            }
        );
        assert!(!document.layers[0].cut.enabled);
        assert_eq!(document.objects[0].layer, document.layers[0].id);
    }
    let before = editor.document().clone();

    let command = import_image(&mut editor, RGBA).unwrap();
    editor.apply(command).unwrap();

    assert_eq!(
        editor.document().layers.len(),
        1,
        "the second image joins the layer that engraves"
    );
    assert_eq!(editor.document().objects.len(), 2);
    assert!(editor.undo());
    assert_eq!(editor.document(), &before, "an import is one step of undo");
}

#[test]
fn an_image_does_not_go_on_a_layer_that_cuts() {
    let mut editor = Editor::new(Document::default());
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10"><g id="image"><path d="M 0 0 H 5"/></g></svg>"#;
    let command = import_svg(&mut editor, svg).unwrap();
    editor.apply(command).unwrap();

    let command = import_image(&mut editor, GREY).unwrap();
    editor.apply(command).unwrap();

    let document = editor.document();
    assert_eq!(
        document.layers.len(),
        2,
        "the layer of the SVG cuts, whatever its name"
    );
    assert!(matches!(document.layers[1].cut.kind, Kind::Engrave(_)));
    assert_eq!(document.objects[1].layer, document.layers[1].id);
}

#[test]
fn what_is_not_an_image_is_an_error() {
    let mut editor = Editor::new(Document::default());

    assert!(import_image(&mut editor, b"not an image").is_err());
    assert!(
        import_image(&mut editor, &GREY[..40]).is_err(),
        "a file that is cut short"
    );
    assert!(import_image(&mut editor, &[]).is_err());
}

#[test]
fn an_image_that_claims_a_huge_size_is_refused_before_it_is_read() {
    // The header of a PNG of 60,000 by 60,000 pixels, with no data.
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    let header: [u8; 13] = [0, 0, 0xea, 0x60, 0, 0, 0xea, 0x60, 8, 0, 0, 0, 0];
    bytes.extend(13u32.to_be_bytes());
    bytes.extend(b"IHDR");
    bytes.extend(header);
    bytes.extend([0x2f, 0x6b, 0x5c, 0x8e]);
    let mut editor = Editor::new(Document::default());

    assert!(import_image(&mut editor, &bytes).is_err());
}

#[test]
fn an_image_has_bounds_and_is_picked_by_a_click_inside_it() {
    let mut editor = imported(GREY);
    let id = editor.document().objects[0].id;
    // 100 times larger and moved: 40 by 20 mm from (10, 5).
    let by = Affine::translate((10.0, 5.0)) * Affine::scale(100.0);
    editor
        .apply(Command::Transform { ids: vec![id], by })
        .unwrap();
    let document = editor.document();

    let bounds = object_bounds(&document.objects[0]).unwrap();
    assert!(
        (bounds.x0 - 10.0).abs() < 1e-9 && (bounds.y0 - 5.0).abs() < 1e-9,
        "{bounds:?}"
    );
    assert!(
        (bounds.x1 - 50.0).abs() < 1e-9 && (bounds.y1 - 25.0).abs() < 1e-9,
        "{bounds:?}"
    );
    assert_eq!(pick(document, Point::new(30.0, 15.0), 0.5), Some(id));
    assert_eq!(pick(document, Point::new(60.0, 15.0), 0.5), None);
    assert_eq!(
        doc::pick_inside(document, doc::Rect::new(0.0, 0.0, 60.0, 30.0)),
        [id]
    );
}

#[test]
fn a_turned_image_is_picked_only_where_it_is() {
    let mut editor = imported(GREY);
    let id = editor.document().objects[0].id;
    // 40 by 20 mm, turned by 45 degrees about the origin.
    let by = Affine::rotate(std::f64::consts::FRAC_PI_4) * Affine::scale(100.0);
    editor
        .apply(Command::Transform { ids: vec![id], by })
        .unwrap();

    // Inside the bounds, but in the corner that the turned image leaves empty.
    assert_eq!(pick(editor.document(), Point::new(-12.0, 2.0), 0.1), None);
    assert_eq!(
        pick(editor.document(), Point::new(10.0, 20.0), 0.1),
        Some(id)
    );
}
