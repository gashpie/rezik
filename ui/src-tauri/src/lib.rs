mod backup;
mod calibration;
mod commands;
mod fonts;
mod graphics;
mod material_test;
mod nesting;
mod session;

use std::time::Duration;
use tauri::Manager;

/// How long a test mode waits for the UI before it gives up. The steps of the smoke test have limits of
/// their own; the first start of WebView2 alone took 24 s in CI. The canvas experiment takes a couple of minutes.
fn timeout(mode: &str) -> Duration {
    if mode.starts_with("bench") {
        Duration::from_secs(600)
    } else {
        Duration::from_secs(120)
    }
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
        // Work that is not saved is not lost by closing the window: the user is asked first.
        .setup(|app| {
            commands::start_backup(app.path().app_data_dir());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                commands::end_backup();
            }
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
