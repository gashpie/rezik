//! The G-code of the sample image of `cam` (`crates/cam/tests/images/shades-12x8.png`), engraved
//! in shades of grey and dithered, as the laser gets it with a profile that changes nothing. A
//! change of the output fails the test; see `crates/cam/tests/regression.rs` for what to do then.

use doc::{Command, Cut, Document, Editor, Engrave, Kind, Shading};
use post::Profile;
use std::path::Path;
use testkit::Snapshots;

fn lines(shading: Shading) -> Vec<String> {
    let png = include_bytes!("../../cam/tests/images/shades-12x8.png");
    let mut editor = Editor::new(Document::default());
    let command = doc::import_image(&mut editor, png).unwrap();
    editor.apply(command).unwrap();
    let mut layer = editor.document().layers[0].clone();
    let kind = Kind::Engrave(Engrave {
        lines_per_mm: 10.0,
        shading,
        overscan: 1.0,
    });
    layer.cut = Cut {
        kerf: 0.0,
        inside: false,
        lead: 0.0,
        air: false,
        tabs: Default::default(),
        own: false,
        enabled: true,
        power_percent: 40.0,
        feed: 3000.0,
        passes: 1,
        kind,
    };
    editor.apply(Command::UpdateLayer(layer)).unwrap();
    let toolpath = cam::plan_document(editor.document()).unwrap();
    post::gcode(&toolpath, &Profile::default()).unwrap()
}

#[test]
fn the_sample_image_gives_the_gcode_that_is_expected() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/expected-raster");
    let mut snapshots = Snapshots::new();
    for (name, shading) in [("grey", Shading::Grey), ("dither", Shading::Dither)] {
        let text: String = lines(shading)
            .iter()
            .map(|line| format!("{line}\n"))
            .collect();
        snapshots.check(name, &dir.join(format!("shades-12x8.{name}.gcode")), &text);
    }
    snapshots.finish("UPDATE_SNAPSHOTS=1 cargo test -p post --test raster");
}

/// What every engraving must hold, whatever the image.
#[test]
fn the_laser_is_dark_outside_of_the_image_and_never_above_the_power_of_the_layer() {
    for shading in [Shading::Grey, Shading::Dither, Shading::Threshold] {
        let lines = lines(shading);
        // The head, from the moves, and the power that is on during each cut.
        let (mut x, mut power) = (0.0_f64, 0.0_f64);
        let mut burnt_outside = Vec::new();
        for line in &lines {
            let before = x;
            for word in line.split_whitespace() {
                if let Some(value) = word.strip_prefix('X') {
                    x = value.parse::<f64>().unwrap();
                } else if let Some(value) = word.strip_prefix('S') {
                    power = value.parse().unwrap();
                }
            }
            assert!(power <= 400.0, "{line}: 40 percent of 1000 is 400");
            // The image is 1.2 mm wide, from x = 0.
            let outside = before.min(x) < -1e-9 || before.max(x) > 1.2 + 1e-9;
            if line.starts_with("G1") && outside && power > 0.0 {
                burnt_outside.push(line.clone());
            }
        }
        assert!(burnt_outside.is_empty(), "{shading:?}: {burnt_outside:?}");
        assert!(
            lines.iter().any(|l| l.contains(" S") && !l.contains("S0")),
            "{shading:?} burns something"
        );
    }
}
