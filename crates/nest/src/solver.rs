//! The outlines go to `sparrow` and its layout comes back.
//!
//! It lays shapes into a strip of a fixed height that grows along x. The free edge of the material and the
//! error of the simplified outlines are in the height of the strip and in the gap that it is given.

use crate::outline::TOLERANCE;
use crate::{Error, Layout, Part, Settings, Turn, turned};
use doc::Axis;
use jagua_rs::io::ext_repr::{
    ExtItem as Shape, ExtOrientation, ExtRotation, ExtSPolygon, ExtShape,
};
use jagua_rs::io::import::Importer;
use jagua_rs::probs::spp::io::ext_repr::{ExtItem, ExtSPInstance, ExtSPSolution};
use jagua_rs::probs::spp::io::{export, import_instance};
use kurbo::{Affine, Vec2};
use rand::SeedableRng;
use rand::rngs::Xoshiro256PlusPlus;
use sparrow::config::DEFAULT_SPARROW_CONFIG;
use sparrow::util::listener::DummySolListener;
use sparrow::util::terminator::Terminator;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Added to the gap for the rounding of the solver, in mm. It keeps a gap to 0.002 mm.
const ROUNDING: f64 = 0.01;
/// More threads than this do not make a better layout.
const THREADS: usize = 3;

/// Stops the solver at the end of its time or when the user does not want it any more.
struct Stop<'a> {
    at: Option<Instant>,
    cancelled: &'a AtomicBool,
}

impl Terminator for Stop<'_> {
    fn kill(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed) || self.at.is_some_and(|at| Instant::now() > at)
    }

    fn new_timeout(&mut self, timeout: Duration) {
        self.at = Some(Instant::now() + timeout);
    }

    fn timeout_at(&self) -> Option<Instant> {
        self.at
    }
}

/// A layout of all the pieces across `room` mm of the material, not checked yet.
pub fn solve(
    parts: &[Part],
    settings: &Settings,
    room: f64,
    cancelled: &AtomicBool,
) -> Result<Layout, Error> {
    let error = parts
        .iter()
        .map(|part| part.outline.error)
        .fold(0.0, f64::max);
    let gap = settings.gap + 2.0 * error + ROUNDING;
    // The strip keeps the gap also from its own edge, where it is not wanted. A part may reach a
    // little over the free edge there (see SLACK), but not by the whole error of a rough outline.
    let beyond = gap + 2.0 * ROUNDING - (error - TOLERANCE).max(0.0);
    // The layout grows along x here. For a drawing where it grows along y everything is turned back
    // by a quarter first and forth at the end.
    let (forth, back) = match settings.along {
        Axis::Horizontal => (Affine::IDENTITY, Affine::IDENTITY),
        Axis::Vertical => (turned(90.0, Vec2::ZERO), turned(-90.0, Vec2::ZERO)),
    };
    // Every shape around the origin, where the numbers of the solver are the most exact.
    let to_origin: Vec<Affine> = parts
        .iter()
        .map(|part| back * Affine::translate(-part.outline.real.bounds.center().to_vec2()))
        .collect();
    let items = parts
        .iter()
        .zip(&to_origin)
        .enumerate()
        .map(|(id, (part, matrix))| ExtItem {
            base: Shape {
                id: id as u64,
                orientation: ExtOrientation {
                    rotation: match settings.turn {
                        Turn::Not => ExtRotation::Discrete { angles: vec![0.0] },
                        Turn::Half => ExtRotation::Stepped { step: 180.0 },
                        Turn::Quarter => ExtRotation::Stepped { step: 90.0 },
                        Turn::Freely => ExtRotation::Continuous {},
                    },
                    reflection_axes: Vec::new(),
                },
                shape: ExtShape::SimplePolygon(ExtSPolygon(
                    part.outline
                        .simple
                        .iter()
                        .map(|p| *matrix * *p)
                        .map(|p| (p.x as f32, p.y as f32))
                        .collect(),
                )),
                min_quality: None,
            },
            demand: settings.pieces as u64,
        })
        .collect();
    let instance = ExtSPInstance {
        name: String::new(),
        min_item_separation: gap as f32,
        items,
        strip_height: (room + 2.0 * beyond) as f32,
    };
    // A failure inside the libraries is an answer to the user and not the end of the application.
    let solution = catch_unwind(AssertUnwindSafe(|| {
        run(&instance, settings.seconds, cancelled)
    }))
    .unwrap_or_else(|_| Err("the solver failed".to_string()));
    if cancelled.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    let solution = solution.map_err(Error::Solver)?;

    let shift = settings.edge - beyond;
    let places = solution
        .layout
        .placed_items
        .iter()
        .map(|item| {
            let part = item.item_id as usize;
            let mut degrees = f64::from(item.transformation.rotation);
            if settings.turn != Turn::Freely {
                degrees = (degrees / 90.0).round() * 90.0;
            }
            let (x, y) = item.transformation.translation;
            let to = Vec2::new(f64::from(x) + shift, f64::from(y) + shift);
            (part, turned(degrees, to) * to_origin[part])
        })
        .collect::<Vec<_>>();
    // Turned forth, the layout lies left of the origin by the width of the material.
    let forth = match settings.along {
        Axis::Horizontal => forth,
        Axis::Vertical => Affine::translate((settings.width, 0.0)) * forth,
    };
    Ok(Layout {
        places: places
            .into_iter()
            .map(|(part, matrix)| (part, forth * matrix))
            .collect(),
        length: f64::from(solution.strip_width) + 2.0 * shift,
    })
}

fn run(
    instance: &ExtSPInstance,
    seconds: f64,
    cancelled: &AtomicBool,
) -> Result<ExtSPSolution, String> {
    let mut config = DEFAULT_SPARROW_CONFIG;
    config.expl_cfg.separator_config.n_workers = THREADS;
    config.cmpr_cfg.separator_config.n_workers = THREADS;
    // Shared as the program of its authors does it: finding a layout, and pressing it together.
    config.expl_cfg.time_limit = Duration::from_secs_f64(seconds * 0.8);
    config.cmpr_cfg.time_limit = Duration::from_secs_f64(seconds * 0.2);
    let importer = Importer::new(
        config.cde_config,
        config.poly_simpl_tolerance,
        config.narrow_concavity_cutoff_ratio,
    );
    let start = Instant::now();
    let read = import_instance(&importer, instance).map_err(|e| format!("{e:#}"))?;
    if cancelled.load(Ordering::Relaxed) {
        return Err(String::new());
    }
    let solution = sparrow::optimizer::optimize(
        read,
        // The same drawing gives the same layout, as far as the time allows.
        Xoshiro256PlusPlus::seed_from_u64(1),
        &mut DummySolListener,
        &mut Stop {
            at: None,
            cancelled,
        },
        &config.expl_cfg,
        &config.cmpr_cfg,
        None,
    )
    .map_err(|e| format!("{e:#}"))?;
    Ok(export(&solution, start))
}
