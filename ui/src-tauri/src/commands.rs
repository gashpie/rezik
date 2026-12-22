//! The commands of the desktop shell: they hand every call of the UI to the core.

use crate::session::{Dialogs, Session};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, OnceLock};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

/// Where the server of this application listens. It is set once, when the server has started.
static SERVER: OnceLock<SocketAddr> = OnceLock::new();

/// Why the server did not start, for the notice of the UI.
static SERVER_FAILURE: OnceLock<String> = OnceLock::new();

pub fn set_server_failure(failure: String) {
    let _ = SERVER_FAILURE.set(failure);
}

/// The editor of the one open project.
static SESSION: LazyLock<Mutex<Session>> = LazyLock::new(|| Mutex::new(Session::default()));

/// The texts of the dialogs that the core opens, in the language of the UI, which gives them with
/// `app.texts`. A text that is not given is shown in English.
static TEXTS: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// What was wrong with the configuration file, which was then not used.
static CONFIG_PROBLEM: OnceLock<String> = OnceLock::new();

pub fn set_config_problem(problem: String) {
    let _ = CONFIG_PROBLEM.set(problem);
}

/// Remembers where the server listens, for the command `server.address`.
pub fn set_server_address(address: SocketAddr) {
    let _ = SERVER.set(address);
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
        if let Some(result) = SESSION.lock().unwrap().handle(command, args, dialogs) {
            return result;
        }
        return Err(format!("unknown command {command}"));
    }
    match command {
        // The cuts, the time and the idle layers of a job of the mill.
        "cam.mill_preview" => SESSION.lock().unwrap().mill_preview(&args),
        "server.address" => match SERVER.get() {
            Some(address) => Ok(json!(format!("ws://{address}/ws"))),
            None => Err(format!(
                "the server has not started: {}",
                SERVER_FAILURE
                    .get()
                    .map_or("unknown reason", |f| f.as_str())
            )),
        },
        "app.config_problem" => Ok(json!(CONFIG_PROBLEM.get())),
        "app.texts" => {
            let texts: HashMap<String, String> =
                serde_json::from_value(args.get("texts").cloned().unwrap_or_default())
                    .map_err(|e| format!("bad arguments: {e}"))?;
            *TEXTS.lock().unwrap() = texts;
            Ok(Value::Null)
        }
        "app.mode" => Ok(json!(mode())),
        "app.about" => Ok(json!({
            "version": env!("CARGO_PKG_VERSION"),
            "licence": env!("CARGO_PKG_LICENSE"),
        })),
        "calibration.pattern" => Ok(crate::calibration::pattern()),
        "calibration.solve" => crate::calibration::solve(args),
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
        "cam.plan" => SESSION.lock().unwrap().plan(&args),
        // The test pattern of the calibration guide, which is not part of the project.
        "calibration.toolpath" => crate::calibration::toolpath(args),
        // The same pattern engraved by a mill.
        "calibration.mill_toolpath" => crate::calibration::mill_toolpath(args),
        // The test of the feed of a plotter.
        "calibration.feed_test" => crate::calibration::feed_test(args),
        other => Err(format!("unknown command {other}")),
    }
}

/// The mode the shell runs in, from `REZIK_MODE`: `smoke` (the test of CI), `bench` or
/// `bench:N` (the canvas experiment, N seconds per phase). Without it the UI does nothing special.
pub fn mode() -> Option<String> {
    std::env::var("REZIK_MODE")
        .ok()
        .filter(|mode| !mode.is_empty())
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
    if mode().is_some() {
        dispatch(&command, args, &TestDialogs)
    } else {
        dispatch(&command, args, &NativeDialogs(app))
    }
}

/// The command the UI calls for an answer in bytes.
#[tauri::command]
pub fn core_call_bytes(command: String, args: Value) -> Result<tauri::ipc::Response, String> {
    if mode().is_some() {
        eprintln!("smoke: the UI called {command}");
    }
    dispatch_bytes(&command, args).map(tauri::ipc::Response::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_of_the_server_is_a_websocket_url_once_it_has_started() {
        // One test, because the address can be set only once in a process.
        assert!(
            dispatch("server.address", Value::Null, &TestDialogs)
                .unwrap_err()
                .contains("not started")
        );

        set_server_address("127.0.0.1:4321".parse().unwrap());

        assert_eq!(
            dispatch("server.address", Value::Null, &TestDialogs).unwrap(),
            json!("ws://127.0.0.1:4321/ws")
        );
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
