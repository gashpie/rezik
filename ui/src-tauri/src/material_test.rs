//! The tests of a material on a laser: a grid of squares, each with its own power and speed, and one square whose
//! measured side tells how wide the beam burns. They are jobs of their own and do not touch the open project.

use doc::{Affine, BezPath, Cut, Document, Kind, Layer, LayerId, Object, ObjectId};

use serde::Deserialize;
use serde_json::{Value, json};

/// Between two squares, in mm.
const GAP: f64 = 2.0;
/// The smallest square that says something, in mm.
const SMALLEST: f64 = 4.0;
/// A digit in mm, and the way from one to the next.
const DIGIT: (f64, f64) = (1.3, 2.6);
const NEXT: f64 = 2.0;
/// The most squares along a side.
const MOST: u32 = 10;

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum What {
    Cut,
    Fill,
    Engrave,
}

/// From the first value to the last one in this many equal steps.
#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct Range {
    from: f64,
    to: f64,
    count: u32,
}

impl Range {
    /// Whole numbers, as they are engraved beside the squares.
    fn values(&self) -> Result<Vec<u32>, String> {
        let Range { from, to, count } = *self;
        if !(1..=MOST).contains(&count) {
            return Err(format!("a side has from 1 to {MOST} squares, not {count}"));
        }
        if !(from >= 1.0 && to >= from && to <= 99_999.0) {
            return Err(format!(
                "the values must rise from 1 up, not from {from} to {to}"
            ));
        }
        let step = (to - from) / f64::from(count.max(2) - 1);
        let values: Vec<u32> = (0..count)
            .map(|k| (from + step * f64::from(k)).round() as u32)
            .collect();
        if values.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err("there are more squares than whole numbers between the values".to_string());
        }
        Ok(values)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Grid {
    what: What,
    /// In %, from the left to the right.
    power: Range,
    /// In mm/min, from the bottom to the top.
    feed: Range,
    /// The room for all of it from the origin, in mm.
    width: f64,
    height: f64,
    passes: u32,
    /// Between the lines of a fill, in mm.
    gap: f64,
    /// Of an engraving.
    lines_per_mm: f64,
    /// How the numbers are engraved.
    mark_power: f64,
    mark_feed: f64,
}

/// The strokes of a digit as a display of seven segments shows it.
fn digit(digit: char, [x, y]: [f64; 2], path: &mut BezPath) {
    let (w, h) = DIGIT;
    let segments = [
        ([0.0, h], [w, h], "02356789"),
        ([w, h], [w, h / 2.0], "01234789"),
        ([w, h / 2.0], [w, 0.0], "013456789"),
        ([w, 0.0], [0.0, 0.0], "0235689"),
        ([0.0, 0.0], [0.0, h / 2.0], "0268"),
        ([0.0, h / 2.0], [0.0, h], "045689"),
        ([0.0, h / 2.0], [w, h / 2.0], "2345689"),
    ];
    for (from, to, digits) in segments {
        if digits.contains(digit) {
            path.move_to((x + from[0], y + from[1]));
            path.line_to((x + to[0], y + to[1]));
        }
    }
}

/// How wide a number is, in mm.
fn width_of(number: u32) -> f64 {
    (number.to_string().len() - 1) as f64 * NEXT + DIGIT.0
}

fn write(number: u32, [x, y]: [f64; 2], path: &mut BezPath) {
    for (k, c) in number.to_string().chars().enumerate() {
        digit(c, [x + k as f64 * NEXT, y], path);
    }
}

fn check(power: f64, feed: f64, passes: u32) -> Result<(), String> {
    if !(power > 0.0 && power <= 100.0) {
        return Err(format!(
            "the power must be more than 0 and at most 100 %, it is {power}"
        ));
    }
    if !(feed.is_finite() && feed > 0.0) {
        return Err(format!("the speed must be more than 0, it is {feed}"));
    }
    if !(1..=100).contains(&passes) {
        return Err(format!("there must be from 1 to 100 passes, not {passes}"));
    }
    Ok(())
}

/// Puts one thing with its own power and speed into the document. It is made with y going up from the origin at the
/// bottom left, and in a document y goes down.
fn add(
    document: &mut Document,
    cut: Cut,
    path: Option<BezPath>,
    image: Option<doc::Image>,
    at: [f64; 2],
) {
    let id = document.layers.len() as u64 + 1;
    document.layers.push(Layer {
        id: LayerId(id),
        name: String::new(),
        color: [0; 3],
        cut: Cut {
            enabled: true,
            ..cut
        },
        plot: doc::Plot::default(),
        mill: doc::Mill::default(),
    });
    document.objects.push(Object {
        id: ObjectId(id),
        layer: LayerId(id),
        paths: path.into_iter().collect(),
        image,
        transform: Affine::scale_non_uniform(1.0, -1.0) * Affine::translate((at[0], at[1])),
        tabs: None,
        text: None,
    });
}

/// Algorithm: the room is divided into the numbers of the speeds at the left, those of the powers at the bottom,
/// and squares as large as both sides allow. Every square is a layer of its own, and the numbers are the first one,
/// as squares that are cut fall out of the sheet.
fn plan(grid: &Grid) -> Result<(Document, Value), String> {
    let powers = grid.power.values()?;
    let feeds = grid.feed.values()?;
    check(grid.power.to, grid.feed.to, grid.passes)?;
    check(grid.mark_power, grid.mark_feed, 1)?;
    let kind = match grid.what {
        What::Cut => Kind::Cut,
        What::Fill if grid.gap >= 0.02 => Kind::Fill(doc::Fill {
            gap: grid.gap,
            ..Default::default()
        }),
        What::Engrave if grid.lines_per_mm > 0.0 && grid.lines_per_mm <= 50.0 => {
            Kind::Engrave(doc::Engrave {
                lines_per_mm: grid.lines_per_mm,
                ..Default::default()
            })
        }
        _ => return Err("the lines must be from 0.02 mm to each other".to_string()),
    };
    // The head runs past an engraving at both sides.
    let past = match &kind {
        Kind::Engrave(engrave) => engrave.overscan,
        _ => 0.0,
    };
    let widest = feeds.iter().map(|&feed| width_of(feed)).fold(0.0, f64::max);
    let left = (widest + 1.0).max(past);
    let bottom = DIGIT.1 + 1.0;
    let side = |room: f64, count: usize| (room + GAP) / count as f64 - GAP;
    let size =
        side(grid.width - left - past, powers.len()).min(side(grid.height - bottom, feeds.len()));
    // The numbers of the powers must not run into each other either.
    let number = powers
        .iter()
        .map(|&power| width_of(power))
        .fold(0.0, f64::max);
    if !(size >= SMALLEST.max(number + NEXT - DIGIT.0 - GAP) && size <= 200.0) {
        return Err(
            "the squares would be too small or too large: change their number or the room"
                .to_string(),
        );
    }

    let mut document = Document::default();
    let mut numbers = BezPath::new();
    let column = |k: usize| left + k as f64 * (size + GAP);
    let row = |k: usize| bottom + k as f64 * (size + GAP);
    for (k, &power) in powers.iter().enumerate() {
        write(
            power,
            [column(k) + (size - width_of(power)) / 2.0, 0.0],
            &mut numbers,
        );
    }
    for (k, &feed) in feeds.iter().enumerate() {
        write(
            feed,
            [widest - width_of(feed), row(k) + (size - DIGIT.1) / 2.0],
            &mut numbers,
        );
    }
    let mark = Cut {
        power_percent: grid.mark_power,
        feed: grid.mark_feed,
        ..Default::default()
    };
    add(&mut document, mark, Some(numbers), None, [0.0, 0.0]);
    for (j, &feed) in feeds.iter().enumerate() {
        for (i, &power) in powers.iter().enumerate() {
            let cut = Cut {
                kind: kind.clone(),
                power_percent: f64::from(power),
                feed: f64::from(feed),
                passes: grid.passes,
                ..Default::default()
            };
            let at = [column(i), row(j)];
            if matches!(kind, Kind::Engrave(_)) {
                // From black to white, as a photograph has all the shades.
                let image = doc::Image {
                    width: 256,
                    height: 1,
                    pixels: (0..=255).collect(),
                    width_mm: size,
                    height_mm: size,
                };
                add(&mut document, cut, None, Some(image), at);
            } else {
                add(
                    &mut document,
                    cut,
                    Some(geom::shapes::rectangle(size, size)),
                    None,
                    at,
                );
            }
        }
    }
    let shown = json!({
        "powers": powers, "feeds": feeds, "size": size,
        "width": column(powers.len()) - GAP, "height": row(feeds.len()) - GAP,
    });
    Ok((document, shown))
}

fn read<T: serde::de::DeserializeOwned>(args: Value) -> Result<T, String> {
    serde_json::from_value(args).map_err(|e| format!("bad arguments: {e}"))
}

fn bytes(document: &Document) -> Result<Vec<u8>, String> {
    let toolpath = cam::plan_document(document).map_err(|e| e.to_string())?;
    toolpath::to_bytes(&toolpath).map_err(|e| e.to_string())
}

/// What the UI shows of the grid: the values of its columns and rows, and its size.
pub fn grid(args: Value) -> Result<Value, String> {
    Ok(plan(&read(args)?)?.1)
}

/// The grid as the bytes of a toolpath.
pub fn grid_toolpath(args: Value) -> Result<Vec<u8>, String> {
    bytes(&plan(&read(args)?)?.0)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Square {
    /// In mm.
    side: f64,
    power_percent: f64,
    feed: f64,
    passes: u32,
}

/// The square whose measured side tells the kerf, cut along its lines, as the bytes of a toolpath.
pub fn kerf_toolpath(args: Value) -> Result<Vec<u8>, String> {
    let square: Square = read(args)?;
    check(square.power_percent, square.feed, square.passes)?;
    if !(10.0..=500.0).contains(&square.side) {
        return Err(format!(
            "the side must be from 10 to 500 mm, it is {}",
            square.side
        ));
    }
    let mut document = Document::default();
    let cut = Cut {
        power_percent: square.power_percent,
        feed: square.feed,
        passes: square.passes,
        ..Default::default()
    };
    let path = geom::shapes::rectangle(square.side, square.side);
    add(&mut document, cut, Some(path), None, [0.0, 0.0]);
    bytes(&document)
}

#[cfg(test)]
mod tests {
    use super::*;
    use toolpath::{Op, Point, Toolpath};

    fn args(what: &str) -> Value {
        json!({
            "what": what, "power": { "from": 20, "to": 100, "count": 5 }, "feed": { "from": 300, "to": 1500, "count": 4 },
            "width": 80, "height": 60, "passes": 1, "gap": 0.5, "lines_per_mm": 4, "mark_power": 15, "mark_feed": 1200,
        })
    }

    /// What burns, as it is seen on the screen and on a table that is calibrated, with y going up: a point in the middle
    /// of every burned piece, its power and its speed.
    fn burned(toolpath: &Toolpath) -> Vec<([f64; 2], u8, f64)> {
        let mut head = Point::default();
        let mut found = Vec::new();
        for op in &toolpath.ops {
            match op {
                Op::Rapid(to) => head = *to,
                Op::Feed { to, power, feed } => {
                    if *power > 0 {
                        found.push((
                            [(head.x + to.x) / 2.0, (head.y + to.y) / 2.0],
                            *power,
                            *feed,
                        ));
                    }
                    head = *to;
                }
                Op::Raster(line) => {
                    for (k, &power) in line.power.iter().enumerate().filter(|(_, p)| **p > 0) {
                        let along = (k as f64 + 0.5) / line.power.len() as f64;
                        let at = |a: f64, b: f64| a + (b - a) * along;
                        found.push((
                            [at(line.start.x, line.end.x), at(line.start.y, line.end.y)],
                            power,
                            line.feed,
                        ));
                    }
                    head = line.end;
                }
                _ => {}
            }
        }
        found
            .into_iter()
            .map(|([x, y], power, feed)| ([x, -y], power, feed))
            .collect()
    }

    #[test]
    fn every_square_has_the_power_and_the_speed_of_its_place() {
        for what in ["cut", "fill", "engrave"] {
            let shown = grid(args(what)).unwrap();
            assert_eq!(shown["powers"], json!([20, 40, 60, 80, 100]));
            assert_eq!(shown["feeds"], json!([300, 700, 1100, 1500]));
            let number = |name: &str| shown[name].as_f64().unwrap();
            let (size, width, height) = (number("size"), number("width"), number("height"));
            assert!(width <= 80.0 + 1e-9 && height <= 60.0 + 1e-9, "{shown}");
            let toolpath = toolpath::from_bytes(&grid_toolpath(args(what)).unwrap()).unwrap();
            let pieces = burned(&toolpath);
            let mut seen = [[0; 5]; 4];
            for ([x, y], power, feed) in pieces {
                if feed == 1200.0 {
                    assert_eq!(power, 38, "a number has 15 %");
                    continue;
                }
                // From the far corner, where the last square ends.
                let column = 4 - ((width - x) / (size + GAP) + 1e-6) as usize;
                let row = 3 - ((height - y) / (size + GAP) + 1e-6) as usize;
                let wanted = (20.0 + 20.0 * column as f64) * 2.55;
                assert!(
                    (f64::from(power) - wanted).abs() <= 0.51,
                    "{what} {x} {y}: {power}, not {wanted}"
                );
                assert_eq!(feed, 300.0 + 400.0 * row as f64, "{what} {x} {y}");
                seen[row][column] += 1;
            }
            assert!(
                seen.iter().flatten().all(|&count| count >= 4),
                "{what}: {seen:?}"
            );
            // The dark moves too stay in the room that the user was told.
            for op in &toolpath.ops {
                let ends = match op {
                    Op::Rapid(to) | Op::Feed { to, .. } => vec![*to],
                    Op::Raster(line) => vec![line.start, line.end],
                    _ => vec![],
                };
                for to in ends {
                    assert!(
                        to.x > -1e-6 && to.x < 80.0 + 1e-6 && to.y < 1e-6 && to.y > -60.0 - 1e-6,
                        "{what}: {to:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn what_makes_no_grid_is_refused() {
        for (name, value) in [
            ("width", json!(20)),
            ("power", json!({ "from": 20, "to": 120, "count": 5 })),
            ("power", json!({ "from": 0, "to": 100, "count": 5 })),
            ("power", json!({ "from": 20, "to": 22, "count": 5 })),
            ("feed", json!({ "from": 300, "to": 100, "count": 4 })),
            ("feed", json!({ "from": 300, "to": 1500, "count": 11 })),
            ("passes", json!(0)),
            ("mark_power", json!(0)),
        ] {
            let mut args = args("cut");
            args[name] = value;
            assert!(grid(args.clone()).is_err(), "{name}: {args}");
        }
        let mut fill = args("fill");
        fill["gap"] = json!(0);
        assert!(grid(fill).is_err());
    }

    #[test]
    fn the_square_of_the_kerf_is_cut_along_its_lines() {
        let args = json!({ "side": 30, "power_percent": 80, "feed": 400, "passes": 2 });
        let toolpath = toolpath::from_bytes(&kerf_toolpath(args).unwrap()).unwrap();
        let far = burned(&toolpath)
            .iter()
            .fold([0.0_f64; 2], |far, (at, ..)| {
                [far[0].max(at[0]), far[1].max(at[1])]
            });
        assert_eq!(far, [30.0, 30.0]);
        assert!(
            kerf_toolpath(json!({ "side": 1, "power_percent": 80, "feed": 400, "passes": 1 }))
                .is_err()
        );
    }
}
