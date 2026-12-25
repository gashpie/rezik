//! What the document does with the geometry of its objects: importing an SVG, picking objects,
//! aligning and spreading them out.

use crate::command::{Command, Error};
use crate::editor::Editor;
use crate::model::{Cut, Document, Layer, Object, ObjectId};
use geom::align::{Align, Axis};
use geom::svg::{Curve, SvgError};
use kurbo::{Affine, Point, Rect, Vec2};

/// The colours of new layers, the same as the ones of the preview of the UI, in this order.
const PALETTE: [[u8; 3]; 5] = [
    [0x1f, 0x77, 0xb4],
    [0xd6, 0x27, 0x28],
    [0x2c, 0xa0, 0x2c],
    [0x94, 0x67, 0xbd],
    [0xff, 0x7f, 0x0e],
];

/// The colour of the layer at this place: the palette, and the same again after its end.
pub fn palette_colour(index: usize) -> [u8; 3] {
    PALETTE[index % PALETTE.len()]
}

/// The command that adds the drawing to the document, as one step of undo: one object for every
/// path element, a new layer for every layer that the document does not have by that name (off, so
/// that nothing is cut until the user switches it on), and the layers it has keep their settings.
pub fn import_svg(editor: &mut Editor, text: &str) -> Result<Command, SvgError> {
    Ok(import_curves(editor, geom::svg::import_curves(text)?))
}

/// As [`import_svg`], of the curves that were read already.
pub fn import_curves(editor: &mut Editor, curves: Vec<Curve>) -> Command {
    let document = editor.document().clone();
    let mut layers: Vec<Layer> = Vec::new();
    let mut objects = Vec::new();
    for curve in curves {
        let known = document
            .layers
            .iter()
            .chain(&layers)
            .find(|layer| layer.name == curve.layer);
        let layer = match known {
            Some(layer) => layer.id,
            None => {
                let id = editor.new_layer_id();
                let color = palette_colour(document.layers.len() + layers.len());
                layers.push(Layer {
                    plot: crate::model::Plot::default(),
                    mill: crate::model::Mill::default(),
                    id,
                    name: curve.layer.clone(),
                    color,
                    cut: Cut::default(),
                });
                id
            }
        };
        let index = document.objects.len() + objects.len();
        let object = Object {
            tabs: None,
            text: None,
            id: editor.new_object_id(),
            layer,
            paths: vec![curve.path],
            image: None,
            transform: Affine::IDENTITY,
        };
        objects.push((index, object));
    }
    let mut commands: Vec<Command> = layers
        .into_iter()
        .enumerate()
        .map(|(k, layer)| Command::InsertLayer(document.layers.len() + k, layer))
        .collect();
    commands.push(Command::Insert(objects));
    Command::Batch(commands)
}

/// The smallest rectangle around an object after its matrix: around its curves, or around the
/// corners of its image. `None` for an object with nothing in it.
pub fn object_bounds(object: &Object) -> Option<Rect> {
    match &object.image {
        Some(image) => {
            let frame = Rect::new(0.0, 0.0, image.width_mm, image.height_mm);
            Some(object.transform.transform_rect_bbox(frame))
        }
        None => geom::bounds(&object.paths, object.transform),
    }
}

fn bounds(object: &Object) -> Option<Rect> {
    object_bounds(object)
}

/// The point is on the image of the object, where its matrix puts it.
fn on_image(object: &Object, point: Point) -> bool {
    let Some(image) = &object.image else {
        return false;
    };
    if object.transform.determinant().abs() < 1e-12 {
        return false;
    }
    let local = object.transform.inverse() * point;
    (0.0..=image.width_mm).contains(&local.x) && (0.0..=image.height_mm).contains(&local.y)
}

/// The object on top (the last in the order) whose outline is near the point, or else the one on
/// top whose inside, or whose image, holds it. An outline comes first, so that a line under a large
/// closed shape or over an image can still be picked by a click on it.
pub fn pick(document: &Document, point: Point, tolerance: f64) -> Option<ObjectId> {
    let on_top = |hit: &dyn Fn(&Object) -> bool| {
        document.objects.iter().rev().find(|o| hit(o)).map(|o| o.id)
    };
    on_top(&|o| {
        o.paths
            .iter()
            .any(|path| geom::hit::on_outline(path, o.transform, point, tolerance))
    })
    .or_else(|| {
        on_top(&|o| {
            on_image(o, point)
                || o.paths
                    .iter()
                    .any(|path| geom::hit::inside(path, o.transform, point))
        })
    })
}

/// The objects that lie wholly inside the rectangle, in their order.
pub fn pick_inside(document: &Document, area: Rect) -> Vec<ObjectId> {
    document
        .objects
        .iter()
        .filter(|object| {
            bounds(object).is_some_and(|b| {
                b.x0 >= area.x0 && b.y0 >= area.y0 && b.x1 <= area.x1 && b.y1 <= area.y1
            })
        })
        .map(|object| object.id)
        .collect()
}

/// The objects and their bounds. An object with no curve has no bounds and is left out.
fn placed(document: &Document, ids: &[ObjectId]) -> Result<Vec<(ObjectId, Rect)>, Error> {
    let mut found = Vec::new();
    for &id in ids {
        let object = document.object(id).ok_or(Error::UnknownObject(id))?;
        if let Some(b) = bounds(object) {
            found.push((id, b));
        }
    }
    Ok(found)
}

fn moves(found: &[(ObjectId, Rect)], shifts: Vec<Vec2>) -> Command {
    Command::Batch(
        found
            .iter()
            .zip(shifts)
            .filter(|(_, shift)| *shift != Vec2::ZERO)
            .map(|((id, _), shift)| Command::Transform {
                ids: vec![*id],
                by: Affine::translate(shift),
            })
            .collect(),
    )
}

/// The command that aligns the objects to the edge or centre of all of them, as one step.
pub fn align(document: &Document, ids: &[ObjectId], how: Align) -> Result<Command, Error> {
    let found = placed(document, ids)?;
    let shifts = geom::align::offsets(&found.iter().map(|(_, b)| *b).collect::<Vec<_>>(), how);
    Ok(moves(&found, shifts))
}

/// The command that spreads the objects out with equal gaps, as one step.
pub fn distribute(document: &Document, ids: &[ObjectId], axis: Axis) -> Result<Command, Error> {
    let found = placed(document, ids)?;
    let shifts = geom::align::distribute(&found.iter().map(|(_, b)| *b).collect::<Vec<_>>(), axis);
    Ok(moves(&found, shifts))
}
