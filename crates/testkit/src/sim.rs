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
        // Killing socat alone leaves the simulator behind. It then runs for ever, in a loop on a
        // closed port, and takes a whole processor.
        #[cfg(unix)]
        let _ = Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", self.socat.id())])
            .status();
        let _ = self.socat.kill();
        let _ = self.socat.wait();
    }
}

/// Starts the simulator in an empty directory of its own, named by `name` (tests that run at
/// the same time must not share a name), and waits for the port to appear.
pub fn start(name: &str) -> Sim {
    let sim = std::env::var("GRBL_SIM").expect("set GRBL_SIM to the absolute path of grbl_sim.exe");
    start_program(name, &sim)
}

/// Like [`start`], with the program given. It is called with the arguments of grbl-sim.
fn start_program(name: &str, sim: &str) -> Sim {
    // The simulator keeps its settings in EEPROM.DAT in the working directory.
    let dir = std::env::temp_dir().join(format!("vojeto-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let link = dir.join("tty");
    // stdbuf: the simulator reads with getchar() but checks for input with select(), so with
    // buffered stdin it holds a line back until more arrives.
    let mut command = Command::new("socat");
    command
        .arg(format!("PTY,raw,echo=0,link={}", link.display()))
        .arg(format!("EXEC:stdbuf -i0 -o0 {sim} -n,pty,raw,echo=0"))
        .current_dir(&dir)
        // Nothing of it may stay connected to the output of the test: a child that outlives
        // socat would keep that pipe open and hold up cargo.
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // socat and what it starts are one process group, so that all of it can be ended at once.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let socat = command.spawn().expect("socat is not installed");
    let sim = Sim { link, socat };
    let deadline = Instant::now() + Duration::from_secs(5);
    while !sim.link.exists() {
        assert!(Instant::now() < deadline, "socat did not create the port");
        thread::sleep(Duration::from_millis(50));
    }
    sim
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    #[test]
    #[ignore = "needs socat"]
    fn nothing_of_the_simulator_is_left_when_it_is_dropped() {
        // A program that stands in for grbl-sim and says which process it is.
        let dir = std::env::temp_dir().join(format!("vojeto-sim-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let pid_file = dir.join("pid");
        let program = dir.join("fake-sim.sh");
        fs::write(
            &program,
            format!(
                "#!/bin/sh\necho $$ > {}\nexec sleep 600\n",
                pid_file.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();

        let sim = start_program("drop-test", program.to_str().unwrap());
        let deadline = Instant::now() + Duration::from_secs(5);
        while !pid_file.exists() {
            assert!(Instant::now() < deadline, "the program did not start");
            thread::sleep(Duration::from_millis(50));
        }
        let pid = fs::read_to_string(&pid_file).unwrap().trim().to_string();
        assert!(Path::new(&format!("/proc/{pid}")).exists());

        drop(sim);

        thread::sleep(Duration::from_millis(300));
        assert!(
            !Path::new(&format!("/proc/{pid}")).exists(),
            "the process {pid} is still running"
        );
    }
}
