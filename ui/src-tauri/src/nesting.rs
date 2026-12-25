//! The nesting of the open project. The solver works for seconds, so the project is not locked
//! meanwhile: it is read at the start, and the layout is used only if nothing has changed until the end.

use crate::session::{Corner, Session};
use doc::{Axis, ObjectId};
use nest::{Error, Goal, Settings, Turn};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The nesting that runs now, to be cancelled.
static RUNNING: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum TurnArg {
    Not,
    Half,
    Quarter,
    Freely,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum GoalArg {
    Area,
    Length,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum AxisArg {
    X,
    Y,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Args {
    ids: Vec<u64>,
    /// The size across the direction in which the layout grows, and along it; without the second it is a roll.
    width: f64,
    length: Option<f64>,
    along: AxisArg,
    /// The corner of the material that lies at the origin, where the head starts.
    corner: Corner,
    edge: f64,
    gap: f64,
    pieces: usize,
    turn: TurnArg,
    goal: GoalArg,
    /// Everything stays together, as one part.
    together: bool,
    seconds: f64,
}

/// Why there is no layout: a text that the UI translates, what belongs to it, and the objects that it is about.
fn refused(text: &str, detail: Option<String>, ids: &[ObjectId]) -> Value {
    let ids: Vec<u64> = ids.iter().map(|id| id.0).collect();
    json!({ "refused": { "text": text, "detail": detail, "ids": ids } })
}

fn reason(error: Error) -> Value {
    match error {
        Error::NoParts => refused("There is nothing to lay out.", None, &[]),
        Error::TooManyPieces(count) => refused(
            "There are too many pieces for one layout.",
            Some(format!("{count} > {}", nest::MOST_PIECES)),
            &[],
        ),
        Error::TooWide(ids) => refused(
            "A part is wider than the material. It is selected now.",
            None,
            &ids,
        ),
        Error::TooLong(length) => refused(
            "The parts do not fit, and nothing was moved. The sheet would have to be this long:",
            Some(format!("{:.1} mm", length)),
            &[],
        ),
        Error::Cancelled => json!({ "cancelled": true }),
        Error::BadSettings(_) | Error::Solver(_) => {
            refused("No layout was found.", Some(error.to_string()), &[])
        }
    }
}

/// Lays the objects out on the material whose corner lies at the origin, as one step of undo. The answer is the
/// change with the `length` and the `width` of the material that is used, or why there is none.
pub fn lay_out(session: &Mutex<Session>, args: Value) -> Result<Value, String> {
    let args: Args = serde_json::from_value(args).map_err(|e| format!("bad arguments: {e}"))?;
    let settings = Settings {
        width: args.width,
        length: args.length,
        along: match args.along {
            AxisArg::X => Axis::Horizontal,
            AxisArg::Y => Axis::Vertical,
        },
        edge: args.edge,
        gap: args.gap,
        pieces: args.pieces,
        turn: match args.turn {
            TurnArg::Not => Turn::Not,
            TurnArg::Half => Turn::Half,
            TurnArg::Quarter => Turn::Quarter,
            TurnArg::Freely => Turn::Freely,
        },
        goal: match args.goal {
            GoalArg::Area => Goal::Area,
            GoalArg::Length => Goal::Length,
        },
        seconds: args.seconds,
    };
    let ids: Vec<ObjectId> = args.ids.into_iter().map(ObjectId).collect();
    let cancelled = Arc::new(AtomicBool::new(false));
    if let Some(before) = RUNNING.lock().unwrap().replace(cancelled.clone()) {
        before.store(true, Ordering::Relaxed);
    }

    let (document, revision) = {
        let session = session.lock().unwrap();
        (session.document().clone(), session.revision())
    };
    let ids = nest::with_inside(&document, &ids);
    let parts = nest::parts(&document, &ids, args.together);
    let mut layout = match nest::nest(&parts, &settings, &cancelled) {
        Ok(layout) => layout,
        Err(error) => return Ok(reason(error)),
    };
    // y of a drawing grows down, so a material with its bottom at the origin lies at negative y.
    let (width, height) = match settings.along {
        Axis::Horizontal => (layout.length, layout.width),
        Axis::Vertical => (layout.width, layout.length),
    };
    let shift = args.corner.shift(width, height);
    for (_, matrix) in &mut layout.places {
        *matrix = shift * *matrix;
    }

    let mut session = session.lock().unwrap();
    // Asked under the lock, as `cancel` does: a layout is not used after the user has cancelled it.
    if cancelled.load(Ordering::Relaxed) {
        return Ok(reason(Error::Cancelled));
    }
    if session.revision() != revision {
        return Ok(refused(
            "The drawing has changed meanwhile, so the layout was thrown away.",
            None,
            &[],
        ));
    }
    let (command, copies) = nest::command(session.editor(), &parts, &layout);
    // All of the layout is selected, the parts that were there and the copies.
    let mut laid: Vec<ObjectId> = parts.iter().flat_map(|part| part.objects.clone()).collect();
    laid.extend(copies);
    let mut change = session.apply(command, &laid)?;
    change["length"] = json!(layout.length);
    change["width"] = json!(layout.width);
    Ok(change)
}

/// The nesting that runs gives no layout any more. It may take a moment to stop, and nobody waits for it.
pub fn cancel(session: &Mutex<Session>) {
    let _session = session.lock().unwrap();
    if let Some(running) = RUNNING.lock().unwrap().take() {
        running.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Dialogs;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    struct NoDialogs;
    impl Dialogs for NoDialogs {
        fn open_path(&self) -> Option<PathBuf> {
            None
        }
        fn save_path(&self, _: Option<&Path>) -> Option<PathBuf> {
            None
        }
        fn print_path(&self) -> Option<PathBuf> {
            None
        }
        fn discard_changes(&self) -> bool {
            true
        }
    }

    /// The tests share what runs now, so they come one after another.
    static ONE: Mutex<()> = Mutex::new(());

    /// A plate of 40 x 20 mm with a hole.
    fn plate() -> Mutex<Session> {
        let mut session = Session::default();
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="60mm" height="60mm" viewBox="0 0 60 60">
            <g id="cut"><path d="M 5 5 H 45 V 25 H 5 Z"/><path d="M 10 10 H 15 V 15 H 10 Z"/></g></svg>"#;
        run(&mut session, "doc.import_svg", json!({ "svg": svg }));
        Mutex::new(session)
    }

    fn run(session: &mut Session, command: &str, args: Value) -> Value {
        session.handle(command, args, &NoDialogs).unwrap().unwrap()
    }

    fn ids(session: &Mutex<Session>) -> Vec<u64> {
        let session = session.lock().unwrap();
        session.document().objects.iter().map(|o| o.id.0).collect()
    }

    fn args(session: &Mutex<Session>, patch: Value) -> Value {
        let mut args = json!({
            "ids": ids(session), "width": 100.0, "length": null, "along": "x", "corner": { "right": false, "bottom": true }, "edge": 5.0, "gap": 2.0,
            "pieces": 3, "turn": "quarter", "goal": "length", "together": false, "seconds": 0.5,
        });
        for (key, value) in patch.as_object().unwrap() {
            args[key] = value.clone();
        }
        args
    }

    #[test]
    fn the_layout_lies_at_its_corner_of_the_material_and_is_one_step_of_undo() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        for (along, right, bottom) in [
            ("x", false, true),
            ("y", false, true),
            ("y", true, true),
            ("x", true, false),
        ] {
            let session = plate();
            let before = session.lock().unwrap().document().clone();

            let change = lay_out(
                &session,
                args(
                    &session,
                    json!({ "along": along, "corner": { "right": right, "bottom": bottom } }),
                ),
            )
            .unwrap();

            let length = change["length"].as_f64().unwrap();
            assert!((30.0..80.0).contains(&length), "{length}");
            assert_eq!(change["created"].as_array().unwrap().len(), 6);
            let mut session = session.lock().unwrap();
            assert_eq!(session.document().objects.len(), 6);
            let width = change["width"].as_f64().unwrap();
            assert!(width <= 100.1, "{width}");
            let (x, y) = if along == "x" {
                (length, width)
            } else {
                (width, length)
            };
            for object in &session.document().objects {
                let b = doc::object_bounds(object).unwrap();
                let (x0, y0) = (if right { -x } else { 0.0 }, if bottom { -y } else { 0.0 });
                let free = b.x0 > x0 + 4.9
                    && b.x1 < x0 + x - 4.9
                    && b.y0 > y0 + 4.9
                    && b.y1 < y0 + y - 4.9;
                assert!(free, "{along} {right} {bottom}: {b:?}");
            }
            run(&mut session, "doc.undo", Value::Null);
            assert_eq!(session.document(), &before);
        }
    }

    #[test]
    fn a_part_that_is_selected_takes_its_hole_with_it() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let session = plate();
        let all = ids(&session);
        let patch = json!({ "ids": [all[0]], "pieces": 1 });
        let change = lay_out(&session, args(&session, patch)).unwrap();
        // Both moved, and both are selected then.
        assert_eq!(change["changed"].as_array().unwrap().len(), 2);
        assert_eq!(change["created"], json!(all));
    }

    #[test]
    fn what_does_not_fit_is_refused_and_nothing_moves() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let session = plate();
        let revision = session.lock().unwrap().revision();

        let answer = lay_out(&session, args(&session, json!({ "width": 25.0 }))).unwrap();
        assert_eq!(answer["refused"]["ids"], json!(ids(&session)));
        let answer = lay_out(
            &session,
            args(&session, json!({ "length": 30.0, "pieces": 9 })),
        )
        .unwrap();
        let detail = answer["refused"]["detail"].as_str().unwrap();
        assert!(detail.ends_with(" mm"), "{detail}");
        let answer = lay_out(&session, args(&session, json!({ "ids": [] }))).unwrap();
        assert!(
            answer["refused"]["text"]
                .as_str()
                .unwrap()
                .contains("nothing")
        );

        assert_eq!(session.lock().unwrap().revision(), revision);
        assert!(lay_out(&session, json!({ "width": 100.0 })).is_err());
    }

    #[test]
    fn a_layout_is_not_used_after_a_change_of_the_drawing_or_a_cancel() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let session = plate();
        let job = args(&session, json!({ "seconds": 1.5 }));
        std::thread::scope(|scope| {
            let work = scope.spawn(|| lay_out(&session, job.clone()).unwrap());
            std::thread::sleep(Duration::from_millis(300));
            // The project is not locked while the solver works.
            let first = ids(&session)[0];
            let move_it = json!({ "ids": [first], "matrix": [1, 0, 0, 1, 1, 0] });
            run(&mut session.lock().unwrap(), "doc.transform", move_it);
            let answer = work.join().unwrap();
            assert!(
                answer["refused"]["text"]
                    .as_str()
                    .unwrap()
                    .contains("changed"),
                "{answer}"
            );
        });

        let revision = session.lock().unwrap().revision();
        std::thread::scope(|scope| {
            let work = scope.spawn(|| lay_out(&session, job.clone()).unwrap());
            std::thread::sleep(Duration::from_millis(300));
            cancel(&session);
            assert_eq!(work.join().unwrap(), json!({ "cancelled": true }));
        });
        assert_eq!(session.lock().unwrap().revision(), revision);
    }
}
