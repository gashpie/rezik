//! Experiment E2, import: do the libraries that read SVG and DXF files and shape text build
//! for WebAssembly? The import runs in the client, so in the browser it has to.
//! Only the build and a small run are checked here.

use std::sync::OnceLock;

/// The paths in a group of the tree of usvg, however deep.
fn paths_in(group: &usvg::Group) -> usize {
    group
        .children()
        .iter()
        .map(|node| match node {
            usvg::Node::Group(inner) => paths_in(inner),
            usvg::Node::Path(_) => 1,
            _ => 0,
        })
        .sum()
}

/// usvg: reads an SVG and counts the paths of its tree (a path and a rectangle).
pub fn svg_nodes() -> f64 {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="10mm" viewBox="0 0 20 10">
        <path d="M 0 0 L 10 0 L 10 10 Z" fill="none" stroke="black"/>
        <rect x="12" y="2" width="6" height="6"/></svg>"#;
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).expect("svg");
    paths_in(tree.root()) as f64
}

/// dxf: writes a drawing with one line and reads it back; the number of entities.
pub fn dxf_entities() -> f64 {
    let mut drawing = dxf::Drawing::new();
    let line = dxf::entities::Line::new(
        dxf::Point::new(0.0, 0.0, 0.0),
        dxf::Point::new(10.0, 5.0, 0.0),
    );
    drawing.add_entity(dxf::entities::Entity::new(dxf::entities::EntityType::Line(
        line,
    )));
    let mut bytes = Vec::new();
    drawing.save(&mut bytes).expect("save");
    let loaded = dxf::Drawing::load(&mut std::io::Cursor::new(bytes)).expect("load");
    loaded.entities().count() as f64
}

/// rustybuzz shapes text with a font, and there is none in the probe, so only its buffer is
/// used: it takes three characters. That makes it part of the build and of a small run.
pub fn shaper_buffer_len() -> f64 {
    let mut buffer = rustybuzz::UnicodeBuffer::new();
    buffer.push_str("abc");
    buffer.len() as f64
}

pub fn results() -> &'static [(&'static str, f64)] {
    static RESULTS: OnceLock<Vec<(&'static str, f64)>> = OnceLock::new();
    RESULTS.get_or_init(|| {
        vec![
            ("svg_nodes", svg_nodes()),
            ("dxf_entities", dxf_entities()),
            ("shaper_buffer_len", shaper_buffer_len()),
        ]
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn e2_count() -> i32 {
    results().len() as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn e2_value(index: i32) -> f64 {
    results()[index as usize].1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_has_a_path_and_a_rectangle() {
        assert_eq!(svg_nodes(), 2.0);
    }

    #[test]
    fn dxf_keeps_its_line() {
        assert_eq!(dxf_entities(), 1.0);
    }
}
