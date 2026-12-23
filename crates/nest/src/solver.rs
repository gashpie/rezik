//! The outlines go to `sparrow` and its layout comes back.
//!
//! It lays shapes into a strip of a fixed height and makes only its length along x small: across it the parts lie
//! anyhow. So strips of more widths are tried at the same time, and the best ones are pressed together once more
//! in the other direction. The free edge of the material and the error of the simplified outlines are in the
//! height of the strip and in the gap that it is given.

use crate::outline::TOLERANCE;
use crate::{Error, Goal, Layout, Part, SLACK, Settings, Turn, turned};
use doc::Axis;
use jagua_rs::io::ext_repr::{
    ExtItem as Shape, ExtOrientation, ExtRotation, ExtSPolygon, ExtShape,
};
use jagua_rs::io::import::Importer;
use jagua_rs::probs::spp::entities::SPInstance;
use jagua_rs::probs::spp::io::ext_repr::{ExtItem, ExtSPInstance, ExtSPSolution};
use jagua_rs::probs::spp::io::{export, import_instance};
use kurbo::{Affine, Rect, Vec2};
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
/// How many widths are tried for the smallest area, besides the whole material.
const WIDTHS: usize = 8;
/// The part of the time for the strips along the material. The rest is for the other direction.
const ALONG: f64 = 0.7;
/// How many of the best layouts are pressed together in the other direction.
const PRESSED: usize = 3;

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

/// Layouts of all the pieces, the best one first. They are not checked yet, and may be longer than a sheet.
pub fn solve(
    parts: &[Part],
    settings: &Settings,
    cancelled: &AtomicBool,
) -> Result<Vec<Layout>, Error> {
    let start = Instant::now();
    let strip = Strip::read(parts, settings, settings.along).map_err(Error::Solver)?;
    let reading = start.elapsed().as_secs_f64();
    let widths = widths(parts, settings);
    let mut found = strip.solve_all(&widths, settings.seconds * ALONG, cancelled);
    let mut layouts: Vec<Layout> = found.extract_if(.., |l| l.is_ok()).flatten().collect();
    if cancelled.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    if layouts.is_empty() {
        let why = found.into_iter().find_map(Result::err);
        return Err(Error::Solver(why.unwrap_or_default()));
    }
    sort(&mut layouts, settings);

    // The shapes are read once more for it, which is not worth it when that is the slow part.
    if reading < settings.seconds * (1.0 - ALONG) {
        let lengths: Vec<f64> = layouts
            .iter()
            .take(PRESSED)
            .map(|layout| layout.length - 2.0 * settings.edge)
            .collect();
        let other = match settings.along {
            Axis::Horizontal => Axis::Vertical,
            Axis::Vertical => Axis::Horizontal,
        };
        // Without a better layout the ones that are there stay.
        if let Ok(strip) = Strip::read(parts, settings, other) {
            let pressed = strip.solve_all(&lengths, settings.seconds * (1.0 - ALONG), cancelled);
            layouts.extend(
                pressed
                    .into_iter()
                    .flatten()
                    .filter(|layout| layout.width <= settings.width + SLACK),
            );
            sort(&mut layouts, settings);
        }
    }
    if cancelled.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    Ok(layouts)
}

/// The best layout first; those that are longer than the sheet come last.
fn sort(layouts: &mut [Layout], settings: &Settings) {
    let score = |layout: &Layout| {
        let too_long = settings
            .length
            .is_some_and(|most| layout.length > most + SLACK);
        // Each part takes the gap with it, or one long row would always win over more short ones.
        let [length, width] =
            [layout.length, layout.width].map(|v| v - 2.0 * settings.edge + settings.gap);
        let size = match settings.goal {
            _ if too_long => length,
            Goal::Length => length + 0.01 * width,
            // Of areas that are nearly the same the one that is nearer to a square.
            Goal::Area => length * width + 0.01 * (length + width).powi(2),
        };
        (too_long, size)
    };
    layouts.sort_by(|a, b| {
        let (a, b) = (score(a), score(b));
        a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
    });
}

/// The widths of the strips to try, without the free edge. The whole material is always one of them, so that what
/// fits on a sheet at all is found.
fn widths(parts: &[Part], settings: &Settings) -> Vec<f64> {
    let room = settings.width - 2.0 * settings.edge;
    let mut widths = vec![room];
    if settings.goal == Goal::Length {
        return widths;
    }
    let area = settings.pieces as f64
        * parts
            .iter()
            .map(|part| (part.outline.real.area().sqrt() + settings.gap).powi(2))
            .sum::<f64>();
    // The side of a square for all the parts with a usual waste.
    let side = area.sqrt() * 1.2;
    let least = parts
        .iter()
        .map(|part| part.outline.narrowest(settings))
        .chain(
            settings
                .length
                .map(|length| area / (length - 2.0 * settings.edge).max(1.0)),
        )
        .fold(side / 2.0, f64::max);
    let most = room.min(side * 2.0);
    if least < most {
        let step = (most / least).powf(1.0 / WIDTHS as f64);
        widths.extend((0..WIDTHS).map(|k| least * step.powi(k as i32)));
    }
    widths
}

/// The parts as the solver reads them, for strips that grow in one direction.
struct Strip<'a> {
    parts: &'a [Part],
    settings: &'a Settings,
    along: Axis,
    /// Puts each shape around the origin, where the numbers of the solver are the most exact.
    to_origin: Vec<Affine>,
    /// How far the strip reaches over the free edge on every side.
    beyond: f64,
    gap: f64,
    instance: SPInstance,
}

impl<'a> Strip<'a> {
    fn read(parts: &'a [Part], settings: &'a Settings, along: Axis) -> Result<Self, String> {
        let error = parts
            .iter()
            .map(|part| part.outline.error)
            .fold(0.0, f64::max);
        let gap = settings.gap + 2.0 * error + ROUNDING;
        // The strip keeps the gap also from its own edge, where it is not wanted. A part may reach a
        // little over the free edge there (see SLACK), but not by the whole error of a rough outline.
        let beyond = gap + 2.0 * ROUNDING - (error - TOLERANCE).max(0.0);
        // The layout grows along x here. For one that grows along y everything is turned back
        // by a quarter first and forth at the end.
        let back = match along {
            Axis::Horizontal => Affine::IDENTITY,
            Axis::Vertical => turned(-90.0, Vec2::ZERO),
        };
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
            // Every strip gets a height of its own later.
            strip_height: (settings.width + 2.0 * beyond) as f32,
        };
        let config = DEFAULT_SPARROW_CONFIG;
        let importer = Importer::new(
            config.cde_config,
            config.poly_simpl_tolerance,
            config.narrow_concavity_cutoff_ratio,
        );
        let instance =
            guarded(|| import_instance(&importer, &instance).map_err(|e| format!("{e:#}")))?;
        Ok(Strip {
            parts,
            settings,
            along,
            to_origin,
            beyond,
            gap,
            instance,
        })
    }

    /// Lays the parts out across each of the widths. It takes `seconds` for all, as many at a time as the
    /// computer can, and leaves it one thread for the rest of its work.
    fn solve_all(
        &self,
        rooms: &[f64],
        seconds: f64,
        cancelled: &AtomicBool,
    ) -> Vec<Result<Layout, String>> {
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        let at_once = (threads - 1).clamp(1, rooms.len());
        let seconds = seconds / rooms.len().div_ceil(at_once) as f64;
        let mut found = Vec::new();
        for (k, some) in rooms.chunks(at_once).enumerate() {
            std::thread::scope(|scope| {
                let work: Vec<_> = some
                    .iter()
                    .enumerate()
                    .map(|(j, &room)| {
                        // The first one matters the most: the whole material, or the best layout.
                        let workers = if k + j == 0 { THREADS } else { 1 };
                        scope.spawn(move || {
                            guarded(|| self.solve(room, seconds, workers, cancelled))
                        })
                    })
                    .collect();
                found.extend(work.into_iter().map(|work| {
                    work.join()
                        .unwrap_or_else(|_| Err("the solver failed".to_string()))
                }));
            });
        }
        found
    }

    fn solve(
        &self,
        room: f64,
        seconds: f64,
        workers: usize,
        cancelled: &AtomicBool,
    ) -> Result<Layout, String> {
        if cancelled.load(Ordering::Relaxed) {
            return Err(String::new());
        }
        let mut instance = self.instance.clone();
        let height = room + 2.0 * self.beyond;
        // As short as if nothing was wasted, as the import does it. The solver makes it longer first.
        let length = self.gap + f64::from(instance.item_area()) / (height - self.gap);
        instance.base_strip.fixed_height = height as f32;
        instance.base_strip.set_width(length as f32);

        let mut config = DEFAULT_SPARROW_CONFIG;
        config.expl_cfg.separator_config.n_workers = workers;
        config.cmpr_cfg.separator_config.n_workers = workers;
        // Shared as the program of its authors does it: finding a layout, and pressing it together.
        config.expl_cfg.time_limit = Duration::from_secs_f64(seconds * 0.8);
        config.cmpr_cfg.time_limit = Duration::from_secs_f64(seconds * 0.2);
        let solution = sparrow::optimizer::optimize(
            instance,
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
        Ok(self.layout(&export(&solution, Instant::now())))
    }

    /// The layout of the solver on the material: turned forth, and moved to the free edge on both sides.
    fn layout(&self, solution: &ExtSPSolution) -> Layout {
        let forth = match self.along {
            Axis::Horizontal => Affine::IDENTITY,
            Axis::Vertical => turned(90.0, Vec2::ZERO),
        };
        let mut places: Vec<(usize, Affine)> = solution
            .layout
            .placed_items
            .iter()
            .map(|item| {
                let part = item.item_id as usize;
                let mut degrees = f64::from(item.transformation.rotation);
                if self.settings.turn != Turn::Freely {
                    degrees = (degrees / 90.0).round() * 90.0;
                }
                let (x, y) = item.transformation.translation;
                let to = Vec2::new(f64::from(x), f64::from(y));
                (part, forth * turned(degrees, to) * self.to_origin[part])
            })
            .collect();
        let used = places
            .iter()
            .map(|(part, matrix)| self.parts[*part].outline.real.moved(*matrix).bounds)
            .reduce(|a: Rect, b| a.union(b))
            .unwrap_or_default();
        let edge = self.settings.edge;
        let to_edge = Affine::translate(Vec2::new(edge, edge) - used.origin().to_vec2());
        for (_, matrix) in &mut places {
            *matrix = to_edge * *matrix;
        }
        let size = (used.width() + 2.0 * edge, used.height() + 2.0 * edge);
        let (length, width) = match self.settings.along {
            Axis::Horizontal => size,
            Axis::Vertical => (size.1, size.0),
        };
        Layout {
            places,
            length,
            width,
        }
    }
}

/// A failure inside the libraries is an answer to the user and not the end of the application.
fn guarded<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| Err("the solver failed".to_string()))
}
