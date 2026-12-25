//! HPGL for a cutting or drawing plotter.

use crate::{Error, Profile, machine};
use toolpath::{Op, Toolpath};

/// A micrometre of the machine in the units of HPGL, of which 40 are a millimetre.
fn units(um: i64) -> i64 {
    (um as f64 / 25.0).round() as i64
}

/// A move: whether the tool is down, and where to.
type Move = (bool, (i64, i64));

/// The moves of a toolpath in micrometres of the machine. A plotter has one tool, no height and
/// no raster.
fn moves(toolpath: &Toolpath, profile: &Profile) -> Result<Vec<Move>, Error> {
    let mut moves = Vec::new();
    for (index, op) in toolpath.ops.iter().enumerate() {
        let (to, down) = match op {
            Op::Raster(_) => return Err(Error::Unsupported("an engraving")),
            Op::Tool(_) | Op::Spindle(_) | Op::Air(_) => {
                return Err(Error::Unsupported("tool change"));
            }
            Op::Rapid(to) => (to, false),
            Op::Feed { to, power, .. } => (to, *power > 0),
        };
        if to.z.abs() > 1e-9 {
            return Err(Error::NotFlat { op: index });
        }
        moves.push((down, machine(to, profile)));
    }
    Ok(moves)
}

/// How far the job is moved so that nothing of it lies below the origin of the plotter, which
/// stands in a corner and cannot go to the other side of it. An axis that the profile inverts
/// comes out mirrored within the job this way, and a job that is all above the origin stays.
fn shift(moves: &[Move]) -> (i64, i64) {
    let least = |axis: fn(&(i64, i64)) -> i64| {
        let least = moves.iter().map(|(_, to)| axis(to)).min().unwrap_or(0);
        (-least).max(0)
    };
    (least(|to| to.0), least(|to| to.1))
}

/// The same in mm, for telling where a place of the plotter is in the drawing.
pub fn hpgl_shift(toolpath: &Toolpath, profile: &Profile) -> Result<(f64, f64), Error> {
    let (dx, dy) = shift(&moves(toolpath, profile)?);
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
    let moves = moves(toolpath, profile)?;
    let (dx, dy) = shift(&moves);
    let mut lines = vec!["IN;".to_string()];
    let mut last = None;
    for (down, (x, y)) in moves {
        let this = (down, (units(x + dx), units(y + dy)));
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
    let moves = moves(toolpath, profile)?;
    let (dx, dy) = shift(&moves);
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
        let (x0, y0, x1, y1) = (
            units(x0 + dx),
            units(y0 + dy),
            units(x1 + dx),
            units(y1 + dy),
        );
        let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)];
        let mut lines = vec!["IN;".to_string()];
        lines.extend(corners.into_iter().map(|corner| command(false, corner)));
        lines
    }))
}
