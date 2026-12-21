//! A serial line as the driver wants it: a port that can be read with a short timeout, so that
//! the driver can look at its commands and at the clock in between.

use crate::fake::FakePort;
use serialport::SerialPort;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub trait Port: Read + Write + Send + 'static {
    /// How long a read waits for a byte before it gives up with `TimedOut`.
    fn set_poll_timeout(&mut self, timeout: Duration) -> io::Result<()>;
}

impl Port for FakePort {
    fn set_poll_timeout(&mut self, timeout: Duration) -> io::Result<()> {
        self.set_read_timeout(Some(timeout));
        Ok(())
    }
}

impl Port for Box<dyn SerialPort> {
    fn set_poll_timeout(&mut self, timeout: Duration) -> io::Result<()> {
        self.set_timeout(timeout).map_err(io::Error::from)
    }
}

/// Opens a real serial port (`/dev/ttyUSB0`, `COM3`). Only the maintainer's machines are on the
/// other end of it: tests use the fake device or a simulator. With `REZIK_TRACE` set to a file,
/// all that goes through the port is added to that file, for a check of a machine.
pub fn open(path: &str, baud: u32) -> io::Result<Traced> {
    let port = serialport::new(path, baud)
        .open()
        .map_err(io::Error::from)?;
    let trace = match std::env::var_os("REZIK_TRACE") {
        Some(file) => Some(
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(file)?,
        ),
        None => None,
    };
    Ok(Traced {
        port,
        trace,
        start: Instant::now(),
    })
}

/// A real port, and the file where what it sends (`>`) and receives (`<`) is written.
pub struct Traced {
    port: Box<dyn SerialPort>,
    trace: Option<File>,
    start: Instant,
}

impl Traced {
    fn note(&mut self, way: char, bytes: &[u8]) {
        if let Some(file) = self.trace.as_mut()
            && !bytes.is_empty()
        {
            let ms = self.start.elapsed().as_millis();
            let text = String::from_utf8_lossy(bytes);
            // A failed note must not stop the machine.
            let _ = writeln!(file, "{ms} {way} {}", text.escape_debug());
        }
    }
}

impl Read for Traced {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.port.read(buf)?;
        self.note('<', &buf[..n]);
        Ok(n)
    }
}

impl Write for Traced {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.port.write(buf)?;
        self.note('>', &buf[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.port.flush()
    }
}

impl Port for Traced {
    fn set_poll_timeout(&mut self, timeout: Duration) -> io::Result<()> {
        self.port.set_timeout(timeout).map_err(io::Error::from)
    }
}

/// The names of the serial ports of this computer. On Linux without libudev they come from
/// `/sys/class/tty`.
pub fn list() -> io::Result<Vec<String>> {
    let ports = serialport::available_ports().map_err(io::Error::from)?;
    let ports = in_order(ports.into_iter().map(|info| info.port_name).collect());
    Ok(with_names_that_stay(ports, Path::new("/dev/serial/by-id")))
}

/// Linux numbers its USB adapters in the order in which they come (`ttyUSB0`, `ttyUSB1`), so a
/// name changes between restarts when two are plugged in. `by_id` (`/dev/serial/by-id`) holds
/// links with names made of the adapter itself, which stay. A port that has such a link is
/// listed by it. Without the folder (Windows, macOS) nothing changes.
pub fn with_names_that_stay(ports: Vec<String>, by_id: &Path) -> Vec<String> {
    let mut links: Vec<(PathBuf, PathBuf)> = std::fs::read_dir(by_id)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| Some((entry.path().canonicalize().ok()?, entry.path())))
        .collect();
    // Two links to one port: always the same one.
    links.sort();
    ports
        .into_iter()
        .map(|port| {
            let target = Path::new(&port).canonicalize().ok();
            links
                .iter()
                .find(|(to, _)| Some(to) == target.as_ref())
                .map_or(port, |(_, link)| link.to_string_lossy().into_owned())
        })
        .collect()
}

/// The ports where a user looks for a machine: USB first (`ttyUSB`, `ttyACM`, a `usb` device of
/// macOS), then the rest, each group by name with its number counted as a number, so that `ttyS2`
/// comes before `ttyS10`.
pub fn in_order(mut ports: Vec<String>) -> Vec<String> {
    ports.sort_by_key(|name| {
        let usb = name.contains("ttyUSB") || name.contains("ttyACM") || name.contains("usb");
        let digits = name.len() - name.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        let (stem, number) = name.split_at(name.len() - digits);
        (!usb, stem.to_string(), number.parse::<u64>().unwrap_or(0))
    });
    ports
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usb_ports_come_first_and_numbers_count_as_numbers() {
        let ports = [
            "/dev/ttyS15",
            "/dev/ttyS2",
            "/dev/ttyUSB1",
            "/dev/ttyS10",
            "/dev/ttyACM0",
            "/dev/ttyUSB0",
        ];

        let ordered = in_order(ports.iter().map(|p| p.to_string()).collect());

        assert_eq!(
            ordered,
            [
                "/dev/ttyACM0",
                "/dev/ttyUSB0",
                "/dev/ttyUSB1",
                "/dev/ttyS2",
                "/dev/ttyS10",
                "/dev/ttyS15"
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_port_is_listed_by_the_name_that_stays_when_it_has_one() {
        let dir = std::env::temp_dir().join(format!("rezik-by-id-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let by_id = dir.join("by-id");
        std::fs::create_dir_all(&by_id).unwrap();
        // Two "ports" of which one has a link, as udev makes it, relative to the folder.
        let usb0 = dir.join("ttyUSB0");
        let usb1 = dir.join("ttyUSB1");
        std::fs::write(&usb0, "").unwrap();
        std::fs::write(&usb1, "").unwrap();
        let link = by_id.join("usb-1a86_USB_Serial-if00-port0");
        std::os::unix::fs::symlink("../ttyUSB1", &link).unwrap();
        // A link whose port is gone is nobody's name.
        std::os::unix::fs::symlink("../ttyUSB7", by_id.join("usb-gone")).unwrap();
        let name = |path: &Path| path.to_string_lossy().into_owned();

        let listed =
            with_names_that_stay(vec![name(&usb0), name(&usb1), "COM3".to_string()], &by_id);

        assert_eq!(listed, [name(&usb0), name(&link), "COM3".to_string()]);
        // Without the folder the list is as it was.
        let same = with_names_that_stay(vec![name(&usb0)], &dir.join("nothing"));
        assert_eq!(same, [name(&usb0)]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn windows_ports_are_in_the_order_of_their_numbers() {
        let ordered = in_order(
            ["COM10", "COM3", "COM1"]
                .iter()
                .map(|p| p.to_string())
                .collect(),
        );

        assert_eq!(ordered, ["COM1", "COM3", "COM10"]);
    }
}
