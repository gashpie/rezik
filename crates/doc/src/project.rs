//! The project file: one JSON file with the layers and the objects of a document.
//!
//! ```json
//! {
//!   "format": "vojeto-project",
//!   "version": 1,
//!   "layers": [{ "id": 1, "name": "cut", "color": "#1f77b4", "cut": { "enabled": true, ... } }],
//!   "objects": [{ "id": 2, "layer": 1, "transform": [1, 0, 0, 1, 0, 0], "paths": ["M0,0 L10,0 Z"] }]
//! }
//! ```
//!
//! Curves are SVG path data and the matrix is its six numbers, so a number comes back to the
//! last bit. The machine profile is not part of a project.

use crate::model::{Cut, Document, Layer, LayerId, Object, ObjectId};
use kurbo::{Affine, BezPath};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;

const FORMAT: &str = "vojeto-project";
/// The version this program writes and reads. A change that an older program could misread
/// raises it.
pub const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq)]
pub enum ProjectError {
    /// Not JSON, not of this format, or with a field that is missing or not known.
    NotAProject(String),
    /// Written by a newer program; nothing is guessed from it.
    NewerVersion(u32),
    UnknownVersion(u32),
    UnknownLayer {
        object: u64,
        layer: u64,
    },
    BadColour(String),
    BadPath {
        object: u64,
        reason: String,
    },
    Twice(u64),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProjectError::NotAProject(reason) => {
                write!(f, "this is not a project of Vojeto: {reason}")
            }
            ProjectError::NewerVersion(version) => write!(
                f,
                "the project is of a newer version ({version}) of the format, and this program reads version {VERSION}; open it with a newer Vojeto"
            ),
            ProjectError::UnknownVersion(version) => {
                write!(f, "the version {version} of the format is not known")
            }
            ProjectError::UnknownLayer { object, layer } => {
                write!(
                    f,
                    "the object {object} is on the layer {layer}, which is not in the project"
                )
            }
            ProjectError::BadColour(colour) => {
                write!(f, "the colour {colour:?} is not of the form #rrggbb")
            }
            ProjectError::BadPath { object, reason } => write!(
                f,
                "the path of the object {object} cannot be read: {reason}"
            ),
            ProjectError::Twice(id) => write!(f, "the id {id} is in the project twice"),
        }
    }
}

impl std::error::Error for ProjectError {}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectFile {
    format: String,
    version: u32,
    layers: Vec<LayerFile>,
    objects: Vec<ObjectFile>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LayerFile {
    id: u64,
    name: String,
    color: String,
    cut: CutFile,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CutFile {
    enabled: bool,
    power_percent: f64,
    feed: f64,
    passes: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ObjectFile {
    id: u64,
    layer: u64,
    transform: [f64; 6],
    paths: Vec<String>,
}

/// Only what says which format and version a file is, so that a newer file is told apart before
/// its fields are read.
#[derive(Deserialize)]
struct Header {
    format: String,
    version: u32,
}

/// The text of the project, ending with a newline.
pub fn save(document: &Document) -> String {
    let file = ProjectFile {
        format: FORMAT.to_string(),
        version: VERSION,
        layers: document
            .layers
            .iter()
            .map(|layer| LayerFile {
                id: layer.id.0,
                name: layer.name.clone(),
                color: colour_text(layer.color),
                cut: CutFile {
                    enabled: layer.cut.enabled,
                    power_percent: layer.cut.power_percent,
                    feed: layer.cut.feed,
                    passes: layer.cut.passes,
                },
            })
            .collect(),
        objects: document
            .objects
            .iter()
            .map(|object| ObjectFile {
                id: object.id.0,
                layer: object.layer.0,
                transform: object.transform.as_coeffs(),
                paths: object.paths.iter().map(BezPath::to_svg).collect(),
            })
            .collect(),
    };
    let mut text = serde_json::to_string_pretty(&file).expect("a project can be written as JSON");
    text.push('\n');
    text
}

/// `#rrggbb`, as the file and the UI write a colour.
pub fn colour_text(colour: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", colour[0], colour[1], colour[2])
}

/// The colour of `#rrggbb`.
pub fn colour(text: &str) -> Result<[u8; 3], ProjectError> {
    let bad = || ProjectError::BadColour(text.to_string());
    let hex = text
        .strip_prefix('#')
        .filter(|hex| hex.len() == 6)
        .ok_or_else(bad)?;
    let part = |k: usize| u8::from_str_radix(&hex[k..k + 2], 16).map_err(|_| bad());
    Ok([part(0)?, part(2)?, part(4)?])
}

/// Reads a project. A newer version is refused, and so is a file that is damaged.
pub fn load(text: &str) -> Result<Document, ProjectError> {
    let header: Header =
        serde_json::from_str(text).map_err(|e| ProjectError::NotAProject(e.to_string()))?;
    if header.format != FORMAT {
        return Err(ProjectError::NotAProject(format!(
            "the format is {:?}",
            header.format
        )));
    }
    if header.version > VERSION {
        return Err(ProjectError::NewerVersion(header.version));
    }
    if header.version != VERSION {
        return Err(ProjectError::UnknownVersion(header.version));
    }
    let file: ProjectFile =
        serde_json::from_str(text).map_err(|e| ProjectError::NotAProject(e.to_string()))?;

    let mut layer_ids = HashSet::new();
    let mut layers = Vec::with_capacity(file.layers.len());
    for layer in file.layers {
        if !layer_ids.insert(layer.id) {
            return Err(ProjectError::Twice(layer.id));
        }
        let CutFile {
            enabled,
            power_percent,
            feed,
            passes,
        } = layer.cut;
        layers.push(Layer {
            id: LayerId(layer.id),
            name: layer.name,
            color: colour(&layer.color)?,
            cut: Cut {
                enabled,
                power_percent,
                feed,
                passes,
            },
        });
    }
    let mut object_ids = HashSet::new();
    let mut objects = Vec::with_capacity(file.objects.len());
    for object in file.objects {
        if !object_ids.insert(object.id) {
            return Err(ProjectError::Twice(object.id));
        }
        if !layer_ids.contains(&object.layer) {
            return Err(ProjectError::UnknownLayer {
                object: object.id,
                layer: object.layer,
            });
        }
        let paths = object
            .paths
            .iter()
            .map(|data| {
                BezPath::from_svg(data).map_err(|e| ProjectError::BadPath {
                    object: object.id,
                    reason: e.to_string(),
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        objects.push(Object {
            id: ObjectId(object.id),
            layer: LayerId(object.layer),
            paths,
            transform: Affine::new(object.transform),
        });
    }
    Ok(Document { layers, objects })
}
