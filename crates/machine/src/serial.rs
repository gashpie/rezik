//! A serial line as the driver wants it: a port that can be read with a short timeout, so that
//! the driver can look at its commands and at the clock in between.

use crate::fake::FakePort;
use serialport::SerialPort;
use std::io::{self, Read, Write};
use std::time::Duration;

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
/// other end of it: tests use the fake device or a simulator.
pub fn open(path: &str, baud: u32) -> io::Result<Box<dyn SerialPort>> {
    serialport::new(path, baud).open().map_err(io::Error::from)
}

/// The names of the serial ports of this computer. On Linux without libudev they come from
/// `/sys/class/tty`.
pub fn list() -> io::Result<Vec<String>> {
    let ports = serialport::available_ports().map_err(io::Error::from)?;
    Ok(in_order(
        ports.into_iter().map(|info| info.port_name).collect(),
    ))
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
