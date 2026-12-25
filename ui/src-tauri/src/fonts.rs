//! The fonts of this computer, and the curves of a text in one of them.

use doc::{BezPath, Text, TextAlign};
use fontdb::{Database, FaceInfo, ID, Stretch, Style};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::LazyLock;

struct Fonts {
    database: Database,
    /// By the name that the user sees.
    names: BTreeMap<String, ID>,
}

/// Looked for once, when a text is first made: there may be a thousand of them.
static FONTS: LazyLock<Fonts> = LazyLock::new(|| {
    let mut database = Database::new();
    database.load_system_fonts();
    #[cfg(test)]
    database.load_font_data(
        include_bytes!("../../../crates/text/tests/fonts/NotoSans-subset.ttf").to_vec(),
    );
    let mut names = BTreeMap::new();
    for face in database.faces() {
        if let Some(name) = name_of(face) {
            names.entry(name).or_insert(face.id);
        }
    }
    Fonts { database, names }
});

/// The family with the style, if it is not the common one: "Noto Sans Bold Italic".
fn name_of(face: &FaceInfo) -> Option<String> {
    let (family, _) = face.families.first()?;
    let mut name = family.clone();
    match face.stretch {
        Stretch::Normal => {}
        s if s < Stretch::Normal => name.push_str(" Condensed"),
        _ => name.push_str(" Expanded"),
    }
    match face.weight.0 {
        0..=149 => name.push_str(" Thin"),
        150..=249 => name.push_str(" Extra Light"),
        250..=349 => name.push_str(" Light"),
        350..=449 => {}
        450..=549 => name.push_str(" Medium"),
        550..=649 => name.push_str(" Semibold"),
        650..=749 => name.push_str(" Bold"),
        750..=849 => name.push_str(" Extra Bold"),
        _ => name.push_str(" Black"),
    }
    if face.style != Style::Normal {
        name.push_str(" Italic");
    }
    Some(name)
}

/// The text as the UI gives it and gets it.
#[derive(Deserialize)]
pub(crate) struct TextArgs {
    content: String,
    font: String,
    height: f64,
    spacing: f64,
    line_spacing: f64,
    align: AlignArg,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum AlignArg {
    Left,
    Center,
    Right,
}

impl From<TextArgs> for Text {
    fn from(args: TextArgs) -> Self {
        Text {
            content: args.content,
            font: args.font,
            height: args.height,
            spacing: args.spacing,
            line_spacing: args.line_spacing,
            align: match args.align {
                AlignArg::Left => TextAlign::Left,
                AlignArg::Center => TextAlign::Center,
                AlignArg::Right => TextAlign::Right,
            },
        }
    }
}

pub(crate) fn text_view(text: &Text) -> Value {
    json!({
        "content": text.content,
        "font": text.font,
        "height": text.height,
        "spacing": text.spacing,
        "line_spacing": text.line_spacing,
        "align": match text.align {
            TextAlign::Left => "left",
            TextAlign::Center => "center",
            TextAlign::Right => "right",
        },
    })
}

/// The curves of a text, or why there are none.
pub(crate) fn outlines(text: &Text) -> Result<text::Outlines, String> {
    let id = FONTS
        .names
        .get(&text.font)
        .ok_or_else(|| format!("the font {} is not on this computer", text.font))?;
    FONTS
        .database
        .with_face_data(*id, |data, index| text::outlines(text, data, index))
        .ok_or_else(|| format!("the font {} cannot be read", text.font))?
        .map_err(|e| e.to_string())
}

/// The commands `text.*`, which do not change the document.
pub fn dispatch(command: &str, args: Value) -> Result<Value, String> {
    match command {
        "text.fonts" => Ok(json!(FONTS.names.keys().collect::<Vec<_>>())),
        "text.outline" => {
            let args: TextArgs =
                serde_json::from_value(args).map_err(|e| format!("bad arguments: {e}"))?;
            let made = outlines(&args.into())?;
            let bounds = geom::bounds(&made.paths, doc::Affine::IDENTITY).unwrap_or_default();
            Ok(json!({
                "d": made.paths.iter().map(BezPath::to_svg).collect::<Vec<_>>().join(" "),
                "bounds": [bounds.x0, bounds.y0, bounds.x1, bounds.y1],
                "missing": made.missing,
            }))
        }
        other => Err(format!("unknown command {other}")),
    }
}
