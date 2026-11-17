//! Streams a whole job to grbl-sim, a simulator of classic GRBL 1.1h, over a
//! virtual serial port made by socat. It is a GPL tool used only as an external
//! program: build it with `scripts/build-grbl-sim.sh` and point `GRBL_SIM` at it.
//! The port is a PTY in the temp folder, never a real serial port.

mod common;

use common::{Conn, stream_counting};
use std::fs::{self, OpenOptions};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const SAMPLE_JOB: &str = include_str!("data/sample.gcode");

/// Kills socat when the test ends, which takes the simulator down with it.
struct Socat(Child);

impl Drop for Socat {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "needs socat and grbl-sim: run scripts/build-grbl-sim.sh and set GRBL_SIM"]
fn whole_job_runs_on_grbl_sim() {
    let sim = std::env::var("GRBL_SIM").expect("set GRBL_SIM to the absolute path of grbl_sim.exe");

    // Reading from the PTY cannot time out, so a hang ends the whole process.
    thread::spawn(|| {
        thread::sleep(Duration::from_secs(120));
        eprintln!("grbl-sim test timed out");
        std::process::exit(1);
    });

    // The simulator keeps its settings in EEPROM.DAT in the working directory,
    // so every run gets an empty directory of its own.
    let dir = std::env::temp_dir().join(format!("vojeto-grbl-sim-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let link = dir.join("tty");
    // stdbuf: the simulator reads with getchar() but checks for input with
    // select(), so with buffered stdin it holds a line back until more arrives.
    let _socat = Socat(
        Command::new("socat")
            .arg(format!("PTY,raw,echo=0,link={}", link.display()))
            .arg(format!("EXEC:stdbuf -i0 -o0 {} -n,pty,raw,echo=0", sim))
            .current_dir(&dir)
            .stdin(Stdio::null())
            .spawn()
            .expect("socat is not installed"),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while !link.exists() {
        assert!(Instant::now() < deadline, "socat did not create the port");
        thread::sleep(Duration::from_millis(50));
    }
    let port = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&link)
        .unwrap();
    let mut conn = Conn { port };

    loop {
        let line = conn.line().expect("simulator closed before its banner");
        if line.starts_with("Grbl 1.1h") {
            break;
        }
    }
    conn.send("$I\n");
    // The last number of [OPT:...] is the receive buffer, 128 bytes.
    assert!(conn.until_ok().contains(&"[OPT:V,15,128]".to_string()));
    let rx_buffer = 128;

    // The defaults (500 mm/min, 10 mm/s^2) would make the job crawl.
    for setting in [
        "$32=1",
        "$110=10000",
        "$111=10000",
        "$112=10000",
        "$120=1000",
        "$121=1000",
        "$122=1000",
    ] {
        conn.send(&format!("{setting}\n"));
        assert_eq!(conn.reply(), "ok", "{setting}");
    }

    let lines: Vec<String> = SAMPLE_JOB.lines().map(String::from).collect();
    let replies = stream_counting(&mut conn, &lines, rx_buffer);
    assert_eq!(replies.len(), lines.len());
    assert!(replies.iter().all(|r| r == "ok"), "{replies:?}");

    // Every line is accepted once it is queued. Wait for the motion to end,
    // the job returns to the origin.
    let deadline = Instant::now() + Duration::from_secs(60);
    let status = loop {
        conn.send("?");
        let status = std::iter::from_fn(|| conn.line())
            .find(|l| l.starts_with('<'))
            .expect("simulator closed during the job");
        if status.starts_with("<Idle|") {
            break status;
        }
        assert!(Instant::now() < deadline, "job did not finish: {status}");
        thread::sleep(Duration::from_millis(100));
    };
    assert!(status.contains("MPos:0.000,0.000,0.000"), "{status}");
}
