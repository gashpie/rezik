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
//! --power S [0] --timeout seconds [10] --unlock
//! --probe  only listen and send `\n`, `?` and `$I`, print the raw answers, move nothing
//! --send TEXT  with --probe, also send TEXT (`\n`, `\r`, `\xNN` allowed), repeatable
//!
//! A machine in alarm is not touched unless --unlock is given, which sends `$X`.
//!
//! Never raise --rx-buffer above what the machine really has: an overflow loses
//! bytes silently and the machine then executes corrupted G-code.

use machine::stream::{PrepareError, Window, prepare, raster_job, stream};
use std::io::{ErrorKind, Write};
use std::str::FromStr;
use std::time::{Duration, Instant};

fn option<T: FromStr>(args: &[String], name: &str, default: T) -> T {
    match args.iter().position(|a| a == name) {
        Some(i) => args
            .get(i + 1)
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(|| panic!("{name} needs a valid value")),
        None => default,
    }
}

/// Everything the machine sends for `seconds`, as text.
fn collect(port: &mut dyn serialport::SerialPort, seconds: u64) -> String {
    let end = Instant::now() + Duration::from_secs(seconds);
    let mut text = Vec::new();
    let mut buf = [0u8; 256];
    while Instant::now() < end {
        match port.read(&mut buf) {
            Ok(n) => text.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == ErrorKind::TimedOut => {}
            Err(e) => {
                println!("read failed: {e}");
                break;
            }
        }
    }
    String::from_utf8_lossy(&text).into_owned()
}

/// Turns `\n`, `\r` and `\xNN` in a command given on the command line into bytes.
fn unescape(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.extend(c.to_string().into_bytes());
            continue;
        }
        match chars.next() {
            Some('n') => out.push(b'\n'),
            Some('r') => out.push(b'\r'),
            Some('x') => {
                let hex: String = chars.by_ref().take(2).collect();
                out.push(u8::from_str_radix(&hex, 16).expect("\\x needs two hex digits"));
            }
            other => panic!("unknown escape \\{other:?}"),
        }
    }
    out
}

/// `--probe`: shows what the machine says on its own and to the read-only commands
/// `\n`, `?` and `$I`, then to every `--send TEXT` in order (it sends what you give it,
/// so choose commands that are safe). The text is printed with its escapes.
fn probe(port_name: &str, baud: u32, extra: &[Vec<u8>]) {
    let mut port = serialport::new(port_name, baud)
        .timeout(Duration::from_millis(200))
        .open()
        .unwrap_or_else(|e| panic!("cannot open {port_name}: {e}"));
    std::thread::sleep(Duration::from_secs(2));
    println!("listening for 3 s, nothing is sent:");
    println!("{:?}", collect(&mut *port, 3));
    for command in ["\n", "?", "$I\n"] {
        port.write_all(command.as_bytes()).unwrap();
        println!("sent {command:?}, received for 2 s:");
        println!("{:?}", collect(&mut *port, 2));
    }
    for command in extra {
        port.write_all(command).unwrap();
        println!(
            "sent {:?}, received for 2 s:",
            String::from_utf8_lossy(command)
        );
        println!("{:?}", collect(&mut *port, 2));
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
    if args.iter().any(|a| a == "--probe") {
        let extra: Vec<Vec<u8>> = args
            .windows(2)
            .filter(|w| w[0] == "--send")
            .map(|w| unescape(&w[1]))
            .collect();
        probe(&port_name, baud, &extra);
        return;
    }
    let mode: String = option(&args, "--mode", "counting".to_string());
    let rx_buffer: usize = option(&args, "--rx-buffer", 128);
    let lines: usize = option(&args, "--lines", 20_000);
    let segment: f64 = option(&args, "--segment", 0.5);
    let feed: u32 = option(&args, "--feed", 3000);
    let power: u32 = option(&args, "--power", 0);
    let timeout: u64 = option(&args, "--timeout", 10);
    let unlock = args.iter().any(|a| a == "--unlock");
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
    // Opening the port may reset the board. Let it boot and drop the banner.
    std::thread::sleep(Duration::from_secs(2));
    port.clear(serialport::ClearBuffer::Input).unwrap();
    match prepare(&mut port, unlock) {
        Ok(status) => println!("status: {status}"),
        Err(e @ (PrepareError::Alarm(_) | PrepareError::Door(_))) => {
            eprintln!(
                "{e}.\nCheck that the head is free, then run again with --unlock to send $X\n\
                 and a soft reset as needed, or fix it yourself."
            );
            std::process::exit(1);
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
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
