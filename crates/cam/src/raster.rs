//! Engraving an image.
//!
//! Algorithm: the place of the image in the drawing (the bounds of its rectangle after the
//! matrix of its object) is covered with a grid of square cells of 1 / lines_per_mm. The shade of
//! a cell is the pixel of the image under its centre, and white outside of the image. The shades
//! become powers by the shading of the layer, and every row of the grid that burns anything is one
//! raster line of the toolpath, from its first cell that burns to its last. Every other line runs
//! back, so that the head does not return empty. With an overscan the head starts before a line
//! and ends after it with the laser dark, to be at its speed over the image.

use crate::PlanError;
use doc::{Affine, Engrave, Image, Point as Place, Rect, Shading};
use toolpath::{Op, Point, RasterLine};

/// The most cells of a grid: a square of 400 mm at 20 lines per millimetre.
const MOST_CELLS: f64 = 64_000_000.0;

fn at(x: f64, y: f64) -> Point {
    Point { x, y, z: 0.0 }
}

/// The shades of the grid, row by row: 0 is black and 255 is white.
fn sample(
    image: &Image,
    transform: Affine,
    area: Rect,
    step: f64,
    columns: usize,
    rows: usize,
) -> Vec<u8> {
    let back = transform.inverse();
    let mut shades = Vec::with_capacity(columns * rows);
    for row in 0..rows {
        let y = area.y0 + (row as f64 + 0.5) * step;
        for column in 0..columns {
            let x = area.x0 + (column as f64 + 0.5) * step;
            let local = back * Place::new(x, y);
            let inside = (0.0..image.width_mm).contains(&local.x)
                && (0.0..image.height_mm).contains(&local.y);
            shades.push(if inside {
                let px = ((local.x / image.width_mm * f64::from(image.width)) as u32)
                    .min(image.width - 1);
                let py = ((local.y / image.height_mm * f64::from(image.height)) as u32)
                    .min(image.height - 1);
                image.pixels[(py * image.width + px) as usize]
            } else {
                255
            });
        }
    }
    shades
}

/// The power of every cell, from its shade and the power of black.
fn powers(shades: &[u8], columns: usize, shading: Shading, full: u8) -> Vec<u8> {
    match shading {
        Shading::Grey => shades
            .iter()
            .map(|&shade| (f64::from(255 - shade) / 255.0 * f64::from(full)).round() as u8)
            .collect(),
        Shading::Threshold => shades
            .iter()
            .map(|&shade| if shade < 128 { full } else { 0 })
            .collect(),
        Shading::Dither => dither(shades, columns, full),
    }
}

/// Floyd and Steinberg: a cell burns at full power or not at all, and what that is off from its
/// darkness goes to the cells to the right and below, so that an area is as dark as the image.
fn dither(shades: &[u8], columns: usize, full: u8) -> Vec<u8> {
    let mut dark: Vec<f32> = shades.iter().map(|&shade| f32::from(255 - shade)).collect();
    let rows = dark.len().checked_div(columns).unwrap_or(0);
    let mut out = vec![0; dark.len()];
    for row in 0..rows {
        for column in 0..columns {
            let i = row * columns + column;
            let burn = dark[i] >= 128.0;
            out[i] = if burn { full } else { 0 };
            let error = dark[i] - if burn { 255.0 } else { 0.0 };
            if column + 1 < columns {
                dark[i + 1] += error * 7.0 / 16.0;
            }
            if row + 1 < rows {
                if column > 0 {
                    dark[i + columns - 1] += error * 3.0 / 16.0;
                }
                dark[i + columns] += error * 5.0 / 16.0;
                if column + 1 < columns {
                    dark[i + columns + 1] += error / 16.0;
                }
            }
        }
    }
    out
}

/// The moves that engrave an image placed by `transform`, with `full` (0 to 255) as the power of
/// black and `feed` in mm/min.
pub fn engrave(
    image: &Image,
    transform: Affine,
    settings: &Engrave,
    full: u8,
    feed: f64,
) -> Result<Vec<Op>, PlanError> {
    let bad = |what: &str| PlanError::BadEngraving(what.to_string());
    if !settings.lines_per_mm.is_finite() || settings.lines_per_mm <= 0.0 {
        return Err(bad("the lines per millimetre must be a number above zero"));
    }
    if !settings.overscan.is_finite() || settings.overscan < 0.0 {
        return Err(bad("the overscan must be a number that is not negative"));
    }
    if image.width == 0 || image.height == 0 || transform.determinant().abs() < 1e-12 {
        return Ok(Vec::new());
    }
    let step = 1.0 / settings.lines_per_mm;
    let area = transform.transform_rect_bbox(Rect::new(0.0, 0.0, image.width_mm, image.height_mm));
    // A hair less, so that a width of exactly 2 steps is 2 columns and not 3.
    let count = |length: f64| (length / step - 1e-9).ceil().max(0.0);
    let (columns, rows) = (count(area.width()), count(area.height()));
    if columns * rows > MOST_CELLS {
        return Err(bad(
            "the image is too large to engrave with so many lines per millimetre",
        ));
    }
    let (columns, rows) = (columns as usize, rows as usize);
    let shades = sample(image, transform, area, step, columns, rows);
    let power = powers(&shades, columns, settings.shading, full);

    let mut ops = Vec::new();
    let mut forward = true;
    for row in 0..rows {
        let cells = &power[row * columns..(row + 1) * columns];
        let Some(first) = cells.iter().position(|&p| p > 0) else {
            continue;
        };
        let last = cells
            .iter()
            .rposition(|&p| p > 0)
            .expect("a row with a first has a last");
        let y = area.y0 + (row as f64 + 0.5) * step;
        let (left, right) = (
            area.x0 + first as f64 * step,
            area.x0 + (last + 1) as f64 * step,
        );
        let mut burn = cells[first..=last].to_vec();
        let (start, end, sign) = if forward {
            (left, right, 1.0)
        } else {
            burn.reverse();
            (right, left, -1.0)
        };
        forward = !forward;
        ops.push(Op::Rapid(at(start - sign * settings.overscan, y)));
        if settings.overscan > 0.0 {
            ops.push(Op::Feed {
                to: at(start, y),
                power: 0,
                feed,
            });
        }
        ops.push(Op::Raster(RasterLine {
            start: at(start, y),
            end: at(end, y),
            step,
            feed,
            power: burn,
        }));
        if settings.overscan > 0.0 {
            ops.push(Op::Feed {
                to: at(end + sign * settings.overscan, y),
                power: 0,
                feed,
            });
        }
    }
    Ok(ops)
}
