//! `rezik-server`: the server as a program of its own, next to the machine.

use server::config::Config;
use server::key;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "rezik-server [key] [--dir FOLDER] [--listen ADDRESS:PORT]

Runs the server of Rezik, which the desktop application connects to.
  key       print the key that the application on another computer asks for
  --dir     the folder of rezik.toml and of the key
  --listen  where to wait for clients, 0.0.0.0:7878 if it is not given";

struct Arguments {
    show_key: bool,
    dir: PathBuf,
    listen: SocketAddr,
}

/// Where the packages keep the files of the server.
fn usual_dir() -> PathBuf {
    match std::env::var_os("ProgramData") {
        Some(data) if cfg!(windows) => PathBuf::from(data).join("rezik"),
        _ => PathBuf::from("/var/lib/rezik"),
    }
}

fn arguments(given: impl Iterator<Item = String>) -> Result<Arguments, String> {
    let mut arguments = Arguments {
        show_key: false,
        dir: usual_dir(),
        listen: SocketAddr::from(([0, 0, 0, 0], 7878)),
    };
    let mut given = given;
    while let Some(argument) = given.next() {
        let mut value = || given.next().ok_or(format!("{argument} needs a value"));
        match argument.as_str() {
            "key" => arguments.show_key = true,
            "--dir" => arguments.dir = value()?.into(),
            "--listen" => {
                arguments.listen = value()?.parse().map_err(|e| format!("--listen: {e}"))?
            }
            _ => return Err(format!("unknown argument {argument}")),
        }
    }
    Ok(arguments)
}

async fn run(arguments: Arguments) -> Result<(), String> {
    let Arguments {
        show_key,
        dir,
        listen,
    } = arguments;
    let failed = |e: std::io::Error| format!("{}: {e}", dir.display());
    if show_key {
        let key = key::read(&dir).map_err(failed)?;
        println!(
            "{}",
            key.ok_or("there is no key yet: it is made when the server first starts")?
        );
        return Ok(());
    }
    let key = key::read_or_make(&dir).map_err(failed)?;
    let config = Config::open(&dir.join("rezik.toml"));
    if let Some(problem) = &config.problem {
        eprintln!("the default settings are used: {problem}");
    }
    let mut server = server::serve(config, listen, &key)
        .await
        .map_err(|e| format!("cannot listen on {listen}: {e}"))?;
    println!("listening on {}", server.address);
    tokio::select! {
        ended = &mut server.task => ended.map_err(|e| e.to_string()),
        () = told_to_end() => {
            server.stop_machine().await;
            Ok(())
        }
    }
}

/// The service is stopped, the computer is switched off, or Ctrl+C was pressed.
async fn told_to_end() {
    #[cfg(unix)]
    let mut end = {
        use tokio::signal::unix::{SignalKind, signal};
        signal(SignalKind::terminate()).expect("the program can wait for SIGTERM")
    };
    #[cfg(windows)]
    let mut end = tokio::signal::windows::ctrl_shutdown()
        .expect("the program can wait for the end of Windows");
    tokio::select! {
        _ = end.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}

// More than one thread also on a board with one core: making a large job holds one for seconds.
#[tokio::main(worker_threads = 4)]
async fn main() -> ExitCode {
    let arguments = match arguments(std::env::args().skip(1)) {
        Ok(arguments) => arguments,
        Err(mistake) => {
            eprintln!("{mistake}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(arguments).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("rezik-server: {failure}");
            ExitCode::FAILURE
        }
    }
}
