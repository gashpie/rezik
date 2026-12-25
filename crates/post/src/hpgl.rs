//! HPGL for a cutting or drawing plotter.

use crate::{Error, Profile, machine};
use toolpath::{Op, Toolpath};

/// A micrometre of the machine in the units of HPGL, of which 40 are a millimetre.
fn units(um: i64) -> i64 {
    (um as f64 / 25.0).round() as i64
}

/// A move: whether the tool is down, and where to.
type Move = (bool, (i64, i64));

/// The moves of a toolpath in micrometres of the machine from its origin. A plotter has one tool, no height and no raster.
///
/// They are moved so that nothing of the job lies below the origin of the plotter, which
/// stands in a corner and cannot go to the other side of it. An axis that the profile inverts
/// comes out mirrored within the job this way, and a job that is all above the origin stays. A toolpath that says where its
/// origin is lies there and nowhere else. The second value is how far they were moved.
fn moves(toolpath: &Toolpath, profile: &Profile) -> Result<(Vec<Move>, (i64, i64)), Error> {
    let mut moves = Vec::new();
    let mut origin = None;
    for (index, op) in toolpath.ops.iter().enumerate() {
        let (to, down) = match op {
            Op::Raster(_) => return Err(Error::Unsupported("an engraving")),
            Op::Tool(_) | Op::Spindle(_) | Op::Air(_) => {
                return Err(Error::Unsupported("tool change"));
            }
            Op::Origin(at) => {
                origin = Some(machine(at, profile));
                continue;
            }
            Op::Rapid(to) => (to, false),
            Op::Feed { to, power, .. } => (to, *power > 0),
        };
        if to.z.abs() > 1e-9 {
            return Err(Error::NotFlat { op: index });
        }
        moves.push((down, machine(to, profile)));
    }
    let least =
        |axis: fn(&(i64, i64)) -> i64| moves.iter().map(|(_, to)| axis(to)).min().unwrap_or(0);
    let (x, y) = (least(|to| to.0), least(|to| to.1));
    let (dx, dy) = match origin {
        Some((x0, y0)) if units(x - x0) < 0 || units(y - y0) < 0 => {
            return Err(Error::BeforeOrigin);
        }
        Some((x0, y0)) => (-x0, -y0),
        None => ((-x).max(0), (-y).max(0)),
    };
    for (_, to) in &mut moves {
        *to = (to.0 + dx, to.1 + dy);
    }
    Ok((moves, (dx, dy)))
}

/// How far a job is moved into the corner of the plotter, in mm, for telling where a place of the plotter is in the drawing.
pub fn hpgl_shift(toolpath: &Toolpath, profile: &Profile) -> Result<(f64, f64), Error> {
    let (dx, dy) = moves(toolpath, profile)?.1;
    Ok((dx as f64 / 1000.0, dy as f64 / 1000.0))
}

fn command(down: bool, (x, y): (i64, i64)) -> String {
    format!("{}{x},{y};", if down { "PD" } else { "PU" })
}

/// HPGL for a plotter, one command per element.
///
/// Algorithm: the job starts with `IN;`, then every move is one `PU x,y;` (the tool up) or
/// `PD x,y;` (down), absolute, in whole units of 0.025 mm from the origin that is set on the panel
/// of the plotter; each position is rounded on its own. A move that repeats the one before is left
/// out. The job ends with the tool up where it stands. Speed and force are not sent: the user
/// sets them on the panel.
pub fn hpgl(toolpath: &Toolpath, profile: &Profile) -> Result<Vec<String>, Error> {
    let (moves, _) = moves(toolpath, profile)?;
    let mut lines = vec!["IN;".to_string()];
    let mut last = None;
    for (down, (x, y)) in moves {
        let this = (down, (units(x), units(y)));
        if last != Some(this) {
            lines.push(command(this.0, this.1));
            last = Some(this);
        }
    }
    if let Some((true, at)) = last {
        lines.push(command(false, at));
    }
    Ok(lines)
}

/// HPGL that runs the head around everything that the toolpath cuts or draws, with the tool up,
/// and ends at the corner where it began. `None` when nothing is cut.
pub fn hpgl_outline(toolpath: &Toolpath, profile: &Profile) -> Result<Option<Vec<String>>, Error> {
    let (moves, _) = moves(toolpath, profile)?;
    let mut area: Option<[i64; 4]> = None;
    let mut head = None;
    for (down, to) in &moves {
        if *down {
            for (x, y) in head.into_iter().chain([to]) {
                let a = area.get_or_insert([*x, *y, *x, *y]);
                *a = [a[0].min(*x), a[1].min(*y), a[2].max(*x), a[3].max(*y)];
            }
        }
        head = Some(to);
    }
    Ok(area.map(|[x0, y0, x1, y1]| {
        let (x0, y0, x1, y1) = (units(x0), units(y0), units(x1), units(y1));
        let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)];
        let mut lines = vec!["IN;".to_string()];
        lines.extend(corners.into_iter().map(|corner| command(false, corner)));
        lines
    }))
}
