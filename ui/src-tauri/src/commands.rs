//! The one command of the desktop shell: it hands every call of the UI to the core.

use serde::Deserialize;
use serde_json::{Value, json};
use toolpath::{Op, Point, Toolpath};

/// Most moves `toolpath.roundtrip` builds, so that a call cannot use up the memory.
const MAX_OPS: usize = 1_000_000;

#[derive(Deserialize)]
struct RoundtripArgs {
    ops: usize,
}

/// Runs a command of the core and returns its answer as JSON. It has no window in it,
/// so it can be tested on its own.
pub fn dispatch(command: &str, args: Value) -> Result<Value, String> {
    match command {
        "toolpath.roundtrip" => {
            let args: RoundtripArgs =
                serde_json::from_value(args).map_err(|e| format!("bad arguments: {e}"))?;
            roundtrip(args.ops)
        }
        "app.mode" => Ok(json!(mode())),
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

/// Builds a toolpath of `ops` moves, saves it and loads it again, with the real
/// toolpath crate. It proves that a call from the UI reaches the core.
fn roundtrip(ops: usize) -> Result<Value, String> {
    if ops > MAX_OPS {
        return Err(format!("at most {MAX_OPS} ops"));
    }
    let toolpath = Toolpath {
        ops: (0..ops)
            .map(|i| Op::Feed {
                to: Point {
                    x: i as f64,
                    y: 0.0,
                    z: 0.0,
                },
                power: 255,
                feed: 1000.0,
            })
            .collect(),
    };
    let bytes = toolpath::to_bytes(&toolpath).map_err(|e| e.to_string())?;
    let loaded = toolpath::from_bytes(&bytes).map_err(|e| e.to_string())?;
    if loaded != toolpath {
        return Err("the toolpath changed in the round trip".to_string());
    }
    Ok(json!({ "ops": loaded.ops.len(), "bytes": bytes.len() }))
}

/// The mode the shell runs in, from `VOJETO_MODE`: `smoke` (the test of CI), `bench` or
/// `bench:N` (the canvas experiment, N seconds per phase). Without it the UI does nothing special.
pub fn mode() -> Option<String> {
    std::env::var("VOJETO_MODE")
        .ok()
        .filter(|mode| !mode.is_empty())
}

/// The command the UI calls. `app.exit` ends the process with a code and exists only for
/// the test modes.
#[tauri::command]
pub fn core_call(app: tauri::AppHandle, command: String, args: Value) -> Result<Value, String> {
    if mode().is_some() {
        eprintln!("smoke: the UI called {command}");
    }
    if command == "app.exit" {
        if mode().is_none() {
            return Err("app.exit is only available in a test mode".to_string());
        }
        let code = args.get("code").and_then(Value::as_i64).unwrap_or(1);
        app.exit(code as i32);
        return Ok(Value::Null);
    }
    dispatch(&command, args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_builds_saves_and_loads_a_toolpath() {
        let answer = dispatch("toolpath.roundtrip", json!({ "ops": 1000 })).unwrap();

        assert_eq!(answer["ops"], 1000);
        assert!(answer["bytes"].as_u64().unwrap() > 1000);
    }

    #[test]
    fn roundtrip_of_an_empty_toolpath_works() {
        let answer = dispatch("toolpath.roundtrip", json!({ "ops": 0 })).unwrap();

        assert_eq!(answer["ops"], 0);
    }

    #[test]
    fn roundtrip_refuses_a_huge_toolpath() {
        let error = dispatch("toolpath.roundtrip", json!({ "ops": 1_000_001 })).unwrap_err();

        assert!(error.contains("at most"), "{error}");
    }

    #[test]
    fn roundtrip_refuses_bad_arguments() {
        let error = dispatch("toolpath.roundtrip", json!({ "ops": "many" })).unwrap_err();

        assert!(error.contains("bad arguments"), "{error}");
    }

    #[test]
    fn unknown_command_is_an_error() {
        let error = dispatch("nothing.here", Value::Null).unwrap_err();

        assert!(error.contains("unknown command"), "{error}");
    }

    #[test]
    fn mode_follows_the_environment() {
        // Not set in the test run.
        assert_eq!(dispatch("app.mode", Value::Null).unwrap(), Value::Null);
    }

    #[test]
    fn a_report_is_only_taken_in_a_test_mode() {
        let error = dispatch("app.report", json!({ "text": "hello" })).unwrap_err();

        assert!(error.contains("only available"), "{error}");
    }
}
