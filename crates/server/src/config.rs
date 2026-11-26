//! The configuration file of the server.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct ConfigError(String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

/// What a machine is connected with and how its G-code is made.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct MachineConfig {
    /// The port that the client is offered first. The client may choose another one.
    #[serde(skip_serializing_if = "Option::is_none")]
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

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Only a loopback address is accepted: pairing and a login come in milestone 8. Port 0 is
    /// a free port, chosen when the server starts.
    pub listen: SocketAddr,
    /// Offers the ports `fake:laser` and `fake:mill`, which are machines made of software.
    pub fake: bool,
    pub machine: MachineConfig,
    /// Where the settings of the machine are written when a client changes them. It is not part
    /// of the file. Without it a change lasts until the server ends.
    #[serde(skip)]
    pub file: Option<PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            listen: SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
            fake: false,
            machine: MachineConfig::default(),
            file: None,
        }
    }
}

const HEAD: &str = "# Configuration of Rezik. The application writes this file when the settings of the machine\n# are changed in it, and comments that were added by hand are then lost. It may still be edited by\n# hand while the application does not run; a mistake in it (a misspelled key too) stops the application.\n\n";

impl MachineConfig {
    /// What cannot be a machine: a scale or a speed that is not a positive number, no power.
    pub fn check(&self) -> Result<(), ConfigError> {
        let positive = |name: &str, value: f64| {
            if value.is_finite() && value > 0.0 {
                Ok(())
            } else {
                Err(ConfigError(format!(
                    "{name} must be more than 0, it is {value}"
                )))
            }
        };
        positive("scale_x", self.profile.scale_x)?;
        positive("scale_y", self.profile.scale_y)?;
        positive("jog_feed", self.jog_feed)?;
        if self.profile.power_max == 0 {
            return Err(ConfigError("power_max must be more than 0".to_string()));
        }
        if self.baud == 0 {
            return Err(ConfigError("baud must be more than 0".to_string()));
        }
        Ok(())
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

    /// The file as the application writes it. Comments that were written by hand are not kept.
    pub fn to_toml(&self) -> String {
        let body = toml::to_string(self).expect("the configuration can be written as TOML");
        format!("{HEAD}{body}")
    }

    /// Writes the configuration to `file`, if there is one: first beside it and then in its
    /// place, so that a failure does not leave half a file.
    pub fn save(&self) -> Result<(), ConfigError> {
        let Some(path) = &self.file else {
            return Ok(());
        };
        let failed = |e: std::io::Error| ConfigError(format!("{}: {e}", path.display()));
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(failed)?;
        }
        let beside = path.with_extension("toml.new");
        std::fs::write(&beside, self.to_toml()).map_err(failed)?;
        std::fs::rename(&beside, path).map_err(failed)
    }

    pub fn load(path: &Path) -> Result<Config, ConfigError> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| ConfigError(format!("{}: {e}", path.display())))?;
        Config::from_toml(&text).map_err(|e| ConfigError(format!("{}: {e}", path.display())))
    }
}
