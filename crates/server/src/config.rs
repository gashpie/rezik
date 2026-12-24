//! The configuration file of the server.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::{Path, PathBuf};
use ts_rs::TS;

#[derive(Debug)]
pub struct ConfigError(String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

/// Which language a machine speaks and what it works with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize, TS)]
pub enum Kind {
    /// A diode laser with GRBL.
    #[default]
    #[serde(rename = "grbl-laser")]
    GrblLaser,
    /// A cutting or drawing plotter with HPGL, which never answers.
    #[serde(rename = "hpgl-plotter")]
    HpglPlotter,
    /// A CNC mill with GRBL: a Z axis and a spindle.
    #[serde(rename = "grbl-mill")]
    GrblMill,
}

/// The shape of the end of a cutter of a mill.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    /// A flat end mill: outlines and pockets.
    #[default]
    Flat,
    /// A ball end mill.
    Ball,
    /// A V bit, with the angle of its point: engraving.
    V,
}

/// A cutter of a mill, as the user has it in the holder. The tools belong to the machine; the
/// layers of a project name one by its number.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, TS)]
pub struct Tool {
    /// The number by which a layer names it, from 1. Each number once.
    pub number: u32,
    pub name: String,
    pub shape: Shape,
    /// In mm; for a V bit the width at the top of its point.
    pub diameter: f64,
    /// For a V bit: the whole angle of the point, in degrees. Ignored for other shapes.
    pub angle: f64,
    /// Along the material and down into it, in mm/min.
    pub feed: f64,
    pub plunge: f64,
    /// The speed of the spindle, the `S` of G-code.
    pub rpm: u32,
    /// How deep it cuts in one pass, in mm.
    pub pass_depth: f64,
}

impl Tool {
    /// What cannot be a tool of a machine whose spindle turns at most `rpm_max`.
    fn check(&self, rpm_max: u32) -> Result<(), String> {
        let within = |name: &str, value: f64, most: f64| {
            if value.is_finite() && value > 0.0 && value <= most {
                Ok(())
            } else {
                Err(format!(
                    "{name} must be more than 0 and at most {most}, it is {value}"
                ))
            }
        };
        if self.number == 0 {
            return Err("its number must be 1 or more".to_string());
        }
        within("the diameter", self.diameter, 50.0)?;
        within("the feed", self.feed, 100_000.0)?;
        within("the plunge feed", self.plunge, 100_000.0)?;
        within("the depth of a pass", self.pass_depth, 50.0)?;
        if self.shape == Shape::V && !(self.angle > 0.0 && self.angle < 180.0) {
            return Err(format!(
                "the angle must be between 0 and 180 degrees, it is {}",
                self.angle
            ));
        }
        if self.rpm == 0 || self.rpm > rpm_max {
            return Err(format!(
                "the speed of the spindle must be from 1 to {rpm_max}, it is {}",
                self.rpm
            ));
        }
        Ok(())
    }
}

/// A material and the values that work for it on this machine.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize, TS)]
#[serde(default)]
pub struct Material {
    /// Such as "Plywood". Each name once on a machine.
    pub name: String,
    /// What the program cannot set, such as the force on the panel of a plotter.
    pub note: String,
    /// For a mill: the thicknesses that are offered, in mm.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<f64>>", optional)]
    pub thicknesses: Vec<f64>,
    /// The values for each operation (of a laser also for a thickness) or for each tool of a mill, as the application
    /// has them. The server only keeps them: a layer that they are copied into is checked like any other when
    /// its job is made.
    #[ts(type = "Record<string, unknown>[]")]
    pub rows: Vec<toml::Table>,
    /// Until version 0.6 a material had the values of one layer. They are read and never written.
    #[serde(skip_serializing)]
    #[ts(skip)]
    values: toml::Table,
}

/// The whole library goes to every client with every state, so it has a size.
const MATERIALS: usize = 500;

impl Material {
    fn check(&self) -> Result<(), String> {
        if self.name.trim().is_empty() || self.name.chars().count() > 100 {
            return Err("a material must have a name of at most 100 characters".to_string());
        }
        if self.note.chars().count() > 500 {
            return Err("the note of a material has at most 500 characters".to_string());
        }
        let sizes = self.rows.iter().map(|row| row.to_string().len());
        if self.rows.len() > 100 || self.thicknesses.len() > 100 || sizes.max() > Some(1000) {
            return Err(format!("the material {} has too many values", self.name));
        }
        Ok(())
    }

    /// Makes a row of the values of an older file.
    fn upgrade(&mut self) {
        let mut row = std::mem::take(&mut self.values);
        if row.is_empty() {
            return;
        }
        // A laser had the kind of the layer in a table of its own, a plotter had its tool by name.
        if let Some(toml::Value::Table(kind)) = row.remove("kind") {
            for (from, to) in [
                ("type", "operation"),
                ("gap", "gap"),
                ("lines_per_mm", "lines_per_mm"),
            ] {
                if let Some(value) = kind.get(from) {
                    row.insert(to.to_string(), value.clone());
                }
            }
        }
        if row.get("tool").is_some_and(toml::Value::is_str)
            && let Some(tool) = row.remove("tool")
        {
            row.insert("operation".to_string(), tool);
        }
        self.rows.push(row);
    }
}

/// What a machine is connected with and how its job is made.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct MachineConfig {
    /// What the user calls it.
    pub name: String,
    pub kind: Kind,
    /// The port that the client is offered first. The client may choose another one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<String>,
    /// The application connects to that port on its own, and unlocks a machine that is locked then.
    pub auto_connect: bool,
    pub baud: u32,
    /// Axes, scale and the range of `S`, see `post::Profile`.
    pub profile: post::Profile,
    /// The speed of jogging and of the way to the origin, in mm/min.
    pub jog_feed: f64,
    /// The machine has limit switches that work and may run its homing cycle (`$H`). Off unless
    /// it is set: a machine with no switches runs into its frame.
    pub homing: bool,
    /// For a plotter: the speed of its head in mm/s, as it is set on its panel. The plotter has
    /// no flow control, so the job is sent at this pace, and a number that is too high ruins the cut.
    pub speed: f64,
    /// For a plotter: it takes its speed from the program (`VS` of HPGL), so `speed` is sent before every job. Off for one
    /// whose speed is set only on its panel.
    pub speed_control: bool,
    /// For a plotter with a drag knife: how far the tip of the blade is behind the axis of its
    /// holder, in mm. 0 cuts with no compensation.
    pub knife_offset: f64,
    /// For a plotter with a drag knife: how far a closed shape is cut past its start, in mm.
    pub overcut: f64,
    /// For a plotter fed from a roll: a long job is done in panels of this length along the
    /// feed, in mm. 0 does the job as a whole.
    pub panel: f64,
    /// For a plotter: the material is fed along the y axis of the machine and not along x.
    pub feed_axis_y: bool,
    /// For a plotter: how long it takes to lift or lower its tool, in ms. The job is sent at a
    /// pace that counts it, so that a pause or a stop does not come late.
    pub tool_time: f64,
    /// For a mill: the speed of its spindle follows the program, so it can be changed while a job runs. Off for one
    /// that has it on a knob.
    pub spindle_control: bool,
    /// For a mill: it has a probe for the zero of Z. Without one the server refuses to probe, because
    /// the tool would go down into the material.
    pub probe: bool,
    /// For a mill: the thickness of the plate of the probe, in mm. Too much leaves the tool above
    /// the material, too little drives it in, so it is measured and not guessed.
    pub probe_plate: f64,
    /// For a mill: its cutters.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<Tool>,
    /// The library of materials, by name.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub materials: Vec<Material>,
}

impl Default for MachineConfig {
    fn default() -> Self {
        MachineConfig {
            name: "Laser".to_string(),
            kind: Kind::GrblLaser,
            port: None,
            auto_connect: true,
            baud: 115_200,
            profile: post::Profile::default(),
            jog_feed: 3000.0,
            homing: false,
            speed: 100.0,
            speed_control: false,
            knife_offset: 0.0,
            overcut: 0.0,
            panel: 0.0,
            feed_axis_y: false,
            tool_time: 80.0,
            spindle_control: false,
            probe: true,
            probe_plate: 20.0,
            tools: Vec::new(),
            materials: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    /// Offers the ports `fake:laser`, `fake:mill` and `fake:plotter`, which are machines made of
    /// software, and no other: such a server never opens a real port.
    pub fake: bool,
    /// With it the fake machines take as long as real ones, and what the last job did on each kind of them is
    /// drawn into this folder (`laser.svg`, `mill.svg`, `plotter.svg`).
    pub pictures: Option<PathBuf>,
    /// Whether a client on another computer may move the machine: start a job, jog, home. It is
    /// changed only in the file, because a client that could switch it on would make it useless.
    pub remote_motion: bool,
    /// The machines that the user has set up. There is always at least one.
    pub machines: Vec<MachineConfig>,
    /// Which of them is worked with: its place in `machines`.
    pub selected: usize,
    /// A file of the version 0.1 had one machine, a laser, in `[machine]`. It is read and never
    /// written.
    #[serde(skip_serializing)]
    machine: Option<MachineConfig>,
    /// Where the settings of the machine are written when a client changes them. It is not part
    /// of the file. Without it a change lasts until the server ends.
    #[serde(skip)]
    pub file: Option<PathBuf>,
    /// What was wrong with the file, which was then not used. Every client is told.
    #[serde(skip)]
    pub problem: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            fake: false,
            pictures: None,
            remote_motion: true,
            machines: vec![MachineConfig::default()],
            selected: 0,
            machine: None,
            file: None,
            problem: None,
        }
    }
}

const HEAD: &str = "# Configuration of Rezik. The application writes this file when the settings of the machine\n# are changed in it, and comments that were added by hand are then lost. It may still be edited by\n# hand while the server does not run; a key that it does not know is ignored, and\n# with any other mistake it starts with the default settings and leaves the file alone.\n\n";

impl MachineConfig {
    /// A new machine of a kind, with the values that such a machine usually has.
    pub fn new(kind: Kind) -> MachineConfig {
        match kind {
            Kind::GrblLaser => MachineConfig::default(),
            Kind::HpglPlotter => MachineConfig {
                name: "Plotter".to_string(),
                kind,
                baud: 9600,
                ..MachineConfig::default()
            },
            // `power_max` is the highest speed of the spindle, `$30` of GRBL. Homing stays off: on
            // the mill of the maintainer `$H` drives the axes into their stops.
            Kind::GrblMill => MachineConfig {
                name: "Mill".to_string(),
                kind,
                profile: post::Profile {
                    power_max: 10_000,
                    ..post::Profile::default()
                },
                jog_feed: 1500.0,
                // A cutter that comes with most small mills, with cautious values for wood.
                tools: vec![Tool {
                    number: 1,
                    name: "Flat 3.175 mm".to_string(),
                    shape: Shape::Flat,
                    diameter: 3.175,
                    angle: 0.0,
                    feed: 600.0,
                    plunge: 200.0,
                    rpm: 10_000,
                    pass_depth: 1.0,
                }],
                ..MachineConfig::default()
            },
        }
    }

    /// The speed that a plotter is told, in whole cm/s as `VS` has it, when it takes one.
    pub fn told_speed(&self) -> Option<f64> {
        self.speed_control
            .then(|| (self.speed / 10.0).floor().min(127.0))
    }

    /// Takes a whole library of materials in the place of the one it has.
    pub fn set_materials(&mut self, mut materials: Vec<Material>) -> Result<(), String> {
        if materials.len() > MATERIALS {
            return Err(format!("there may be at most {MATERIALS} materials"));
        }
        for (at, material) in materials.iter().enumerate() {
            material.check()?;
            if materials[..at].iter().any(|m| m.name == material.name) {
                return Err(format!("two materials have the name {}", material.name));
            }
        }
        materials.sort_by_key(|m| m.name.to_lowercase());
        self.materials = materials;
        Ok(())
    }

    /// What cannot be a machine: no name, a scale or a speed that is not a positive number, no
    /// power.
    pub fn check(&self) -> Result<(), ConfigError> {
        if self.name.trim().is_empty() {
            return Err(ConfigError("a machine must have a name".to_string()));
        }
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
        positive("speed", self.speed)?;
        if self.speed_control && self.speed < 10.0 {
            return Err(ConfigError(format!(
                "speed must be at least 10 mm/s with speed_control, it is {}",
                self.speed
            )));
        }
        for (name, value) in [
            ("knife_offset", self.knife_offset),
            ("overcut", self.overcut),
        ] {
            // A blade is a fraction of a millimetre behind its axis; more is a slip of the finger.
            if !(0.0..=5.0).contains(&value) {
                return Err(ConfigError(format!(
                    "{name} must be from 0 to 5 mm, it is {value}"
                )));
            }
        }
        if !(0.0..=2000.0).contains(&self.tool_time) {
            return Err(ConfigError(format!(
                "tool_time must be from 0 to 2000 ms, it is {}",
                self.tool_time
            )));
        }
        if !(0.0..=100.0).contains(&self.probe_plate) {
            return Err(ConfigError(format!(
                "probe_plate must be from 0 to 100 mm, it is {}",
                self.probe_plate
            )));
        }
        for (at, tool) in self.tools.iter().enumerate() {
            tool.check(self.profile.power_max)
                .map_err(|e| ConfigError(format!("tool {}: {e}", tool.number)))?;
            if self.tools[..at].iter().any(|t| t.number == tool.number) {
                return Err(ConfigError(format!(
                    "tool {}: two tools have this number",
                    tool.number
                )));
            }
        }
        if !(self.panel.is_finite() && self.panel >= 0.0) {
            return Err(ConfigError(format!(
                "panel must be 0 or more, it is {}",
                self.panel
            )));
        }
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
    /// The machine that is worked with.
    pub fn machine(&self) -> &MachineConfig {
        &self.machines[self.selected]
    }

    pub fn from_toml(text: &str) -> Result<Config, ConfigError> {
        let mut config: Config = toml::from_str(text).map_err(|e| ConfigError(e.to_string()))?;
        if let Some(old) = config.machine.take() {
            if text
                .parse::<toml::Table>()
                .is_ok_and(|t| t.contains_key("machines"))
            {
                return Err(ConfigError(
                    "the file has both [machine] and [[machines]]: keep only [[machines]]"
                        .to_string(),
                ));
            }
            config.machines = vec![old];
        }
        for machine in &mut config.machines {
            machine.materials.iter_mut().for_each(Material::upgrade);
        }
        if config.machines.is_empty() {
            return Err(ConfigError(
                "there must be at least one machine".to_string(),
            ));
        }
        if config.selected >= config.machines.len() {
            return Err(ConfigError(format!(
                "selected = {}: there are only {} machines",
                config.selected,
                config.machines.len()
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

    /// The configuration of `path`, whatever is there: a file that does not exist yet gives the
    /// defaults and is written at the first change. A file with a mistake gives the defaults too,
    /// with the `problem`, and is left alone, so that the calibration in it is not lost.
    pub fn open(path: &Path) -> Config {
        let loaded = if path.exists() {
            Config::load(path)
        } else {
            Ok(Config::default())
        };
        match loaded {
            Ok(config) => Config {
                file: Some(path.to_path_buf()),
                ..config
            },
            Err(mistake) => Config {
                problem: Some(mistake.to_string()),
                ..Config::default()
            },
        }
    }
}
