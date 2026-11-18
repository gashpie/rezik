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
    Ok(ports.into_iter().map(|info| info.port_name).collect())
}
