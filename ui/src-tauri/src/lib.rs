mod commands;

use std::time::Duration;

/// How long the smoke test waits for the UI before it gives up.
const SMOKE_TIMEOUT: Duration = Duration::from_secs(30);

pub fn run() {
    if commands::smoke_mode() {
        // Exit with code 2 when the UI never answers, so that a test cannot hang.
        std::thread::spawn(|| {
            std::thread::sleep(SMOKE_TIMEOUT);
            eprintln!("smoke test: the UI did not answer in time");
            std::process::exit(2);
        });
    }
    tauri::Builder::default()
        .on_page_load(|_webview, payload| {
            if commands::smoke_mode() {
                eprintln!("smoke: page {:?} {}", payload.event(), payload.url());
            }
        })
        .invoke_handler(tauri::generate_handler![commands::core_call])
        .run(tauri::generate_context!())
        .expect("error while running Vojeto");
}
