mod calibration;
mod commands;
mod graphics;
mod session;

use server::config::Config;
use std::path::PathBuf;
use std::time::Duration;
use tauri::Manager;

/// How long a test mode waits for the UI before it gives up: a smoke test is quick, the
/// canvas experiment takes a couple of minutes.
fn timeout(mode: &str) -> Duration {
    if mode.starts_with("bench") {
        Duration::from_secs(600)
    } else {
        Duration::from_secs(30)
    }
}

/// The configuration of the server from the text of the file, if there is one. In a test mode
/// the machine is a fake one, whatever the file says, so that a test never opens a serial port.
/// A key that is not known is ignored; any other mistake is an error.
fn build_config(file: Option<&str>, test_mode: bool) -> Result<Config, String> {
    let mut config = match file {
        Some(text) => Config::from_toml(text).map_err(|e| e.to_string())?,
        None => Config::default(),
    };
    if test_mode {
        config.fake = true;
    }
    Ok(config)
}

/// `REZIK_CONFIG`, or `rezik.toml` in the configuration folder of the application.
fn config_path(app: &tauri::App) -> Option<PathBuf> {
    std::env::var_os("REZIK_CONFIG")
        .map(PathBuf::from)
        .or_else(|| {
            app.path()
                .app_config_dir()
                .ok()
                .map(|dir| dir.join("rezik.toml"))
        })
}

/// Reads the file if it exists (a missing default file is no mistake, a missing `REZIK_CONFIG`
/// is) and starts the server on a free port of the loopback address. A file with a mistake does
/// not stop the application: it starts with the default settings, does not write the file, and
/// the UI shows the mistake.
fn start_server(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let explicit = std::env::var_os("REZIK_CONFIG").is_some();
    let test_mode = commands::mode().is_some();
    let path = config_path(app);
    let text = match &path {
        Some(path) if explicit || path.exists() => {
            Some(std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display())))
        }
        _ => None,
    };
    let loaded = text
        .transpose()
        .and_then(|text| build_config(text.as_deref(), test_mode));
    let config = match loaded {
        // Settings changed in the application go back into the file. A test run never writes one.
        Ok(mut config) => {
            if !test_mode {
                config.file = path;
            }
            config
        }
        Err(mistake) => {
            eprintln!("configuration: {mistake}");
            commands::set_config_problem(mistake);
            build_config(None, test_mode)?
        }
    };
    let (address, _task) = tauri::async_runtime::block_on(server::serve(config))?;
    eprintln!("server: listening on {address}");
    commands::set_server_address(address);
    Ok(())
}

pub fn run() {
    // Before any thread: it may set a variable of the environment.
    graphics::apply();
    if let Some(mode) = commands::mode() {
        // Exit with code 2 when the UI never finishes, so that a test cannot hang.
        std::thread::spawn(move || {
            std::thread::sleep(timeout(&mode));
            eprintln!("smoke test: the UI did not answer in time");
            std::process::exit(2);
        });
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        // A server that does not start leaves the window open, and the UI says why.
        .setup(|app| {
            if let Err(failure) = start_server(app) {
                eprintln!("server: {failure}");
                commands::set_server_failure(failure.to_string());
            }
            Ok(())
        })
        // Work that is not saved is not lost by closing the window: the user is asked first.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && commands::mode().is_none()
                && commands::is_dirty()
            {
                api.prevent_close();
                let window = window.clone();
                commands::ask_to_discard(window.app_handle()).show(move |discard| {
                    if discard {
                        let _ = window.destroy();
                    }
                });
            }
        })
        .on_page_load(|_webview, payload| {
            if commands::mode().is_some() {
                eprintln!("smoke: page {:?} {}", payload.event(), payload.url());
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::core_call,
            commands::core_call_bytes
        ])
        .run(tauri::generate_context!())
        .expect("error while running Rezik");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_file_the_server_has_the_careful_defaults() {
        let config = build_config(None, false).unwrap();

        assert!(config.listen.ip().is_loopback());
        assert!(!config.fake);
    }

    #[test]
    fn a_file_is_read_and_a_test_mode_makes_the_machine_fake() {
        let file = "[machine.profile]\ninvert_y = true";

        let normal = build_config(Some(file), false).unwrap();
        assert!(normal.machine().profile.invert_y && !normal.fake);

        let test = build_config(Some(file), true).unwrap();
        assert!(test.machine().profile.invert_y && test.fake);
    }

    #[test]
    fn an_unknown_key_is_ignored_and_a_wrong_value_is_a_mistake() {
        assert!(build_config(Some("[[machines]]\nplay_x = 0.0"), false).is_ok());
        assert!(build_config(Some("fake = \"yes\""), false).is_err());
        assert!(build_config(Some("listen = \"0.0.0.0:80\""), false).is_err());
    }
}
