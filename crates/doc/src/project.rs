//! The project file: one JSON file with the layers and the objects of a document.
//!
//! ```json
//! {
//!   "format": "rezik-project",
//!   "version": 6,
//!   "layers": [{ "id": 1, "name": "cut", "color": "#1f77b4",
//!                "cut": { "enabled": true, ..., "kind": { "type": "cut" } },
//!                "plot": { "enabled": false, "tool": "knife", "passes": 1 },
//!                "mill": { "enabled": false, "operation": "outside", "tool": 1, "depth": 1,
//!                          "tabs": { "count": 0, "width": 4, "height": 1 } } }],
//!   "objects": [{ "id": 2, "layer": 1, "transform": [1, 0, 0, 1, 0, 0], "paths": ["M0,0 L10,0 Z"] }],
//!   "stock": { "cut": { "material": "Plywood", "thickness": 3 }, "plot": ..., "mill": ... }
//! }
//! ```
//!
//! Curves are SVG path data and the matrix is its six numbers, so a number comes back to the
//! last bit. An image is its shades of grey as base64. The machine profile is not part of a
//! project.
//!
//! Version 2 added the kind of a layer (`cut`, `engrave` or `fill`) and images. A file of version 1 is
//! still read: its layers cut and it has no images. Version 3 added what the plotter does with a layer
//! (`plot`); a layer of an older file is off for the plotter. Version 4 added what the mill does with a
//! layer (`mill`); a layer of an older file is off for the mill. Version 5 added the cutting values of a
//! layer of the mill (`cutting`); without them, as in an older file, those of the tool are used. Version 6 added the materials (`stock`),
//! which values of a layer are its `own`, and `through`, `dogbones`, `climb`, `ramp` and `finish` of the mill, `rings` of a fill, `tabs` of an object and of the laser, `text` of an object, `kerf`, `inside`, `lead` and `air` of the laser; in an older file those values are its
//! own that are not the ones of a new layer.

use crate::base64;
use crate::model::{
    Cut, Cutting, Document, Engrave, Fill, Image, Kind, LaserTabs, Layer, LayerId, Mill,
    MillOperation, Object, ObjectId, Plot, Shading, Stock, Stocks, Tabs, Text, TextAlign, Tool,
};
use kurbo::{Affine, BezPath, Point};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;

const FORMAT: &str = "rezik-project";
/// The name the format had until the project was renamed (2026-11-26). Such files are still read.
const OLD_FORMAT: &str = "vojeto-project";
/// The version this program writes. A change that an older program could misread raises it.
pub const VERSION: u32 = 6;
/// The oldest version that is still read.
const OLDEST: u32 = 1;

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
    BadImage {
        object: u64,
        reason: String,
    },
    Twice(u64),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProjectError::NotAProject(reason) => {
                write!(f, "this is not a project of Rezik: {reason}")
            }
            ProjectError::NewerVersion(version) => write!(
                f,
                "the project is of a newer version ({version}) of the format, and this program reads version {VERSION}; open it with a newer Rezik"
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
            ProjectError::BadImage { object, reason } => write!(
                f,
                "the image of the object {object} cannot be read: {reason}"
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
    /// Since version 6.
    #[serde(default)]
    stock: StocksFile,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StocksFile {
    cut: StockFile,
    plot: StockFile,
    mill: StockFile,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StockFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    material: Option<String>,
    thickness: f64,
}

impl From<&Stocks> for StocksFile {
    fn from(stocks: &Stocks) -> Self {
        let file = |stock: &Stock| StockFile {
            material: stock.material.clone(),
            thickness: stock.thickness,
        };
        StocksFile {
            cut: file(&stocks.cut),
            plot: file(&stocks.plot),
            mill: file(&stocks.mill),
        }
    }
}

impl From<StocksFile> for Stocks {
    fn from(file: StocksFile) -> Self {
        let stock = |file: StockFile| Stock {
            material: file.material,
            thickness: file.thickness,
        };
        Stocks {
            cut: stock(file.cut),
            plot: stock(file.plot),
            mill: stock(file.mill),
        }
    }
}

impl Default for StocksFile {
    fn default() -> Self {
        StocksFile::from(&Stocks::default())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LayerFile {
    id: u64,
    name: String,
    color: String,
    cut: CutFile,
    /// Since version 3. A layer of an older project is off for the plotter.
    #[serde(default)]
    plot: PlotFile,
    /// Since version 4. A layer of an older project is off for the mill.
    #[serde(default)]
    mill: MillFile,
}

/// What the mill does with the layer.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MillFile {
    enabled: bool,
    operation: MillOperationFile,
    tool: u32,
    /// Since version 5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cutting: Option<CuttingFile>,
    depth: f64,
    /// Since version 6.
    #[serde(default)]
    through: bool,
    tabs: TabsFile,
    /// Since version 6.
    #[serde(default)]
    dogbones: bool,
    /// Since version 6.
    #[serde(default)]
    climb: bool,
    /// Since version 6.
    #[serde(default)]
    ramp: f64,
    /// Since version 6.
    #[serde(default)]
    finish: f64,
    /// Since version 6.
    #[serde(default)]
    own: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CuttingFile {
    feed: f64,
    plunge: f64,
    rpm: u32,
    pass_depth: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum MillOperationFile {
    Outside,
    Inside,
    On,
    Pocket,
    Drill,
    Engrave,
    VCarve,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TabsFile {
    count: u32,
    width: f64,
    height: f64,
}

impl From<&Mill> for MillFile {
    fn from(mill: &Mill) -> Self {
        MillFile {
            enabled: mill.enabled,
            operation: match mill.operation {
                MillOperation::Outside => MillOperationFile::Outside,
                MillOperation::Inside => MillOperationFile::Inside,
                MillOperation::On => MillOperationFile::On,
                MillOperation::Pocket => MillOperationFile::Pocket,
                MillOperation::Drill => MillOperationFile::Drill,
                MillOperation::Engrave => MillOperationFile::Engrave,
                MillOperation::VCarve => MillOperationFile::VCarve,
            },
            tool: mill.tool,
            cutting: mill.cutting.map(|cutting| CuttingFile {
                feed: cutting.feed,
                plunge: cutting.plunge,
                rpm: cutting.rpm,
                pass_depth: cutting.pass_depth,
            }),
            depth: mill.depth,
            through: mill.through,
            dogbones: mill.dogbones,
            climb: mill.climb,
            ramp: mill.ramp,
            finish: mill.finish,
            own: mill.own,
            tabs: TabsFile {
                count: mill.tabs.count,
                width: mill.tabs.width,
                height: mill.tabs.height,
            },
        }
    }
}

impl From<MillFile> for Mill {
    fn from(file: MillFile) -> Self {
        Mill {
            enabled: file.enabled,
            operation: match file.operation {
                MillOperationFile::Outside => MillOperation::Outside,
                MillOperationFile::Inside => MillOperation::Inside,
                MillOperationFile::On => MillOperation::On,
                MillOperationFile::Pocket => MillOperation::Pocket,
                MillOperationFile::Drill => MillOperation::Drill,
                MillOperationFile::Engrave => MillOperation::Engrave,
                MillOperationFile::VCarve => MillOperation::VCarve,
            },
            tool: file.tool,
            cutting: file.cutting.map(|cutting| Cutting {
                feed: cutting.feed,
                plunge: cutting.plunge,
                rpm: cutting.rpm,
                pass_depth: cutting.pass_depth,
            }),
            depth: file.depth,
            through: file.through,
            dogbones: file.dogbones,
            climb: file.climb,
            ramp: file.ramp,
            finish: file.finish,
            own: file.own,
            tabs: Tabs {
                count: file.tabs.count,
                width: file.tabs.width,
                height: file.tabs.height,
            },
        }
    }
}

impl Default for MillFile {
    fn default() -> Self {
        MillFile::from(&Mill::default())
    }
}

/// What the plotter does with the layer.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlotFile {
    enabled: bool,
    tool: ToolFile,
    passes: u32,
    /// The lines that the pen fills the closed shapes with, if it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fill: Option<FillFile>,
    /// Since version 6.
    #[serde(default)]
    own: bool,
}

impl Default for PlotFile {
    fn default() -> Self {
        let plot = Plot::default();
        PlotFile {
            enabled: plot.enabled,
            tool: ToolFile::Knife,
            passes: plot.passes,
            fill: None,
            own: plot.own,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum ToolFile {
    Knife,
    Pen,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FillFile {
    gap: f64,
    angle: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CutFile {
    enabled: bool,
    power_percent: f64,
    feed: f64,
    passes: u32,
    /// Since version 2. A layer of version 1 cuts.
    #[serde(default)]
    kind: KindFile,
    /// Since version 6.
    #[serde(default)]
    tabs: LaserTabsFile,
    /// Since version 6.
    #[serde(default)]
    kerf: f64,
    /// Since version 6.
    #[serde(default)]
    inside: bool,
    /// Since version 6.
    #[serde(default)]
    lead: f64,
    /// Since version 6.
    #[serde(default)]
    air: bool,
    /// Since version 6.
    #[serde(default)]
    own: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LaserTabsFile {
    count: u32,
    width: f64,
}

impl Default for LaserTabsFile {
    fn default() -> Self {
        let LaserTabs { count, width } = LaserTabs::default();
        LaserTabsFile { count, width }
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum KindFile {
    #[default]
    Cut,
    Engrave {
        lines_per_mm: f64,
        shading: ShadingFile,
        overscan: f64,
    },
    Fill {
        gap: f64,
        angle: f64,
        /// Since version 6.
        #[serde(default)]
        rings: bool,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum ShadingFile {
    Grey,
    Threshold,
    Dither,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ImageFile {
    /// In pixels.
    width: u32,
    height: u32,
    width_mm: f64,
    height_mm: f64,
    /// The shades of grey, a byte per pixel, row by row from the top, as base64.
    pixels: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ObjectFile {
    id: u64,
    layer: u64,
    transform: [f64; 6],
    paths: Vec<String>,
    /// Since version 2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    image: Option<ImageFile>,
    /// Since version 6: the tabs placed by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tabs: Option<Vec<[f64; 2]>>,
    /// Since version 6: the text that its curves were made of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<TextFile>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TextFile {
    content: String,
    font: String,
    height: f64,
    spacing: f64,
    line_spacing: f64,
    align: TextAlignFile,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum TextAlignFile {
    Left,
    Center,
    Right,
}

impl From<&Text> for TextFile {
    fn from(text: &Text) -> Self {
        TextFile {
            content: text.content.clone(),
            font: text.font.clone(),
            height: text.height,
            spacing: text.spacing,
            line_spacing: text.line_spacing,
            align: match text.align {
                TextAlign::Left => TextAlignFile::Left,
                TextAlign::Center => TextAlignFile::Center,
                TextAlign::Right => TextAlignFile::Right,
            },
        }
    }
}

impl From<TextFile> for Text {
    fn from(file: TextFile) -> Self {
        Text {
            content: file.content,
            font: file.font,
            height: file.height,
            spacing: file.spacing,
            line_spacing: file.line_spacing,
            align: match file.align {
                TextAlignFile::Left => TextAlign::Left,
                TextAlignFile::Center => TextAlign::Center,
                TextAlignFile::Right => TextAlign::Right,
            },
        }
    }
}

/// Only what says which format and version a file is, so that a newer file is told apart before
/// its fields are read.
#[derive(Deserialize)]
struct Header {
    format: String,
    version: u32,
}

fn kind_file(kind: &Kind) -> KindFile {
    match kind {
        Kind::Cut => KindFile::Cut,
        Kind::Engrave(engrave) => KindFile::Engrave {
            lines_per_mm: engrave.lines_per_mm,
            shading: match engrave.shading {
                Shading::Grey => ShadingFile::Grey,
                Shading::Threshold => ShadingFile::Threshold,
                Shading::Dither => ShadingFile::Dither,
            },
            overscan: engrave.overscan,
        },
        Kind::Fill(fill) => KindFile::Fill {
            gap: fill.gap,
            angle: fill.angle,
            rings: fill.rings,
        },
    }
}

fn kind_of(file: KindFile) -> Kind {
    match file {
        KindFile::Cut => Kind::Cut,
        KindFile::Engrave {
            lines_per_mm,
            shading,
            overscan,
        } => Kind::Engrave(Engrave {
            lines_per_mm,
            shading: match shading {
                ShadingFile::Grey => Shading::Grey,
                ShadingFile::Threshold => Shading::Threshold,
                ShadingFile::Dither => Shading::Dither,
            },
            overscan,
        }),
        KindFile::Fill { gap, angle, rings } => Kind::Fill(Fill { gap, angle, rings }),
    }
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
                    kind: kind_file(&layer.cut.kind),
                    tabs: LaserTabsFile {
                        count: layer.cut.tabs.count,
                        width: layer.cut.tabs.width,
                    },
                    kerf: layer.cut.kerf,
                    inside: layer.cut.inside,
                    lead: layer.cut.lead,
                    air: layer.cut.air,
                    own: layer.cut.own,
                },
                plot: PlotFile {
                    enabled: layer.plot.enabled,
                    tool: match layer.plot.tool {
                        Tool::Knife => ToolFile::Knife,
                        Tool::Pen => ToolFile::Pen,
                    },
                    passes: layer.plot.passes,
                    fill: layer.plot.fill.as_ref().map(|fill| FillFile {
                        gap: fill.gap,
                        angle: fill.angle,
                    }),
                    own: layer.plot.own,
                },
                mill: MillFile::from(&layer.mill),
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
                image: object.image.as_ref().map(|image| ImageFile {
                    width: image.width,
                    height: image.height,
                    width_mm: image.width_mm,
                    height_mm: image.height_mm,
                    pixels: base64::encode(&image.pixels),
                }),
                tabs: object
                    .tabs
                    .as_ref()
                    .map(|tabs| tabs.iter().map(|p| [p.x, p.y]).collect()),
                text: object.text.as_ref().map(TextFile::from),
            })
            .collect(),
        stock: StocksFile::from(&document.stock),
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
        .filter(|hex| hex.len() == 6 && hex.is_ascii())
        .ok_or_else(bad)?;
    let part = |k: usize| u8::from_str_radix(&hex[k..k + 2], 16).map_err(|_| bad());
    Ok([part(0)?, part(2)?, part(4)?])
}

/// The image of a file, if its pixels are base64 and as many as its size says.
fn image_of(file: ImageFile, object: u64) -> Result<Image, ProjectError> {
    let bad = |reason: &str| ProjectError::BadImage {
        object,
        reason: reason.to_string(),
    };
    let pixels = base64::decode(&file.pixels).ok_or_else(|| bad("its pixels are not base64"))?;
    if pixels.len() as u64 != u64::from(file.width) * u64::from(file.height) {
        return Err(bad(
            "the number of its pixels is not its width times its height",
        ));
    }
    Ok(Image {
        width: file.width,
        height: file.height,
        pixels: pixels.into(),
        width_mm: file.width_mm,
        height_mm: file.height_mm,
    })
}

/// Reads a project. A newer version is refused, and so is a file that is damaged.
pub fn load(text: &str) -> Result<Document, ProjectError> {
    let header: Header =
        serde_json::from_str(text).map_err(|e| ProjectError::NotAProject(e.to_string()))?;
    if header.format != FORMAT && header.format != OLD_FORMAT {
        return Err(ProjectError::NotAProject(format!(
            "the format is {:?}",
            header.format
        )));
    }
    if header.version > VERSION {
        return Err(ProjectError::NewerVersion(header.version));
    }
    if header.version < OLDEST {
        return Err(ProjectError::UnknownVersion(header.version));
    }
    let file: ProjectFile =
        serde_json::from_str(text).map_err(|e| ProjectError::NotAProject(e.to_string()))?;

    let mut layer_ids = HashSet::new();
    let mut layers = Vec::with_capacity(file.layers.len());
    for mut layer in file.layers {
        if header.version < 6 {
            let new = Cut::default();
            layer.cut.own = (layer.cut.power_percent, layer.cut.feed, layer.cut.passes)
                != (new.power_percent, new.feed, new.passes);
            layer.plot.own = layer.plot.passes != Plot::default().passes;
            layer.mill.own = layer.mill.cutting.is_some();
        }
        if !layer_ids.insert(layer.id) {
            return Err(ProjectError::Twice(layer.id));
        }
        layers.push(Layer {
            plot: Plot {
                enabled: layer.plot.enabled,
                tool: match layer.plot.tool {
                    ToolFile::Knife => Tool::Knife,
                    ToolFile::Pen => Tool::Pen,
                },
                passes: layer.plot.passes,
                fill: layer.plot.fill.map(|fill| Fill {
                    gap: fill.gap,
                    angle: fill.angle,
                    rings: false,
                }),
                own: layer.plot.own,
            },
            id: LayerId(layer.id),
            name: layer.name,
            color: colour(&layer.color)?,
            cut: Cut {
                enabled: layer.cut.enabled,
                power_percent: layer.cut.power_percent,
                feed: layer.cut.feed,
                passes: layer.cut.passes,
                kind: kind_of(layer.cut.kind),
                tabs: LaserTabs {
                    count: layer.cut.tabs.count,
                    width: layer.cut.tabs.width,
                },
                kerf: layer.cut.kerf,
                inside: layer.cut.inside,
                lead: layer.cut.lead,
                air: layer.cut.air,
                own: layer.cut.own,
            },
            mill: Mill::from(layer.mill),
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
        let image = object
            .image
            .map(|image| image_of(image, object.id))
            .transpose()?;
        objects.push(Object {
            id: ObjectId(object.id),
            layer: LayerId(object.layer),
            paths,
            image,
            transform: Affine::new(object.transform),
            tabs: object
                .tabs
                .map(|tabs| tabs.into_iter().map(|[x, y]| Point::new(x, y)).collect()),
            text: object.text.map(Text::from),
        });
    }
    Ok(Document {
        layers,
        objects,
        stock: file.stock.into(),
    })
}
