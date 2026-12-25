//! The curves of a text in a font.
//!
//! The first line stands on y = 0, and y goes down, as in a document. x = 0 is where the lines are
//! aligned to: their beginning, their middle or their end, so a text that is changed stays in its place.

mod join;

use doc::{Affine, BezPath, Point, Text, TextAlign};
use std::fmt;
use ttf_parser::{Face, GlyphId, OutlineBuilder};

/// More than anybody cuts, so that a file pasted by mistake does not stop the application.
const MOST_LETTERS: usize = 5000;

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    NotAFont,
    /// The height, the spacing or the distance of the lines.
    BadSize,
    TooLong,
    /// Only spaces, or only letters that the font does not have, which are given.
    Nothing(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotAFont => write!(f, "the font cannot be read"),
            Error::BadSize => write!(f, "the size of the text is not valid"),
            Error::TooLong => write!(f, "the text has more than {MOST_LETTERS} letters"),
            Error::Nothing(missing) if missing.is_empty() => write!(f, "the text is empty"),
            Error::Nothing(missing) => write!(f, "the font has no letters {missing}"),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone, PartialEq)]
pub struct Outlines {
    /// One for every separate piece, with its holes.
    pub paths: Vec<BezPath>,
    /// The letters that the font does not have, each once. They are left out.
    pub missing: String,
}

/// Lays the text out in a font: the bytes of its file, and which of its fonts it is.
///
/// Letters are placed by their widths and the `kern` table.
// ponytail: no shaping (GPOS kerning, ligatures, right to left); a shaper such as rustybuzz if somebody needs it.
pub fn outlines(text: &Text, font: &[u8], index: u32) -> Result<Outlines, Error> {
    let face = Face::parse(font, index).map_err(|_| Error::NotAFont)?;
    let good = |value: f64, from: f64, to: f64| (from..=to).contains(&value);
    if !(good(text.height, 0.1, 10_000.0)
        && good(text.spacing, -100.0, 1000.0)
        && good(text.line_spacing, 10.0, 1000.0))
    {
        return Err(Error::BadSize);
    }
    if text.content.chars().count() > MOST_LETTERS {
        return Err(Error::TooLong);
    }
    let scale = text.height / capital_height(&face);
    let spacing = text.height * text.spacing / 100.0;
    let line = f64::from(face.height()) + f64::from(face.line_gap());
    let line = line * scale * text.line_spacing / 100.0;

    let mut missing = String::new();
    let mut letters = Vec::new();
    for (row, content) in text.content.lines().enumerate() {
        let mut placed = Vec::new();
        let (mut x, mut width) = (0.0, 0.0);
        let mut last = None;
        for letter in content.chars() {
            let letter = if letter.is_whitespace() { ' ' } else { letter };
            let Some(glyph) = face.glyph_index(letter) else {
                if letter == ' ' {
                    x += text.height / 2.0;
                } else if !missing.contains(letter) {
                    missing.push(letter);
                }
                last = None;
                continue;
            };
            if let Some(last) = last {
                x += f64::from(kerning(&face, last, glyph)) * scale;
            }
            last = Some(glyph);
            placed.push((glyph, x));
            x += f64::from(face.glyph_hor_advance(glyph).unwrap_or(0)) * scale;
            // The space behind the last letter is not a part of the line.
            width = x;
            x += spacing;
        }
        let start = match text.align {
            TextAlign::Left => 0.0,
            TextAlign::Center => -width / 2.0,
            TextAlign::Right => -width,
        };
        for (glyph, x) in placed {
            let place = Affine::translate((start + x, row as f64 * line))
                * Affine::scale_non_uniform(scale, -scale);
            let mut outline = Outline(BezPath::new());
            face.outline_glyph(glyph, &mut outline);
            letters.push(place * outline.0);
        }
    }
    let paths = join::joined(&letters);
    if paths.is_empty() {
        return Err(Error::Nothing(missing));
    }
    Ok(Outlines { paths, missing })
}

/// The height of a capital letter in the units of the font.
fn capital_height(face: &Face) -> f64 {
    let of_letter = || {
        let bounds = face.glyph_bounding_box(face.glyph_index('H')?)?;
        Some(bounds.y_max)
    };
    // A font of signs has no capitals: about what a common font has.
    of_letter()
        .or(face.capital_height())
        .filter(|&height| height > 0)
        .map_or(f64::from(face.units_per_em()) * 0.7, f64::from)
}

fn kerning(face: &Face, left: GlyphId, right: GlyphId) -> i16 {
    let Some(kern) = face.tables().kern else {
        return 0;
    };
    kern.subtables
        .into_iter()
        .filter(|table| table.horizontal && !table.variable && !table.has_cross_stream)
        .filter_map(|table| table.glyphs_kerning(left, right))
        .sum()
}

struct Outline(BezPath);

fn point(x: f32, y: f32) -> Point {
    Point::new(f64::from(x), f64::from(y))
}

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(point(x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(point(x, y));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.quad_to(point(x1, y1), point(x, y));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.curve_to(point(x1, y1), point(x2, y2), point(x, y));
    }

    fn close(&mut self) {
        self.0.close_path();
    }
}
