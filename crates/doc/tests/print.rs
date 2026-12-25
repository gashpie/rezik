//! The file for a printer, read back as any other SVG.

use doc::{Affine, Document, Editor, Layer, LayerId, Object, ObjectId, import_svg, print_svg};

fn document() -> Document {
    let layer = |id: u64, plotted: bool| Layer {
        id: LayerId(id),
        name: format!("layer {id}"),
        color: [31, 119, 180],
        cut: Default::default(),
        plot: doc::Plot {
            enabled: plotted,
            ..Default::default()
        },
        mill: Default::default(),
    };
    let object = |id: u64, layer: u64| Object {
        id: ObjectId(id),
        layer: LayerId(layer),
        paths: vec![geom::shapes::rectangle(20.0, 10.0)],
        image: None,
        transform: Affine::translate((5.0, 5.0)),
        tabs: None,
        text: None,
    };
    Document {
        stock: Default::default(),
        layers: vec![layer(1, false), layer(2, true)],
        objects: vec![object(3, 1), object(4, 2)],
    }
}

#[test]
fn the_print_has_its_real_size_the_marks_and_not_the_cut() {
    let marks = [[-5.0, -5.0], [35.0, -5.0], [-5.0, 25.0], [35.0, 25.0]];
    let svg = print_svg(&document(), &marks, 2);
    assert!(
        svg.contains("width=\"52mm\" height=\"42mm\" viewBox=\"-11 -11 52 42\""),
        "{svg}"
    );
    assert!(svg.contains("<circle cx=\"-5\" cy=\"25\""), "{svg}");

    let mut editor = Editor::new(Document::default());
    let import = import_svg(&mut editor, &svg).unwrap();
    editor.apply(import).unwrap();
    let bounds: Vec<[f64; 4]> = editor
        .document()
        .objects
        .iter()
        .filter_map(doc::object_bounds)
        .map(|b| [b.x0, b.y0, b.x1, b.y1].map(|v| (v * 1000.0).round() / 1000.0))
        .collect();
    // From the corner of the sheet: the shape once, as the one that is cut is hidden, four marks and the circle.
    assert_eq!(bounds.len(), 6, "{bounds:?}");
    assert!(bounds.contains(&[16.0, 16.0, 36.0, 26.0]), "{bounds:?}");
    assert!(bounds.contains(&[2.0, 2.0, 10.0, 10.0]), "{bounds:?}");
    assert!(bounds.contains(&[42.0, 32.0, 50.0, 40.0]), "{bounds:?}");
}

#[test]
fn an_image_is_printed_as_it_is() {
    let mut document = document();
    let pixels: Vec<u8> = vec![0, 128, 255, 7, 8, 9];
    document.objects[0].paths.clear();
    document.objects[0].image = Some(doc::Image {
        width: 3,
        height: 2,
        pixels: pixels.clone().into(),
        width_mm: 3.0,
        height_mm: 2.0,
    });
    let svg = print_svg(
        &document,
        &[[0.0, 0.0], [30.0, 0.0], [0.0, 20.0], [30.0, 20.0]],
        0,
    );
    let data = svg.split("base64,").nth(1).unwrap();
    let png = doc::base64::decode(&data[..data.find('"').unwrap()]).unwrap();
    let mut editor = Editor::new(Document::default());
    let import = doc::import_image(&mut editor, &png).unwrap();
    editor.apply(import).unwrap();
    let image = editor.document().objects[0].image.as_ref().unwrap();
    assert_eq!(
        (image.width, image.height, &image.pixels[..]),
        (3, 2, &pixels[..])
    );
}
