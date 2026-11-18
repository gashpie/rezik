//! Starts grbl-sim behind a virtual serial port. grbl-sim is a GPL program, used only as an
//! external tool: build it with `scripts/build-grbl-sim.sh` and point `GRBL_SIM` at it. The port
//! is a PTY in the temp folder made by socat, never a real serial port.

use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// A running simulator. Dropping it kills socat, which takes the simulator down with it.
pub struct Sim {
    /// The path of the virtual port.
    pub link: PathBuf,
    socat: Child,
}

impl Drop for Sim {
    fn drop(&mut self) {
        let _ = self.socat.kill();
        let _ = self.socat.wait();
    }
}

/// Starts the simulator in an empty directory of its own, named by `name` (tests that run at
/// the same time must not share a name), and waits for the port to appear.
pub fn start(name: &str) -> Sim {
    let sim = std::env::var("GRBL_SIM").expect("set GRBL_SIM to the absolute path of grbl_sim.exe");

    // The simulator keeps its settings in EEPROM.DAT in the working directory.
    let dir = std::env::temp_dir().join(format!("vojeto-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let link = dir.join("tty");
    // stdbuf: the simulator reads with getchar() but checks for input with select(), so with
    // buffered stdin it holds a line back until more arrives.
    let socat = Command::new("socat")
        .arg(format!("PTY,raw,echo=0,link={}", link.display()))
        .arg(format!("EXEC:stdbuf -i0 -o0 {sim} -n,pty,raw,echo=0"))
        .current_dir(&dir)
        // Nothing of it may stay connected to the output of the test: a child that outlives
        // socat would keep that pipe open and hold up cargo.
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("socat is not installed");
    let sim = Sim { link, socat };
    let deadline = Instant::now() + Duration::from_secs(5);
    while !sim.link.exists() {
        assert!(Instant::now() < deadline, "socat did not create the port");
        thread::sleep(Duration::from_millis(50));
    }
    sim
}
