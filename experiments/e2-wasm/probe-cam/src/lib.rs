//! Experiment E2, CAM: do the nesting libraries (sparrow and jagua-rs) and the offset of a
//! tool path build for WebAssembly, and do they run there?
//!
//! The nesting is time-limited and its result depends on how far it gets, so only its
//! validity is compared. Numbers whose name starts with `info_` are shown, not compared.

use cavalier_contours::pline_closed;
use cavalier_contours::polyline::PlineSource;
use jagua_rs::io::import::Importer;
use jagua_rs::probs::spp::io::ext_repr::ExtSPInstance;
use rand::SeedableRng;
use rand::rngs::Xoshiro256PlusPlus;
use sparrow::config::DEFAULT_SPARROW_CONFIG;
use sparrow::optimizer::optimize;
use sparrow::util::listener::DummySolListener;
use sparrow::util::terminator::BasicTerminator;
use std::sync::OnceLock;
use std::time::Duration;
use toolpath::{Op, Point, Toolpath};

/// A tool path of the kind a laser or a mill cuts: the outline of a 10 mm square moved
/// 1 mm to the inside (the radius of the tool). It is a square of 8 mm.
fn compensated_outline() -> Vec<(f64, f64)> {
    let square = pline_closed![
        (0.0, 0.0, 0.0),
        (10.0, 0.0, 0.0),
        (10.0, 10.0, 0.0),
        (0.0, 10.0, 0.0)
    ];
    let offset = square.parallel_offset(1.0);
    assert_eq!(offset.len(), 1);
    (0..offset[0].vertex_count())
        .map(|i| (offset[0].at(i).x, offset[0].at(i).y))
        .collect()
}

/// cavalier_contours: the length of the outline moved inwards, 4 * 8.
pub fn offset_length() -> f64 {
    let square = pline_closed![
        (0.0, 0.0, 0.0),
        (10.0, 0.0, 0.0),
        (10.0, 10.0, 0.0),
        (0.0, 10.0, 0.0)
    ];
    square.parallel_offset(1.0)[0].path_length()
}

/// The outline as a toolpath of ours, saved and loaded again: the number of bytes.
pub fn outline_toolpath_bytes() -> f64 {
    let toolpath = Toolpath {
        ops: compensated_outline()
            .into_iter()
            .map(|(x, y)| Op::Feed {
                to: Point { x, y, z: 0.0 },
                power: 255,
                feed: 600.0,
            })
            .collect(),
    };
    let bytes = toolpath::to_bytes(&toolpath).expect("save");
    assert_eq!(toolpath::from_bytes(&bytes).expect("load"), toolpath);
    bytes.len() as f64
}

/// Seven parts for a strip 20 mm high: two squares of 10 mm, two bars of 20 x 5 mm, two
/// L shapes and a triangle. The area is 634 mm2, so the strip is at least 31.7 mm wide.
const INSTANCE: &str = r#"{
  "name": "probe",
  "strip_height": 20.0,
  "items": [
    {"id": 0, "demand": 2, "orientation": {"rotation": {"mode": "discrete", "angles": [0, 90]}},
     "shape": {"type": "simple_polygon", "data": [[0,0],[10,0],[10,10],[0,10],[0,0]]}},
    {"id": 1, "demand": 2, "orientation": {"rotation": {"mode": "discrete", "angles": [0, 90]}},
     "shape": {"type": "simple_polygon", "data": [[0,0],[20,0],[20,5],[0,5],[0,0]]}},
    {"id": 2, "demand": 2, "orientation": {"rotation": {"mode": "discrete", "angles": [0, 90, 180, 270]}},
     "shape": {"type": "simple_polygon", "data": [[0,0],[10,0],[10,5],[5,5],[5,10],[0,10],[0,0]]}},
    {"id": 3, "demand": 1, "orientation": {"rotation": {"mode": "discrete", "angles": [0, 90, 180, 270]}},
     "shape": {"type": "simple_polygon", "data": [[0,0],[14,0],[7,12],[0,0]]}}
  ]
}"#;

const PARTS: usize = 7;
const AREA: f64 = 634.0;
const STRIP_HEIGHT: f64 = 20.0;

/// sparrow on jagua-rs: nests the parts for a second or two on one thread. Returns the
/// number of parts placed and the width of the strip.
pub fn nest() -> (usize, f64) {
    let mut config = DEFAULT_SPARROW_CONFIG;
    config.expl_cfg.time_limit = Duration::from_secs(2);
    config.cmpr_cfg.time_limit = Duration::from_secs(1);
    config.expl_cfg.separator_config.n_workers = 1;
    config.cmpr_cfg.separator_config.n_workers = 1;

    let ext: ExtSPInstance = serde_json::from_str(INSTANCE).expect("instance");
    let importer = Importer::new(
        config.cde_config,
        config.poly_simpl_tolerance,
        config.narrow_concavity_cutoff_ratio,
    );
    let instance = jagua_rs::probs::spp::io::import_instance(&importer, &ext).expect("import");

    let rng = Xoshiro256PlusPlus::seed_from_u64(0);
    let mut terminator = BasicTerminator::new();
    let solution = optimize(
        instance,
        rng,
        &mut DummySolListener,
        &mut terminator,
        &config.expl_cfg,
        &config.cmpr_cfg,
        None,
    )
    .expect("nesting");
    (
        solution.layout_snapshot().placed_items().len(),
        solution.strip_width() as f64,
    )
}

/// Every number of this probe, with its name.
pub fn results() -> &'static [(&'static str, f64)] {
    static RESULTS: OnceLock<Vec<(&'static str, f64)>> = OnceLock::new();
    RESULTS.get_or_init(|| {
        let (placed, width) = nest();
        // Valid: every part is placed and the strip is not narrower than the area allows nor
        // wider than all the parts side by side.
        let valid = placed == PARTS && (AREA / STRIP_HEIGHT - 1e-3..=120.0).contains(&width);
        vec![
            ("offset_length", offset_length()),
            ("outline_bytes", outline_toolpath_bytes()),
            ("nest_valid", if valid { 1.0 } else { 0.0 }),
            ("info_nest_width", width),
        ]
    })
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn e2_count() -> i32 {
    results().len() as i32
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn e2_value(index: i32) -> f64 {
    results()[index as usize].1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tool_path_is_a_square_of_8_mm() {
        assert!((offset_length() - 32.0).abs() < 1e-9, "{}", offset_length());
        assert_eq!(compensated_outline().len(), 4);
    }

    #[test]
    fn the_outline_survives_the_toolpath_round_trip() {
        assert!(outline_toolpath_bytes() > 4.0 * 20.0);
    }

    #[test]
    fn nesting_places_every_part_in_a_strip_that_is_not_too_narrow() {
        let (placed, width) = nest();

        assert_eq!(placed, PARTS);
        assert!(width >= AREA / STRIP_HEIGHT - 1e-3, "{width}");
        assert!(width <= 120.0, "{width}");
    }
}
