//! Nesting: lays the parts of a drawing out on a sheet or a roll so that little of it is wasted.
//!
//! [`parts`] finds what moves together, [`nest`] lays it out and [`command`] makes one change of the
//! document of it. The solver is `sparrow`; it gets simplified outlines, and every layout that it
//! returns is measured here with the real ones before it is used (see `docs/experiments/e5-nesting.md`).

mod outline;
mod solver;

use doc::{Axis, Command, Document, Editor, Object, ObjectId};
use kurbo::{Affine, Point, Rect, Vec2};
use outline::{Outline, Ring};
use std::fmt;
use std::sync::atomic::AtomicBool;

/// More pieces than this are refused: the solver would not get to improving the layout.
pub const MOST_PIECES: usize = 2000;
/// How far a part may reach into the free edge or over the end of a sheet, in mm. Without it a part
/// exactly as wide as the material would not fit, for the simplified outlines and the rounding.
const SLACK: f64 = 0.08;

/// How the parts may turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Not,
    /// By 180°, for a material with a grain.
    Half,
    /// By 90°.
    Quarter,
    Freely,
}

/// What makes one layout better than another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    /// The smallest rectangle around it, so that the rest of a sheet can be used.
    Area,
    /// The shortest one, for a roll that is cut off behind it.
    Length,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// The width of a roll or of a sheet, across the direction in which the layout grows, in mm.
    pub width: f64,
    /// The length of a sheet; a roll has none.
    pub length: Option<f64>,
    /// The axis of the drawing along which the layout grows: the one along which a roll is fed.
    pub along: Axis,
    /// Kept free along the edge of the material, in mm.
    pub edge: f64,
    /// Between two parts, in mm.
    pub gap: f64,
    /// How many times every part is made.
    pub pieces: usize,
    pub turn: Turn,
    pub goal: Goal,
    /// How long the solver looks for a better layout, in s.
    pub seconds: f64,
}

/// What moves together: objects, and the outline around them.
#[derive(Debug, Clone)]
pub struct Part {
    pub objects: Vec<ObjectId>,
    outline: Outline,
}

/// Where the pieces go.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// The place of a part in the list of parts, and the matrix that puts a piece of it into the
    /// layout. Every part is there as many times as it has pieces.
    pub places: Vec<(usize, Affine)>,
    /// How much of the length and of the width of the material is used, with the free edge on both sides, in mm.
    pub length: f64,
    pub width: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// A size, the gap or the time is not a number that can be used, and which one.
    BadSettings(&'static str),
    /// There is nothing to lay out.
    NoParts,
    TooManyPieces(usize),
    /// A part that does not fit across the material however it may turn.
    TooWide(Vec<ObjectId>),
    /// The parts need a longer sheet than there is, in mm.
    TooLong(f64),
    Cancelled,
    /// The solver failed, or its layout is not right.
    Solver(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::BadSettings(what) => write!(f, "{what} cannot be used"),
            Error::NoParts => write!(f, "there is nothing to lay out"),
            Error::TooManyPieces(count) => {
                write!(f, "{count} pieces are more than {MOST_PIECES}")
            }
            Error::TooWide(_) => write!(f, "a part is wider than the material"),
            Error::TooLong(length) => write!(
                f,
                "the parts do not fit: the sheet would have to be {length:.1} mm long"
            ),
            Error::Cancelled => write!(f, "the nesting was cancelled"),
            Error::Solver(why) => write!(f, "no layout was found: {why}"),
        }
    }
}

impl std::error::Error for Error {}

/// The objects with all that lies inside them, on any layer: the holes and the engraving of a part go with its outline.
///
/// What only crosses them is left out, and so is what is around them: it may be a frame of the whole drawing.
pub fn with_inside(document: &Document, ids: &[ObjectId]) -> Vec<ObjectId> {
    let (chosen, others): (Vec<_>, Vec<_>) = document
        .objects
        .iter()
        .partition(|object| ids.contains(&object.id));
    let outer: Vec<Vec<Ring>> = chosen.into_iter().map(outline::rings).collect();
    let inside = others.into_iter().filter(|object| {
        let rings = outline::rings(object);
        outer.iter().any(|outer| outline::inside(&rings, outer))
    });
    ids.iter()
        .copied()
        .chain(inside.map(|object| object.id))
        .collect()
}

/// The parts that the objects make, in the order of their first objects.
///
/// Objects belong together when one lies inside a closed shape of the other or crosses it, also
/// through a third one: a plate with its holes and its engraving. An object that only touches another
/// one is a part of its own. An image is a rectangle. With `together` all the objects make one part.
/// An object with nothing in it is left out.
pub fn parts(document: &Document, ids: &[ObjectId], together: bool) -> Vec<Part> {
    let objects: Vec<(ObjectId, Vec<Ring>)> = document
        .objects
        .iter()
        .filter(|object| ids.contains(&object.id))
        .map(|object| (object.id, outline::rings(object)))
        .filter(|(_, rings)| !rings.is_empty())
        .collect();
    // The group of an object is the lowest place of an object that it is joined with.
    let mut group: Vec<usize> = (0..objects.len()).collect();
    for a in 0..objects.len() {
        for b in 0..a {
            if group[a] != group[b] && (together || outline::joined(&objects[a].1, &objects[b].1)) {
                let (low, high) = (group[a].min(group[b]), group[a].max(group[b]));
                group
                    .iter_mut()
                    .filter(|g| **g == high)
                    .for_each(|g| *g = low);
            }
        }
    }
    let mut parts = Vec::new();
    for k in (0..objects.len()).filter(|&k| group[k] == k) {
        let own: Vec<usize> = (0..objects.len()).filter(|&j| group[j] == k).collect();
        let rings: Vec<&Ring> = own.iter().flat_map(|&j| &objects[j].1).collect();
        parts.push(Part {
            objects: own.iter().map(|&j| objects[j].0).collect(),
            outline: Outline::around(&rings),
        });
    }
    parts
}

/// Lays out `pieces` of every part. It takes about the time of the settings, and a little more to read the
/// shapes, which `cancelled` cannot stop: who does not want to wait leaves it to run in its thread.
pub fn nest(parts: &[Part], settings: &Settings, cancelled: &AtomicBool) -> Result<Layout, Error> {
    let bad = |ok: bool, what| {
        if ok {
            Ok(())
        } else {
            Err(Error::BadSettings(what))
        }
    };
    let size = |v: f64| v.is_finite() && v > 0.0;
    let room = settings.width - 2.0 * settings.edge;
    bad(size(settings.width), "the width of the material")?;
    bad(
        settings.length.is_none_or(size),
        "the length of the material",
    )?;
    bad(
        settings.edge.is_finite() && settings.edge >= 0.0 && room > 0.0,
        "the free edge",
    )?;
    bad(settings.gap.is_finite() && settings.gap >= 0.0, "the gap")?;
    bad(
        size(settings.seconds) && settings.seconds <= 3600.0,
        "the time",
    )?;
    bad(settings.pieces > 0, "the number of pieces")?;
    if parts.is_empty() {
        return Err(Error::NoParts);
    }
    let count = parts.len().saturating_mul(settings.pieces);
    if count > MOST_PIECES {
        return Err(Error::TooManyPieces(count));
    }
    if let Some(part) = parts
        .iter()
        .find(|part| part.outline.narrowest(settings) > room + SLACK)
    {
        return Err(Error::TooWide(part.objects.clone()));
    }
    let mut why = String::new();
    for layout in solver::solve(parts, settings, cancelled)? {
        match check(parts, settings, &layout) {
            Err(wrong) => why = wrong,
            Ok(())
                if settings
                    .length
                    .is_some_and(|most| layout.length > most + SLACK) =>
            {
                return Err(Error::TooLong(layout.length));
            }
            Ok(()) => return Ok(layout),
        }
    }
    Err(Error::Solver(why))
}

/// Measures a layout with the real outlines: all the pieces there, inside the material, the gap kept.
fn check(parts: &[Part], settings: &Settings, layout: &Layout) -> Result<(), String> {
    let mut pieces = vec![0; parts.len()];
    for (part, _) in &layout.places {
        pieces[*part] += 1;
    }
    if pieces.iter().any(|&count| count != settings.pieces) {
        return Err("a part is missing".to_string());
    }
    let (across, along) = (layout.width, layout.length);
    if across > settings.width + SLACK {
        return Err("the layout is wider than the material".to_string());
    }
    let size = match settings.along {
        Axis::Horizontal => (along, across),
        Axis::Vertical => (across, along),
    };
    let free = Rect::new(0.0, 0.0, size.0, size.1).inset(SLACK - settings.edge);
    let placed: Vec<Ring> = layout
        .places
        .iter()
        .map(|(part, matrix)| parts[*part].outline.real.moved(*matrix))
        .collect();
    for (k, a) in placed.iter().enumerate() {
        if !(free.contains_rect(a.bounds)) {
            return Err("a part is not on the material".to_string());
        }
        if placed[..k]
            .iter()
            .any(|b| !outline::apart(a, b, settings.gap))
        {
            return Err("two parts are too close".to_string());
        }
    }
    Ok(())
}

/// The change of the document that the layout is, as one step of undo: the first piece of a part is the part
/// itself, moved, and the others are copies of it, on the same layers. Also the ids of the copies.
pub fn command(editor: &mut Editor, parts: &[Part], layout: &Layout) -> (Command, Vec<ObjectId>) {
    let mut commands = Vec::new();
    let mut copies = Vec::new();
    let mut moved = vec![false; parts.len()];
    for (part, matrix) in &layout.places {
        let ids = &parts[*part].objects;
        if !std::mem::replace(&mut moved[*part], true) {
            commands.push(Command::Transform {
                ids: ids.clone(),
                by: *matrix,
            });
            continue;
        }
        for id in ids {
            let Some(object) = editor.document().object(*id).cloned() else {
                continue;
            };
            copies.push(Object {
                id: editor.new_object_id(),
                transform: *matrix * object.transform,
                ..object
            });
        }
    }
    let created = copies.iter().map(|object| object.id).collect();
    let end = editor.document().objects.len();
    commands.push(Command::Insert(
        copies
            .into_iter()
            .enumerate()
            .map(|(k, object)| (end + k, object))
            .collect(),
    ));
    (Command::Batch(commands), created)
}

/// The matrix that turns by `degrees` about the origin and then moves. Whole quarters are exact.
fn turned(degrees: f64, by: Vec2) -> Affine {
    let [sin, cos] = match (degrees / 90.0).rem_euclid(4.0) {
        0.0 => [0.0, 1.0],
        1.0 => [1.0, 0.0],
        2.0 => [0.0, -1.0],
        3.0 => [-1.0, 0.0],
        _ => degrees.to_radians().sin_cos().into(),
    };
    Affine::new([cos, sin, -sin, cos, by.x, by.y])
}

fn at(p: [f64; 2]) -> Point {
    Point::new(p[0], p[1])
}
