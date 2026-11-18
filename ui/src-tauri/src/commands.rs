//! The one command of the desktop shell: it hands every call of the UI to the core.

use serde::Deserialize;
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::sync::OnceLock;

/// Where the server of this application listens. It is set once, when the server has started.
static SERVER: OnceLock<SocketAddr> = OnceLock::new();

/// Remembers where the server listens, for the command `server.address`.
pub fn set_server_address(address: SocketAddr) {
    let _ = SERVER.set(address);
}

#[derive(Deserialize)]
struct ImportArgs {
    svg: String,
}

#[derive(Deserialize)]
struct PlanArgs {
    svg: String,
    operations: Vec<cam::Operation>,
}

/// Runs a command of the core and returns its answer as JSON. It has no window in it,
/// so it can be tested on its own.
pub fn dispatch(command: &str, args: Value) -> Result<Value, String> {
    match command {
        "server.address" => match SERVER.get() {
            Some(address) => Ok(json!(format!("ws://{address}/ws"))),
            None => Err("the server has not started".to_string()),
        },
        "svg.import" => {
            let args: ImportArgs = parse(args)?;
            import(&args.svg)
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

/// Runs a command of the core whose answer is bytes. They go to the UI as they are, and not as
/// a list of numbers in JSON.
pub fn dispatch_bytes(command: &str, args: Value) -> Result<Vec<u8>, String> {
    match command {
        "cam.plan" => {
            let args: PlanArgs = parse(args)?;
            let paths = geom::svg::import(&args.svg).map_err(|e| e.to_string())?;
            let toolpath = cam::plan(&paths, &args.operations).map_err(|e| e.to_string())?;
            toolpath::to_bytes(&toolpath).map_err(|e| e.to_string())
        }
        other => Err(format!("unknown command {other}")),
    }
}

fn parse<T: serde::de::DeserializeOwned>(args: Value) -> Result<T, String> {
    serde_json::from_value(args).map_err(|e| format!("bad arguments: {e}"))
}

/// The paths of a drawing in millimetres, grouped by layer in the order the layers first
/// appear, for the preview.
fn import(svg: &str) -> Result<Value, String> {
    let paths = geom::svg::import(svg).map_err(|e| e.to_string())?;
    let mut layers: Vec<(String, Vec<Value>)> = Vec::new();
    for path in paths {
        let entry = json!({ "points": path.points, "closed": path.closed });
        match layers.iter_mut().find(|(id, _)| *id == path.layer) {
            Some((_, own)) => own.push(entry),
            None => layers.push((path.layer, vec![entry])),
        }
    }
    let layers: Vec<Value> = layers
        .into_iter()
        .map(|(id, paths)| json!({ "id": id, "paths": paths }))
        .collect();
    Ok(json!({ "layers": layers }))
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

    const SQUARE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="20mm" viewBox="0 0 20 20">
        <g id="outline"><path d="M 5 5 H 15 V 15 H 5 Z"/></g>
        <g id="marks"><path d="M 1 1 L 2 2"/></g></svg>"#;

    fn cut(layer: &str) -> Value {
        json!({ "layer": layer, "operation": "cut", "power_percent": 80, "feed": 600, "passes": 1 })
    }

    #[test]
    fn an_imported_drawing_comes_by_layers_in_millimetres() {
        let answer = dispatch("svg.import", json!({ "svg": SQUARE })).unwrap();

        let layers = answer["layers"].as_array().unwrap();
        let ids: Vec<&str> = layers.iter().map(|l| l["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["outline", "marks"]);
        let square = &layers[0]["paths"][0];
        assert_eq!(square["closed"], true);
        // usvg counts in f32, so the coordinates are right to about a ten-millionth of a mm.
        let points: Vec<[f64; 2]> = serde_json::from_value(square["points"].clone()).unwrap();
        let expected = [[5.0, 5.0], [15.0, 5.0], [15.0, 15.0], [5.0, 15.0]];
        assert_eq!(points.len(), 4);
        for (point, wanted) in points.iter().zip(expected) {
            assert!(
                (point[0] - wanted[0]).abs() < 1e-4 && (point[1] - wanted[1]).abs() < 1e-4,
                "{point:?}"
            );
        }
        assert_eq!(layers[1]["paths"][0]["closed"], false);
    }

    #[test]
    fn a_drawing_that_is_not_svg_is_an_error() {
        assert!(dispatch("svg.import", json!({ "svg": "not svg" })).is_err());
        assert!(
            dispatch("svg.import", json!({}))
                .unwrap_err()
                .contains("bad arguments")
        );
    }

    #[test]
    fn a_plan_is_the_bytes_of_a_toolpath_that_cuts_the_layer() {
        let bytes = dispatch_bytes(
            "cam.plan",
            json!({ "svg": SQUARE, "operations": [cut("outline")] }),
        )
        .unwrap();

        let toolpath = toolpath::from_bytes(&bytes).unwrap();
        let cuts = toolpath
            .ops
            .iter()
            .filter(|op| matches!(op, toolpath::Op::Feed { .. }))
            .count();
        assert_eq!(
            cuts, 4,
            "four sides of the square, and nothing of the layer without an operation"
        );
    }

    #[test]
    fn a_plan_of_a_layer_that_is_not_there_or_with_bad_operations_is_an_error() {
        let unknown = dispatch_bytes(
            "cam.plan",
            json!({ "svg": SQUARE, "operations": [cut("nothing")] }),
        );
        assert!(unknown.unwrap_err().contains("nothing"));

        let bad = dispatch_bytes(
            "cam.plan",
            json!({ "svg": SQUARE, "operations": [{ "layer": "outline" }] }),
        );
        assert!(bad.unwrap_err().contains("bad arguments"));
    }

    #[test]
    fn the_address_of_the_server_is_a_websocket_url_once_it_has_started() {
        // One test, because the address can be set only once in a process.
        assert!(
            dispatch("server.address", Value::Null)
                .unwrap_err()
                .contains("not started")
        );

        set_server_address("127.0.0.1:4321".parse().unwrap());

        assert_eq!(
            dispatch("server.address", Value::Null).unwrap(),
            json!("ws://127.0.0.1:4321/ws")
        );
    }

    #[test]
    fn unknown_command_is_an_error() {
        let error = dispatch("nothing.here", Value::Null).unwrap_err();
        assert!(error.contains("unknown command"), "{error}");
        assert!(
            dispatch_bytes("nothing.here", Value::Null)
                .unwrap_err()
                .contains("unknown command")
        );
        // The old demonstration command is gone.
        assert!(dispatch("toolpath.roundtrip", json!({ "ops": 1 })).is_err());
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
