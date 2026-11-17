mod commands;

use std::time::Duration;

/// How long a test mode waits for the UI before it gives up: a smoke test is quick, the
/// canvas experiment takes a couple of minutes.
fn timeout(mode: &str) -> Duration {
    if mode.starts_with("bench") {
        Duration::from_secs(600)
    } else {
        Duration::from_secs(30)
    }
}

pub fn run() {
    if let Some(mode) = commands::mode() {
        // Exit with code 2 when the UI never finishes, so that a test cannot hang.
        std::thread::spawn(move || {
            std::thread::sleep(timeout(&mode));
            eprintln!("smoke test: the UI did not answer in time");
            std::process::exit(2);
        });
    }
    tauri::Builder::default()
        .on_page_load(|_webview, payload| {
            if commands::mode().is_some() {
                eprintln!("smoke: page {:?} {}", payload.event(), payload.url());
            }
        })
        .invoke_handler(tauri::generate_handler![commands::core_call])
        .run(tauri::generate_context!())
        .expect("error while running Vojeto");
}
