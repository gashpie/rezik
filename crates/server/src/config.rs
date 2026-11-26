//! The configuration file of the server.

use serde::Deserialize;
use std::fmt;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;

#[derive(Debug)]
pub struct ConfigError(String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

/// What a machine is connected with and how its G-code is made.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MachineConfig {
    /// The port that the client is offered first. The client may choose another one.
    pub port: Option<String>,
    pub baud: u32,
    /// Axes, scale and the range of `S`, see `post::Profile`.
    pub profile: post::Profile,
    /// The speed of jogging and of the way to the origin, in mm/min.
    pub jog_feed: f64,
    /// The machine has limit switches that work and may run its homing cycle (`$H`). Off unless
    /// it is set: a machine with no switches runs into its frame.
    pub homing: bool,
}

impl Default for MachineConfig {
    fn default() -> Self {
        MachineConfig {
            port: None,
            baud: 115_200,
            profile: post::Profile::default(),
            jog_feed: 3000.0,
            homing: false,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Only a loopback address is accepted: pairing and a login come in milestone 8. Port 0 is
    /// a free port, chosen when the server starts.
    pub listen: SocketAddr,
    /// Offers the ports `fake:laser` and `fake:mill`, which are machines made of software.
    pub fake: bool,
    pub machine: MachineConfig,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            listen: SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
            fake: false,
            machine: MachineConfig::default(),
        }
    }
}

impl Config {
    pub fn from_toml(text: &str) -> Result<Config, ConfigError> {
        let config: Config = toml::from_str(text).map_err(|e| ConfigError(e.to_string()))?;
        if !config.listen.ip().is_loopback() {
            return Err(ConfigError(format!(
                "listen = {}: only a loopback address is allowed, the network comes in milestone 8",
                config.listen
            )));
        }
        Ok(config)
    }

    pub fn load(path: &Path) -> Result<Config, ConfigError> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| ConfigError(format!("{}: {e}", path.display())))?;
        Config::from_toml(&text).map_err(|e| ConfigError(format!("{}: {e}", path.display())))
    }
}
