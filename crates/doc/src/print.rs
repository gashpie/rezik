//! The drawing as a file for a printer (SVG), with marks around it that a plotter finds on the printed sheet.

use crate::geometry::object_bounds;
use crate::image::png;
use crate::model::{Document, Object};
use crate::{PathEl, base64};
use std::fmt::Write;

/// How far a mark reaches to each side, and how wide its lines are, in mm.
const ARM: f64 = 4.0;
const LINE: f64 = 0.2;
/// The circle around the mark that the plotter starts from.
const CIRCLE: f64 = 3.0;
/// The room around the marks, in mm.
const ROOM: f64 = 2.0;

fn colour([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// An object as it is printed: an image, its closed shapes filled, or its lines.
fn printed(object: &Object, colour: &str, filled: bool) -> String {
    let mut svg = String::new();
    if let Some(image) = &object.image {
        let [a, b, c, d, e, f] = object.transform.as_coeffs();
        let _ = writeln!(
            svg,
            r#"<image width="{}" height="{}" preserveAspectRatio="none" transform="matrix({a} {b} {c} {d} {e} {f})" href="data:image/png;base64,{}"/>"#,
            image.width_mm,
            image.height_mm,
            base64::encode(&png(image))
        );
    }
    let closed = |path: &&crate::BezPath| path.elements().last() == Some(&PathEl::ClosePath);
    let data = |paths: Vec<&crate::BezPath>| {
        let paths = paths.into_iter();
        paths
            .map(|path| (object.transform * path.clone()).to_svg())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let (shapes, lines): (Vec<_>, Vec<_>) =
        object.paths.iter().partition(|path| filled && closed(path));
    if !shapes.is_empty() {
        let _ = writeln!(
            svg,
            r#"<path fill="{colour}" fill-rule="evenodd" d="{}"/>"#,
            data(shapes)
        );
    }
    if !lines.is_empty() {
        let _ = writeln!(
            svg,
            r#"<path fill="none" stroke="{colour}" stroke-width="{LINE}" d="{}"/>"#,
            data(lines)
        );
    }
    svg
}

/// The sheet to print, in its real size. What the plotter does is not printed: it lies in the file as a hidden layer, so that
/// a picture can be fitted to it in another program. The mark `first` has a circle around it.
pub fn print_svg(document: &Document, marks: &[[f64; 2]; 4], first: usize) -> String {
    let mut area = marks.iter().fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |a, m| {
            [
                a[0].min(m[0]),
                a[1].min(m[1]),
                a[2].max(m[0]),
                a[3].max(m[1]),
            ]
        },
    );
    for bounds in document.objects.iter().filter_map(object_bounds) {
        area = [
            area[0].min(bounds.x0),
            area[1].min(bounds.y0),
            area[2].max(bounds.x1),
            area[3].max(bounds.y1),
        ];
    }
    let room = ARM + ROOM;
    let (x, y) = (area[0] - room, area[1] - room);
    let (width, height) = (
        area[2] - area[0] + 2.0 * room,
        area[3] - area[1] + 2.0 * room,
    );
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}mm\" height=\"{height}mm\" viewBox=\"{x} {y} {width} {height}\">\n"
    );
    let mut cut = String::new();
    for object in &document.objects {
        let Some(layer) = document.layer(object.layer) else {
            continue;
        };
        let colour = colour(layer.color);
        if layer.plot.enabled {
            cut += &printed(object, &colour, false);
        } else {
            svg += &printed(object, &colour, true);
        }
    }
    let _ = write!(svg, "<g id=\"cut\" style=\"display:none\">\n{cut}</g>\n");
    let _ = writeln!(
        svg,
        r##"<g id="marks" fill="none" stroke="#000000" stroke-width="{LINE}">"##
    );
    for [x, y] in marks {
        let _ = writeln!(
            svg,
            r#"<path d="M{} {y}H{}M{x} {}V{}"/>"#,
            x - ARM,
            x + ARM,
            y - ARM,
            y + ARM
        );
    }
    if let Some([x, y]) = marks.get(first) {
        let _ = writeln!(svg, r#"<circle cx="{x}" cy="{y}" r="{CIRCLE}"/>"#);
    }
    svg + "</g>\n</svg>\n"
}
