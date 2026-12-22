//! E5: nesting with sparrow. Every layout is measured by code that shares nothing with the solver.
use std::f64::consts::TAU;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use jagua_rs::io::ext_repr::{ExtItem as Base, ExtOrientation, ExtRotation, ExtSPolygon, ExtShape};
use jagua_rs::io::import::Importer;
use jagua_rs::probs::spp::io::ext_repr::{ExtItem, ExtSPInstance};
use rand::SeedableRng;
use rand::rngs::Xoshiro256PlusPlus;
use sparrow::config::DEFAULT_SPARROW_CONFIG;
use sparrow::util::listener::DummySolListener;
use sparrow::util::terminator::Terminator;

type Shape = Vec<[f64; 2]>;

/// The width of the material, in mm.
const STRIP: f64 = 300.0;

#[derive(Clone)]
struct Job {
    parts: Vec<Shape>,
    gap: f64,
    seconds: f64,
    workers: usize,
    turn: ExtRotation,
    cancel_after: Option<f64>,
}

struct Layout {
    length: f64,
    /// The time before the solver starts, and the whole time.
    import: f64,
    took: f64,
    placed: Vec<Shape>,
}

/// Stops at the end of a phase, or at once when the flag is set.
struct Stop {
    at: Option<Instant>,
    cancelled: Arc<AtomicBool>,
}

impl Terminator for Stop {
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

/// The points of a line that is nowhere further than `tolerance` from this one (Douglas and Peucker), without the last.
fn simpler(line: &[[f64; 2]], tolerance: f64, out: &mut Shape) {
    let (first, last) = (line[0], line[line.len() - 1]);
    let far = (1..line.len() - 1)
        .map(|k| (k, to_side(line[k], first, last)))
        .max_by(|a, b| a.1.total_cmp(&b.1));
    match far {
        Some((k, distance)) if distance > tolerance => {
            simpler(&line[..=k], tolerance, out);
            simpler(&line[k..], tolerance, out);
        }
        _ => out.push(first),
    }
}

/// What the solver gets for a part: at most 200 points, and how far they are from the part. The time to
/// read a shape grows with its points. A part without area becomes a narrow rectangle around it.
fn outline(part: &Shape) -> (Shape, f64) {
    let mut tolerance = 0.05;
    loop {
        // Cut at the point furthest from the first, so that neither half is closed.
        let far = (0..part.len())
            .max_by(|&a, &b| {
                let to = |k: usize| (part[k][0] - part[0][0]).hypot(part[k][1] - part[0][1]);
                to(a).total_cmp(&to(b))
            })
            .unwrap();
        let mut out = Vec::new();
        if far > 0 {
            simpler(&part[..=far], tolerance, &mut out);
            let back: Shape = part[far..].iter().chain(&part[..1]).copied().collect();
            simpler(&back, tolerance, &mut out);
        }
        if out.len() < 3 || area(&out) < 0.01 {
            let b = bounds(part);
            return (
                vec![
                    [b[0] - 0.1, b[1] - 0.1],
                    [b[2] + 0.1, b[1] - 0.1],
                    [b[2] + 0.1, b[3] + 0.1],
                    [b[0] - 0.1, b[3] + 0.1],
                ],
                0.0,
            );
        }
        if out.len() <= 200 {
            return (out, tolerance);
        }
        tolerance *= 2.0;
    }
}

fn nest(job: &Job) -> Result<Layout, String> {
    let mut config = DEFAULT_SPARROW_CONFIG;
    config.expl_cfg.time_limit = Duration::from_secs_f64(job.seconds * 0.8);
    config.cmpr_cfg.time_limit = Duration::from_secs_f64(job.seconds * 0.2);
    config.expl_cfg.separator_config.n_workers = job.workers;
    config.cmpr_cfg.separator_config.n_workers = job.workers;
    let start = Instant::now();
    let outlines: Vec<_> = job.parts.iter().map(outline).collect();
    // Twice the error of the outlines, and a hundredth of a millimetre for the numbers of the solver.
    let gap = job.gap + 0.01 + 2.0 * outlines.iter().map(|o| o.1).fold(0.0, f64::max);
    let items = outlines
        .iter()
        .map(|(part, _)| part)
        .enumerate()
        .map(|(id, part)| ExtItem {
            base: Base {
                id: id as u64,
                orientation: ExtOrientation {
                    rotation: job.turn.clone(),
                    reflection_axes: vec![],
                },
                shape: ExtShape::SimplePolygon(ExtSPolygon(
                    part.iter().map(|p| (p[0] as f32, p[1] as f32)).collect(),
                )),
                min_quality: None,
            },
            demand: 1,
        })
        .collect();
    let instance = ExtSPInstance {
        name: "e5".into(),
        min_item_separation: gap as f32,
        items,
        strip_height: STRIP as f32,
    };
    let importer = Importer::new(
        config.cde_config,
        config.poly_simpl_tolerance,
        config.narrow_concavity_cutoff_ratio,
    );
    let instance = jagua_rs::probs::spp::io::import_instance(&importer, &instance)
        .map_err(|e| format!("import: {e:#}"))?;
    let import = start.elapsed().as_secs_f64();
    let cancelled = Arc::new(AtomicBool::new(false));
    if let Some(after) = job.cancel_after {
        let flag = cancelled.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_secs_f64(after));
            flag.store(true, Ordering::Relaxed);
        });
    }
    let solution = sparrow::optimizer::optimize(
        instance,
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
    .map_err(|e| format!("optimize: {e:#}"))?;
    let took = start.elapsed().as_secs_f64();
    let out = jagua_rs::probs::spp::io::export(&solution, start);
    let mut seen = vec![false; job.parts.len()];
    let placed = out
        .layout
        .placed_items
        .iter()
        .map(|item| {
            let id = item.item_id as usize;
            assert!(
                !std::mem::replace(&mut seen[id], true),
                "a part is there twice"
            );
            let (sin, cos) = f64::from(item.transformation.rotation)
                .to_radians()
                .sin_cos();
            let (x, y) = item.transformation.translation;
            job.parts[id]
                .iter()
                .map(|p| {
                    [
                        p[0] * cos - p[1] * sin + f64::from(x),
                        p[0] * sin + p[1] * cos + f64::from(y),
                    ]
                })
                .collect()
        })
        .collect();
    assert!(seen.iter().all(|&s| s), "a part is missing");
    Ok(Layout {
        length: f64::from(out.strip_width),
        import,
        took,
        placed,
    })
}

fn sides(shape: &Shape) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
    (0..shape.len()).map(|k| (shape[k], shape[(k + 1) % shape.len()]))
}

fn cross(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

fn to_side(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = d[0] * d[0] + d[1] * d[1];
    let t = if len > 0.0 {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / len).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - t * d[0]).hypot(p[1] - a[1] - t * d[1])
}

fn inside(p: [f64; 2], shape: &Shape) -> bool {
    sides(shape)
        .filter(|(a, b)| {
            (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        })
        .count()
        % 2
        == 1
}

fn bounds(shape: &Shape) -> [f64; 4] {
    shape
        .iter()
        .fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| {
            [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ]
        })
}

/// The distance of two shapes, 0 when they overlap; only as far as `enough`.
fn distance(a: &Shape, b: &Shape, enough: f64) -> f64 {
    let (p, q) = (bounds(a), bounds(b));
    if p[0] - q[2] > enough || q[0] - p[2] > enough || p[1] - q[3] > enough || q[1] - p[3] > enough
    {
        return enough;
    }
    if inside(a[0], b) || inside(b[0], a) {
        return 0.0;
    }
    let mut least = enough;
    for (a0, a1) in sides(a) {
        for (b0, b1) in sides(b) {
            if cross(a0, a1, b0) * cross(a0, a1, b1) < 0.0
                && cross(b0, b1, a0) * cross(b0, b1, a1) < 0.0
            {
                return 0.0;
            }
            least = least.min(to_side(a0, b0, b1)).min(to_side(b0, a0, a1));
        }
    }
    least
}

/// The least distance between two parts, and of a part from the edge of the material (below zero is outside).
fn measure(layout: &Layout, gap: f64) -> (f64, f64) {
    let mut between = gap + 1.0;
    let mut edge = f64::MAX;
    for (k, a) in layout.placed.iter().enumerate() {
        let b = bounds(a);
        edge = edge
            .min(b[0])
            .min(b[1])
            .min(layout.length - b[2])
            .min(STRIP - b[3]);
        for other in &layout.placed[k + 1..] {
            between = between.min(distance(a, other, gap + 1.0));
        }
    }
    (between, edge)
}

fn area(shape: &Shape) -> f64 {
    sides(shape)
        .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
        .sum::<f64>()
        .abs()
        / 2.0
}

fn ring(count: usize, radius: impl Fn(usize) -> f64) -> Shape {
    (0..count)
        .map(|k| {
            let (sin, cos) = (TAU * k as f64 / count as f64).sin_cos();
            [radius(k) * cos, radius(k) * sin]
        })
        .collect()
}

fn rectangle(w: f64, h: f64) -> Shape {
    vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]
}

/// Parts of a workshop: discs, stars, gears, plates, brackets and hooks of 10 to 70 mm.
fn workshop(count: usize) -> Vec<Shape> {
    (0..count)
        .map(|k| {
            let s = 10.0 + (k * 37 % 61) as f64;
            match k % 6 {
                0 => ring(72, |_| s / 2.0),
                1 => ring(10, |k| if k % 2 == 0 { s / 2.0 } else { s / 5.0 }),
                2 => ring(96, |k| if k / 3 % 2 == 0 { s / 2.0 } else { s / 2.4 }),
                3 => rectangle(s, s * 0.6),
                4 => vec![
                    [0.0, 0.0],
                    [s, 0.0],
                    [s, s / 4.0],
                    [s / 4.0, s / 4.0],
                    [s / 4.0, s],
                    [0.0, s],
                ],
                _ => vec![
                    [0.0, 0.0],
                    [s, 0.0],
                    [s, s * 0.8],
                    [s * 0.7, s * 0.8],
                    [s * 0.7, s * 0.3],
                    [s * 0.3, s * 0.3],
                    [s * 0.3, s * 0.8],
                    [0.0, s * 0.8],
                ],
            }
        })
        .collect()
}

fn job(parts: Vec<Shape>) -> Job {
    Job {
        parts,
        gap: 2.0,
        seconds: 10.0,
        workers: 3,
        turn: ExtRotation::Stepped { step: 90.0 },
        cancel_after: None,
    }
}

/// Runs a job, and says what came of it. A job that does not end in time is left behind.
fn report(name: &str, job: Job) -> String {
    let (send, receive) = mpsc::channel();
    let limit = Duration::from_secs_f64(job.seconds + 20.0);
    thread::spawn(move || {
        let result = catch_unwind(AssertUnwindSafe(|| nest(&job)));
        let line = match result {
            Err(panic) => {
                let text = panic
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default();
                format!("PANIC {text}")
            }
            Ok(Err(error)) => format!("refused: {error}"),
            Ok(Ok(layout)) => {
                let (between, edge) = measure(&layout, job.gap);
                let used = job.parts.iter().map(area).sum::<f64>() / (layout.length * STRIP);
                format!(
                    "{:7.1} mm long, {:4.1} % used, {:5.2} s (import {:.2}), least gap {between:.4}, from the edge {edge:.4}",
                    layout.length,
                    used * 100.0,
                    layout.took,
                    layout.import,
                )
            }
        };
        let _ = send.send(line);
    });
    let line = receive
        .recv_timeout(limit)
        .unwrap_or_else(|_| "DID NOT END".into());
    format!("{name:<34} {line}")
}

fn together(title: &str, jobs: Vec<(String, Job)>) {
    // With an argument only the jobs whose names contain it.
    let only = std::env::args().nth(1).unwrap_or_default();
    let jobs: Vec<_> = jobs
        .into_iter()
        .filter(|(name, _)| name.contains(&only))
        .collect();
    if jobs.is_empty() {
        return;
    }
    println!("\n{title}");
    let runs: Vec<_> = jobs
        .into_iter()
        .map(|(name, job)| thread::spawn(move || report(&name, job)))
        .collect();
    for run in runs {
        println!("{}", run.join().unwrap());
    }
}

/// How long the solver takes to read one shape, which cannot be cancelled.
fn reading() {
    println!("\nE. Reading one shape, one after another (s)");
    println!(
        "{:<24}{:>10}{:>16}{:>16}{:>10}",
        "", "as it is", "no concavities", "no simplifying", "neither"
    );
    let gear = |points: usize| {
        ring(points, move |k| {
            if (k * 32 / points).is_multiple_of(2) {
                30.0
            } else {
                25.0
            }
        })
    };
    let rough = |points: usize| ring(points, |k| 30.0 + (k % 2) as f64 * 0.05);
    for (name, shape) in [
        ("disc, 72 points", ring(72, |_| 30.0)),
        ("disc, 500 points", ring(500, |_| 30.0)),
        ("gear, 64 points", gear(64)),
        ("gear, 128 points", gear(128)),
        ("gear, 256 points", gear(256)),
        ("rough, 100 points", rough(100)),
        ("rough, 200 points", rough(200)),
        ("rough, 400 points", rough(400)),
    ] {
        print!("{name:<24}");
        let default = DEFAULT_SPARROW_CONFIG;
        for (simplify, narrow) in [
            (
                default.poly_simpl_tolerance,
                default.narrow_concavity_cutoff_ratio,
            ),
            (default.poly_simpl_tolerance, None),
            (None, default.narrow_concavity_cutoff_ratio),
            (None, None),
        ] {
            let item = Base {
                id: 0,
                orientation: ExtOrientation {
                    rotation: ExtRotation::Stepped { step: 90.0 },
                    reflection_axes: vec![],
                },
                shape: ExtShape::SimplePolygon(ExtSPolygon(
                    shape.iter().map(|p| (p[0] as f32, p[1] as f32)).collect(),
                )),
                min_quality: None,
            };
            let instance = ExtSPInstance {
                name: "e5".into(),
                min_item_separation: 2.0,
                items: vec![ExtItem {
                    base: item,
                    demand: 1,
                }],
                strip_height: STRIP as f32,
            };
            let start = Instant::now();
            let importer = Importer::new(default.cde_config, simplify, narrow);
            let read = jagua_rs::probs::spp::io::import_instance(&importer, &instance);
            print!(
                "{:>13.3}{}",
                start.elapsed().as_secs_f64(),
                if read.is_ok() { "" } else { "!" }
            );
        }
        println!();
    }
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    if std::env::args().nth(1).as_deref() == Some("reading") {
        return reading();
    }
    let mut time = Vec::new();
    for count in [10, 50, 200] {
        for seconds in [3.0, 10.0, 30.0] {
            time.push((
                format!("{count} parts, {seconds} s"),
                Job {
                    seconds,
                    ..job(workshop(count))
                },
            ));
        }
    }
    together(
        "A. Parts and time (3 threads, turned by 90°, gap 2 mm)",
        time,
    );

    let mut threads = Vec::new();
    for count in [50, 200] {
        for workers in [1, 8] {
            threads.push((
                format!("{count} parts, {workers} threads"),
                Job {
                    workers,
                    ..job(workshop(count))
                },
            ));
        }
    }
    for (name, turn) in [
        ("not turned", ExtRotation::Discrete { angles: vec![0.0] }),
        ("by 180°", ExtRotation::Stepped { step: 180.0 }),
        ("freely", ExtRotation::Continuous {}),
    ] {
        threads.push((
            format!("50 parts, {name}"),
            Job {
                turn,
                ..job(workshop(50))
            },
        ));
    }
    together("B. Threads and turning (10 s)", threads);

    let mut cancel = Vec::new();
    for (count, after) in [
        (50, 0.0),
        (50, 2.0),
        (200, 0.0),
        (200, 2.0),
        (1000, 0.0),
        (1000, 2.0),
    ] {
        cancel.push((
            format!("{count} parts, cancelled at {after} s"),
            Job {
                cancel_after: Some(after),
                ..job(workshop(count))
            },
        ));
    }
    together("C. Cancel", cancel);

    let with = |odd: Vec<Shape>| {
        let mut parts = workshop(12);
        parts.extend(odd);
        Job {
            seconds: 3.0,
            ..job(parts)
        }
    };
    let bow = vec![[0.0, 0.0], [30.0, 20.0], [30.0, 0.0], [0.0, 20.0]];
    let twice = vec![
        [0.0, 0.0],
        [0.0, 0.0],
        [30.0, 0.0],
        [30.0, 0.0],
        [30.0, 20.0],
        [0.0, 20.0],
        [0.0, 0.0],
    ];
    let far = rectangle(30.0, 20.0)
        .iter()
        .map(|p| [p[0] + 1e5, p[1] - 1e5])
        .collect();
    let odd = vec![
        ("tiny, 0.1 mm", with(vec![rectangle(0.1, 0.1); 5])),
        (
            "a sliver, 80 x 0.05 mm",
            with(vec![rectangle(80.0, 0.05); 5]),
        ),
        (
            "a line without area",
            with(vec![vec![[0.0, 0.0], [50.0, 0.0], [20.0, 0.0]]]),
        ),
        (
            "5,000 points",
            with(vec![ring(5000, |k| 30.0 + (k % 2) as f64 * 0.05)]),
        ),
        (
            "100 the same",
            Job {
                seconds: 3.0,
                ..job(vec![rectangle(25.0, 15.0); 100])
            },
        ),
        (
            "60 almost the same",
            Job {
                seconds: 3.0,
                ..job((0..60)
                    .map(|k| ring(40, |_| 12.0 + k as f64 * 1e-5))
                    .collect())
            },
        ),
        ("crosses itself", with(vec![bow])),
        ("points twice", with(vec![twice])),
        ("far from the origin", with(vec![far])),
        (
            "as wide as the material",
            with(vec![rectangle(50.0, STRIP)]),
        ),
        (
            "as wide as fits with the gap",
            with(vec![rectangle(50.0, STRIP - 4.0)]),
        ),
        (
            "wider than the material",
            with(vec![rectangle(310.0, 310.0)]),
        ),
        (
            "one part",
            Job {
                seconds: 3.0,
                ..job(workshop(1))
            },
        ),
        (
            "a real outline 0.2 mm rough",
            with(vec![ring(5000, |k| 30.0 + (k % 2) as f64 * 0.2)]),
        ),
        (
            "no parts",
            Job {
                seconds: 3.0,
                ..job(vec![])
            },
        ),
        (
            "gap 0",
            Job {
                gap: 0.0,
                seconds: 3.0,
                ..job(workshop(50))
            },
        ),
        (
            "gap 10 mm",
            Job {
                gap: 10.0,
                seconds: 3.0,
                ..job(workshop(50))
            },
        ),
    ];
    // In two halves, not to run more threads than there are cores.
    let mut odd: Vec<_> = odd
        .into_iter()
        .map(|(name, job)| (name.to_string(), job))
        .collect();
    let rest = odd.split_off(8);
    together("D. Odd shapes (3 s)", odd);
    together("D. Odd shapes, the rest", rest);
    std::process::exit(0);
}
