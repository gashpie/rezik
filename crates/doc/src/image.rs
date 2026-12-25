//! Reading an image file (PNG or JPEG) into the document.

use crate::command::Command;
use crate::editor::Editor;
use crate::geometry::palette_colour;
use crate::model::{Cut, Engrave, Image, Kind, Layer, Object};
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder, ImageReader, Limits};
use kurbo::Affine;
use std::fmt;
use std::io::Cursor;

/// A new image is this many pixels per millimetre, so that at the usual ten lines per millimetre
/// a pixel is a line. The user sets its size in the editor.
const PIXELS_PER_MM: f64 = 10.0;
/// No side of an image is longer than this, in pixels: at ten per millimetre it is two metres.
const LONGEST_SIDE: u32 = 20_000;

#[derive(Debug)]
pub struct ImageError(String);

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "cannot read the image: {}", self.0)
    }
}

impl std::error::Error for ImageError {}

/// The shades of grey of an image file: colour by its brightness, and what is transparent as
/// white, because nothing is burnt where there is nothing.
fn decode(bytes: &[u8]) -> Result<Image, ImageError> {
    let fail = |e: image::ImageError| ImageError(e.to_string());
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| ImageError(e.to_string()))?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(LONGEST_SIDE);
    limits.max_image_height = Some(LONGEST_SIDE);
    reader.limits(limits);
    let grey = reader.decode().map_err(fail)?.into_luma_alpha8();
    let (width, height) = grey.dimensions();
    let pixels: Vec<u8> = grey
        .pixels()
        .map(|pixel| {
            let [shade, alpha] = pixel.0.map(u32::from);
            ((shade * alpha + 255 * (255 - alpha) + 127) / 255) as u8
        })
        .collect();
    Ok(Image {
        width,
        height,
        pixels: pixels.into(),
        width_mm: f64::from(width) / PIXELS_PER_MM,
        height_mm: f64::from(height) / PIXELS_PER_MM,
    })
}

/// The image as a PNG file.
pub(crate) fn png(image: &Image) -> Vec<u8> {
    let mut bytes = Vec::new();
    PngEncoder::new(&mut bytes)
        .write_image(
            &image.pixels,
            image.width,
            image.height,
            ExtendedColorType::L8,
        )
        .expect("an image has as many pixels as its size says");
    bytes
}

/// The command that adds an image to the document, as one step of undo. It goes on the first
/// layer that engraves, or on a new layer `image` that does and is off, so that nothing is burnt
/// until the user switches it on.
pub fn import_image(editor: &mut Editor, bytes: &[u8]) -> Result<Command, ImageError> {
    let image = decode(bytes)?;
    let document = editor.document();
    let engraving = document
        .layers
        .iter()
        .find(|layer| matches!(layer.cut.kind, Kind::Engrave(_)))
        .map(|layer| layer.id);
    let (layers, objects) = (document.layers.len(), document.objects.len());
    let mut commands = Vec::new();
    let layer = match engraving {
        Some(id) => id,
        None => {
            let id = editor.new_layer_id();
            let cut = Cut {
                kind: Kind::Engrave(Engrave::default()),
                ..Cut::default()
            };
            let layer = Layer {
                plot: crate::model::Plot::default(),
                mill: crate::model::Mill::default(),
                id,
                name: "image".to_string(),
                color: palette_colour(layers),
                cut,
            };
            commands.push(Command::InsertLayer(layers, layer));
            id
        }
    };
    let object = Object {
        tabs: None,
        text: None,
        id: editor.new_object_id(),
        layer,
        paths: Vec::new(),
        image: Some(image),
        transform: Affine::IDENTITY,
    };
    commands.push(Command::Insert(vec![(objects, object)]));
    Ok(Command::Batch(commands))
}
