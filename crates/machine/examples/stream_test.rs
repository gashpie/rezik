//! Experiment E3: streams a long synthetic engraving to a GRBL machine and prints
//! how well the receive buffer was kept full.
//!
//! The job is relative motion (`G91`) from wherever the head stands, with the laser
//! dark (`S0`) unless `--power` says otherwise. It moves the head over 20 mm in X
//! and (rows x 0.1 mm) in Y, in the positive direction, so park the head with room.
//! The first `error:N` or a silent machine feeds hold and soft-resets it.
//!
//! cargo run --release -p machine --example stream_test -- --port /dev/ttyUSB0
//!
//! Options (defaults in brackets): --baud [115200] --mode counting|sync [counting]
//! --rx-buffer [128] --lines [20000] --segment mm [0.5] --feed mm/min [3000]
//! --power S [0] --timeout seconds [10]
//!
//! Never raise --rx-buffer above what the machine really has: an overflow loses
//! bytes silently and the machine then executes corrupted G-code.

use machine::stream::{Window, raster_job, stream};
use std::io::{Read, Write};
use std::str::FromStr;
use std::time::Duration;

fn option<T: FromStr>(args: &[String], name: &str, default: T) -> T {
    match args.iter().position(|a| a == name) {
        Some(i) => args
            .get(i + 1)
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(|| panic!("{name} needs a valid value")),
        None => default,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let port_name: String = option(&args, "--port", String::new());
    if port_name.is_empty() {
        eprintln!("usage: stream_test --port PATH [options], see the top of this file");
        std::process::exit(2);
    }
    let baud: u32 = option(&args, "--baud", 115_200);
    let mode: String = option(&args, "--mode", "counting".to_string());
    let rx_buffer: usize = option(&args, "--rx-buffer", 128);
    let lines: usize = option(&args, "--lines", 20_000);
    let segment: f64 = option(&args, "--segment", 0.5);
    let feed: u32 = option(&args, "--feed", 3000);
    let power: u32 = option(&args, "--power", 0);
    let timeout: u64 = option(&args, "--timeout", 10);
    let window = match mode.as_str() {
        "counting" => Window::Counting(rx_buffer),
        "sync" => Window::Synchronous,
        other => panic!("--mode is counting or sync, not {other}"),
    };

    let job = raster_job(lines, segment, feed, power);
    let rows = job.iter().filter(|l| l.starts_with("G1 Y")).count();
    // Row steps are 0.1 mm, every other move is one segment.
    let path_mm = (lines - rows) as f64 * segment + rows as f64 * 0.1;
    println!(
        "job: {} lines, {path_mm:.1} mm of path, {mode} mode",
        job.len()
    );
    println!(
        "the head will move up to 20 mm in X and {:.1} mm in Y from where it stands, S{power}",
        rows as f64 * 0.1
    );
    print!("type yes to start: ");
    std::io::stdout().flush().unwrap();
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer).unwrap();
    if answer.trim() != "yes" {
        println!("not started");
        return;
    }

    let mut port = serialport::new(&port_name, baud)
        .timeout(Duration::from_secs(timeout))
        .open()
        .unwrap_or_else(|e| panic!("cannot open {port_name}: {e}"));
    // Opening the port may reset the board. Let it boot, drop the banner, then
    // check that it answers.
    std::thread::sleep(Duration::from_secs(2));
    port.clear(serialport::ClearBuffer::Input).unwrap();
    port.write_all(b"\n").unwrap();
    let mut seen = String::new();
    let mut byte = [0u8];
    while !seen.contains("ok") {
        port.read_exact(&mut byte)
            .unwrap_or_else(|e| panic!("the machine does not answer: {e}"));
        seen.push(byte[0] as char);
    }

    match stream(&mut port, &job, window) {
        Ok(r) => {
            let secs = r.elapsed.as_secs_f64();
            let ideal = path_mm / (feed as f64 / 60.0);
            println!("done, no errors");
            println!("replies      {} of {}", r.oks, r.lines);
            println!("time         {secs:.1} s (motion alone would take about {ideal:.1} s)");
            println!("rate         {:.0} lines/s", r.lines as f64 / secs);
            println!(
                "in flight    max {} bytes, mean {:.1} bytes",
                r.max_in_flight, r.mean_in_flight
            );
            if let Window::Counting(n) = window {
                println!(
                    "buffer fill  mean {:.0} % of {n} bytes",
                    100.0 * r.mean_in_flight / n as f64
                );
            }
            println!("the machine may still be moving for a few seconds");
        }
        Err(e) => {
            eprintln!("FAILED: {e}\nfeed hold and soft reset were sent");
            std::process::exit(1);
        }
    }
}
