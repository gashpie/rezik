//! The commands of the desktop shell: they hand every call of the UI to the core.

use crate::backup::Backup;
use crate::session::{Answers, Dialogs, Session};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, OnceLock};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

/// The editor of the one open project.
pub(crate) static SESSION: LazyLock<Mutex<Session>> =
    LazyLock::new(|| Mutex::new(Session::default()));

/// The texts of the dialogs that the core opens, in the language of the UI, which gives them with
/// `app.texts`. A text that is not given is shown in English.
static TEXTS: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// The copy of the project against a crash, or why there is none. A test mode has none.
static BACKUP: OnceLock<Result<Backup, String>> = OnceLock::new();

pub fn start_backup(dir: tauri::Result<PathBuf>) {
    if mode().is_none() {
        let backup = dir
            .map_err(|e| e.to_string())
            .and_then(|dir| Backup::start(&dir.join("unsaved")));
        let _ = BACKUP.set(backup);
    }
}

/// The program ends as it should, with the work saved or thrown away.
pub fn end_backup() {
    if let Some(Ok(backup)) = BACKUP.get() {
        backup.end();
    }
}

fn dispatch_backup(command: &str, dialogs: &dyn Dialogs) -> Result<Value, String> {
    let Some(backup) = BACKUP.get() else {
        return Ok(Value::Null);
    };
    let backup = backup.as_ref().map_err(Clone::clone)?;
    match command {
        "backup.last" => Ok(backup.last()),
        "backup.write" => backup.write(&SESSION).map(|()| Value::Null),
        // What was drawn since the start is not saved either.
        "backup.restore" if is_dirty() && !dialogs.discard_changes() => {
            Ok(json!({ "cancelled": true }))
        }
        "backup.restore" => backup.restore(&SESSION),
        "backup.forget" => backup.forget().map(|()| Value::Null),
        other => Err(format!("unknown command {other}")),
    }
}

/// The open project has changes that are not saved.
pub fn is_dirty() -> bool {
    SESSION.lock().unwrap().is_dirty()
}

pub fn text(english: &str) -> String {
    TEXTS
        .lock()
        .unwrap()
        .get(english)
        .cloned()
        .unwrap_or_else(|| english.to_string())
}

/// Runs a command of the core and returns its answer as JSON. It has no window in it, so it
/// can be tested on its own; the dialogs are given.
pub fn dispatch(command: &str, args: Value, dialogs: &dyn Dialogs) -> Result<Value, String> {
    if command.starts_with("doc.") || command.starts_with("project.") {
        let answers = Answers::ask(command, &args, &SESSION, dialogs);
        if let Some(result) = SESSION.lock().unwrap().handle(command, args, &answers) {
            return result;
        }
        return Err(format!("unknown command {command}"));
    }
    match command {
        _ if command.starts_with("text.") => crate::fonts::dispatch(command, args),
        _ if command.starts_with("backup.") => dispatch_backup(command, dialogs),
        // The cuts, the time and the idle layers of a job of the mill.
        // It is made after every change, so the next one does not wait for it.
        "cam.mill_preview" => {
            let document = SESSION.lock().unwrap().document().clone();
            crate::session::mill_preview(&document, &args)
        }
        // What the beam of a laser burns on the layers that say how wide it is.
        "cam.burned" => {
            let document = SESSION.lock().unwrap().document().clone();
            let lines = cam::burned(&document).into_iter();
            Ok(lines
                .map(|line| json!({ "kerf": line.kerf, "points": line.points }))
                .collect())
        }
        "nest.lay_out" => crate::nesting::lay_out(&SESSION, args),
        "nest.cancel" => {
            crate::nesting::cancel(&SESSION);
            Ok(Value::Null)
        }
        "app.server" => test_server(mode(), std::env::var("REZIK_SERVER").ok()),
        "app.texts" => {
            let texts: HashMap<String, String> =
                serde_json::from_value(args.get("texts").cloned().unwrap_or_default())
                    .map_err(|e| format!("bad arguments: {e}"))?;
            *TEXTS.lock().unwrap() = texts;
            Ok(Value::Null)
        }
        "app.computer_name" => {
            let ip = args.get("ip").and_then(Value::as_str).unwrap_or_default();
            Ok(json!(computer_name(ip)))
        }
        "app.mode" => Ok(json!(mode())),
        "app.about" => Ok(json!({
            "version": env!("CARGO_PKG_VERSION"),
            "licence": env!("CARGO_PKG_LICENSE"),
        })),
        "calibration.pattern" => Ok(crate::calibration::pattern()),
        "calibration.solve" => crate::calibration::solve(args),
        // The grid of squares for the test of a material.
        "material.grid" => crate::material_test::grid(args),
        "app.report" => {
            if mode().is_none() {
                return Err("app.report is only available in a test mode".to_string());
            }
            let text = args
                .get("text")
                .and_then(Value::as_str)
                .ok_or("bad arguments: text is missing")?;
            println!("{text}");
            Ok(Value::Null)
        }
        other => Err(format!("unknown command {other}")),
    }
}

/// Runs a command of the core whose answer is bytes. They go to the UI as they are, and not as
/// a list of numbers in JSON.
pub fn dispatch_bytes(command: &str, args: Value) -> Result<Vec<u8>, String> {
    match command {
        // The pixels of an image of the open project.
        "doc.image" => SESSION.lock().unwrap().image_pixels(&args),
        // The toolpath of the open project.
        "cam.plan" => {
            let document = SESSION.lock().unwrap().document().clone();
            Session::of(document).plan(&args)
        }
        // The test pattern of the calibration guide, which is not part of the project.
        "calibration.toolpath" => crate::calibration::toolpath(args),
        // The same pattern engraved by a mill.
        "calibration.mill_toolpath" => crate::calibration::mill_toolpath(args),
        // The test of the feed of a plotter.
        "calibration.feed_test" => crate::calibration::feed_test(args),
        "material.grid_toolpath" => crate::material_test::grid_toolpath(args),
        "material.kerf_toolpath" => crate::material_test::kerf_toolpath(args),
        other => Err(format!("unknown command {other}")),
    }
}

/// The name that the network has for the computer with this address, as the system finds it (DNS, `/etc/hosts`).
/// It may take seconds when nothing answers.
fn computer_name(ip: &str) -> Option<String> {
    let ip: std::net::IpAddr = ip.trim_matches(['[', ']']).parse().ok()?;
    let name = dns_lookup::lookup_addr(&ip).ok()?;
    let name = name.trim_end_matches('.');
    // The system gives the address back when it knows no name.
    (!name.is_empty() && name.parse::<std::net::IpAddr>().is_err()).then(|| name.to_string())
}

/// The mode the shell runs in, from `REZIK_MODE`: `smoke` (the test of CI), `bench` or
/// `bench:N` (the canvas experiment, N seconds per phase). Without it the UI does nothing special.
pub fn mode() -> Option<String> {
    std::env::var("REZIK_MODE")
        .ok()
        .filter(|mode| !mode.is_empty())
}

/// The address of the server that a test works with, `REZIK_SERVER`. A test mode without one is an
/// error: the UI would take the server of this computer, which has a real machine.
fn test_server(mode: Option<String>, address: Option<String>) -> Result<Value, String> {
    match (mode, address) {
        (None, _) => Ok(Value::Null),
        (Some(_), Some(address)) => Ok(json!(address)),
        (Some(_), None) => Err("a test needs REZIK_SERVER, see scripts/smoke.sh".to_string()),
    }
}

/// Where a test mode saves and opens its project, as if the user had chosen it.
pub fn test_project_path() -> PathBuf {
    std::env::temp_dir().join(format!("rezik-test-{}.rezik", std::process::id()))
}

/// The answers of a test mode: always the same file, and work may be thrown away.
struct TestDialogs;

impl Dialogs for TestDialogs {
    fn open_path(&self) -> Option<PathBuf> {
        Some(test_project_path())
    }
    fn save_path(&self, _: Option<&Path>) -> Option<PathBuf> {
        Some(test_project_path())
    }
    fn print_path(&self) -> Option<PathBuf> {
        Some(test_project_path().with_extension("svg"))
    }
    fn discard_changes(&self) -> bool {
        true
    }
}

/// The native dialogs. They block, so they are used only from an async command, which does not
/// run on the main thread.
struct NativeDialogs(tauri::AppHandle);

const EXTENSION: &str = "rezik";
/// Projects saved before the project was renamed.
const OLD_EXTENSION: &str = "vojeto";

impl Dialogs for NativeDialogs {
    fn open_path(&self) -> Option<PathBuf> {
        self.0
            .dialog()
            .file()
            .set_title(text("Open project"))
            .add_filter(text("Rezik project"), &[EXTENSION, OLD_EXTENSION])
            .blocking_pick_file()
            .and_then(|path| path.into_path().ok())
    }

    fn save_path(&self, suggested: Option<&Path>) -> Option<PathBuf> {
        let mut dialog = self
            .0
            .dialog()
            .file()
            .set_title(text("Save project"))
            .add_filter(text("Rezik project"), &[EXTENSION]);
        match suggested {
            Some(path) => {
                if let Some(dir) = path.parent() {
                    dialog = dialog.set_directory(dir);
                }
                if let Some(name) = path.file_name() {
                    dialog = dialog.set_file_name(name.to_string_lossy());
                }
            }
            None => dialog = dialog.set_file_name(format!("project.{EXTENSION}")),
        }
        let path = dialog.blocking_save_file()?.into_path().ok()?;
        // The extension is added when the user leaves it out.
        Some(if path.extension().is_some() {
            path
        } else {
            path.with_extension(EXTENSION)
        })
    }

    fn print_path(&self) -> Option<PathBuf> {
        let path = self
            .0
            .dialog()
            .file()
            .set_title(text("Save the sheet for the printer"))
            .add_filter("SVG", &["svg"])
            .set_file_name("print.svg")
            .blocking_save_file()?
            .into_path()
            .ok()?;
        Some(if path.extension().is_some() {
            path
        } else {
            path.with_extension("svg")
        })
    }

    fn discard_changes(&self) -> bool {
        ask_to_discard(&self.0).blocking_show()
    }
}

/// The question whether to throw away the work that is not saved.
pub fn ask_to_discard(
    app: &tauri::AppHandle,
) -> tauri_plugin_dialog::MessageDialogBuilder<tauri::Wry> {
    app.dialog()
        .message(text(
            "The project has changes that are not saved. Throw them away?",
        ))
        .title(text("Changes that are not saved"))
        .buttons(MessageDialogButtons::OkCancelCustom(
            text("Throw away"),
            text("Cancel"),
        ))
}

/// The command the UI calls. It is async, so that it does not run on the main thread, where a
/// blocking dialog would wait for itself. `app.exit` ends the process with a code and exists only
/// for the test modes.
#[tauri::command]
pub async fn core_call(
    app: tauri::AppHandle,
    command: String,
    args: Value,
) -> Result<Value, String> {
    if mode().is_some() {
        eprintln!("smoke: the UI called {command}");
    }
    if command == "app.exit" {
        if mode().is_none() {
            return Err("app.exit is only available in a test mode".to_string());
        }
        let _ = std::fs::remove_file(test_project_path());
        let code = args.get("code").and_then(Value::as_i64).unwrap_or(1);
        app.exit(code as i32);
        return Ok(Value::Null);
    }
    // In a thread of its own: a dialog waits for the user, and a nesting for its solver.
    tauri::async_runtime::spawn_blocking(move || {
        if mode().is_some() {
            dispatch(&command, args, &TestDialogs)
        } else {
            dispatch(&command, args, &NativeDialogs(app))
        }
    })
    .await
    .map_err(|e| format!("the command failed: {e}"))?
}

/// The command the UI calls for an answer in bytes. In a thread of its own as well: a toolpath may take
/// seconds, and Stop has to work meanwhile.
#[tauri::command]
pub async fn core_call_bytes(command: String, args: Value) -> Result<tauri::ipc::Response, String> {
    if mode().is_some() {
        eprintln!("smoke: the UI called {command}");
    }
    tauri::async_runtime::spawn_blocking(move || dispatch_bytes(&command, args))
        .await
        .map_err(|e| format!("the command failed: {e}"))?
        .map(tauri::ipc::Response::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_never_takes_the_server_of_this_computer() {
        let address = || Some("127.0.0.1:4321".to_string());
        let smoke = || Some("smoke".to_string());

        assert_eq!(test_server(None, address()).unwrap(), Value::Null);
        assert_eq!(
            test_server(smoke(), address()).unwrap(),
            json!("127.0.0.1:4321")
        );
        assert!(test_server(smoke(), None).is_err());
    }

    #[test]
    fn the_commands_of_the_editor_reach_the_open_project() {
        let state = dispatch("doc.state", Value::Null, &TestDialogs).unwrap();

        assert_eq!(state["reset"], true);
        assert!(
            dispatch("doc.nothing", Value::Null, &TestDialogs)
                .unwrap_err()
                .contains("unknown command")
        );
    }

    #[test]
    fn the_texts_of_the_dialogs_come_from_the_ui_and_english_is_kept_for_the_rest() {
        let texts = json!({ "texts": { "Open project": "Otvoriť projekt" } });
        dispatch("app.texts", texts, &TestDialogs).unwrap();

        assert_eq!(text("Open project"), "Otvoriť projekt");
        assert_eq!(text("Save project"), "Save project");
    }

    #[test]
    fn about_says_the_version_and_the_licence_of_the_package() {
        let about = dispatch("app.about", Value::Null, &TestDialogs).unwrap();

        assert_eq!(about["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(about["licence"], "MIT OR Apache-2.0");
    }

    #[test]
    fn unknown_command_is_an_error() {
        let error = dispatch("nothing.here", Value::Null, &TestDialogs).unwrap_err();
        assert!(error.contains("unknown command"), "{error}");
        assert!(
            dispatch_bytes("nothing.here", Value::Null)
                .unwrap_err()
                .contains("unknown command")
        );
        // The commands of milestone 2 that read an SVG of the UI are gone: the core has the document.
        assert!(dispatch("svg.import", json!({ "svg": "<svg/>" }), &TestDialogs).is_err());
    }

    #[test]
    fn a_computer_has_a_name_only_when_the_system_knows_one() {
        assert_eq!(computer_name("mill.lan"), None);
        assert_eq!(computer_name(""), None);
        // An address for documentation, which no computer has.
        assert_eq!(computer_name("192.0.2.1"), None);
        // In /etc/hosts of nearly every computer. Which name, or none, is up to it.
        assert_ne!(computer_name("127.0.0.1"), Some("127.0.0.1".to_string()));
    }

    #[test]
    fn mode_follows_the_environment() {
        // Not set in the test run.
        assert_eq!(
            dispatch("app.mode", Value::Null, &TestDialogs).unwrap(),
            Value::Null
        );
    }

    #[test]
    fn a_report_is_only_taken_in_a_test_mode() {
        let error = dispatch("app.report", json!({ "text": "hello" }), &TestDialogs).unwrap_err();

        assert!(error.contains("only available"), "{error}");
    }
}
