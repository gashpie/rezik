use kurbo::{Affine, BezPath};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LayerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjectId(pub u64);

/// How the pixels of an image become power.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shading {
    /// The darker a pixel, the more power.
    Grey,
    /// Full power for a pixel darker than the middle, none for a lighter one.
    Threshold,
    /// Full power or none, with the error spread to the pixels around (Floyd and Steinberg), so
    /// that an area looks as dark as the image.
    Dither,
}

/// How the images of a layer are engraved.
#[derive(Debug, Clone, PartialEq)]
pub struct Engrave {
    /// Lines per millimetre, across and along a line.
    pub lines_per_mm: f64,
    pub shading: Shading,
    /// How far the head runs past both ends of a line, in mm, to be at speed over the image.
    pub overscan: f64,
}

impl Default for Engrave {
    fn default() -> Self {
        Engrave {
            lines_per_mm: 10.0,
            shading: Shading::Dither,
            overscan: 2.5,
        }
    }
}

/// How the closed shapes of a layer are filled with lines.
#[derive(Debug, Clone, PartialEq)]
pub struct Fill {
    /// Between two lines, in mm.
    pub gap: f64,
    /// Of the lines to the x axis, in degrees.
    pub angle: f64,
}

impl Default for Fill {
    fn default() -> Self {
        Fill {
            gap: 0.1,
            angle: 0.0,
        }
    }
}

/// What a layer does with its objects.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Kind {
    /// Follows the curves. Images of the layer are left out.
    #[default]
    Cut,
    /// Engraves the images, line by line. Curves of the layer are left out.
    Engrave(Engrave),
    /// Fills the closed shapes of every object with parallel lines; a path inside another is a
    /// hole. Open paths and images of the layer are left out.
    Fill(Fill),
}

/// How a layer is cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Cut {
    /// A layer is cut only when the user has switched it on.
    pub enabled: bool,
    /// 0 to 100, of the full power of the machine.
    pub power_percent: f64,
    /// In mm/min.
    pub feed: f64,
    pub passes: u32,
    pub kind: Kind,
}

impl Default for Cut {
    /// Off, and with a low power: the first thing a user does with a new layer must not burn it.
    fn default() -> Self {
        Cut {
            enabled: false,
            power_percent: 10.0,
            feed: 600.0,
            passes: 1,
            kind: Kind::Cut,
        }
    }
}

/// Which tool of the plotter does a layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    /// A drag knife: the way of its holder is compensated for the offset of the blade.
    #[default]
    Knife,
    /// A pen: the holder goes along the drawing as it is.
    Pen,
}

/// What a plotter does with a layer. It is kept beside [`Cut`], so that one project goes to the
/// laser and to the plotter with settings of its own for each.
#[derive(Debug, Clone, PartialEq)]
pub struct Plot {
    /// A layer is cut or drawn only when the user has switched it on.
    pub enabled: bool,
    pub tool: Tool,
    pub passes: u32,
    /// The pen also fills the closed shapes with lines. A knife does not.
    pub fill: Option<Fill>,
}

impl Default for Plot {
    fn default() -> Self {
        Plot {
            enabled: false,
            tool: Tool::Knife,
            passes: 1,
            fill: None,
        }
    }
}

/// An image in shades of grey.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    /// In pixels.
    pub width: u32,
    pub height: u32,
    /// Row by row from the top: 0 is black, 255 is white. Shared, so that a copy of a document
    /// does not copy the pixels.
    pub pixels: Arc<[u8]>,
    /// The size before the matrix of its object, in mm, from (0, 0).
    pub width_mm: f64,
    pub height_mm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub id: LayerId,
    pub name: String,
    /// The colour it is drawn in, as red, green and blue.
    pub color: [u8; 3],
    pub cut: Cut,
    pub plot: Plot,
}

/// The original curves of a drawing in millimetres, or an image, and the matrix that places them.
#[derive(Debug, Clone, PartialEq)]
pub struct Object {
    pub id: ObjectId,
    pub layer: LayerId,
    pub paths: Vec<BezPath>,
    /// An object is either curves or an image; an image has no paths.
    pub image: Option<Image>,
    pub transform: Affine,
}

/// The order of the layers is the order of cutting, and the order of the objects is the order in
/// which they are drawn and, within a layer, cut. Every object is on a layer of the document.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub layers: Vec<Layer>,
    pub objects: Vec<Object>,
}

impl Document {
    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.layers.iter().find(|layer| layer.id == id)
    }

    pub fn object(&self, id: ObjectId) -> Option<&Object> {
        self.objects.iter().find(|object| object.id == id)
    }

    pub(crate) fn layer_index(&self, id: LayerId) -> Option<usize> {
        self.layers.iter().position(|layer| layer.id == id)
    }

    pub(crate) fn object_index(&self, id: ObjectId) -> Option<usize> {
        self.objects.iter().position(|object| object.id == id)
    }
}
