use kurbo::{Affine, BezPath, Point};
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
    /// Rings along the outline from the middle out, instead of parallel lines; the angle does
    /// nothing then.
    pub rings: bool,
}

impl Default for Fill {
    fn default() -> Self {
        Fill {
            gap: 0.1,
            angle: 0.0,
            rings: false,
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

/// Places where a laser is dark on its way around a part, so that the part stays in the sheet. The
/// material is whole there, from the top to the bottom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaserTabs {
    /// As [`Tabs::count`].
    pub count: u32,
    /// Of the material that stays, in mm. A beam whose width the layer does not say takes a little
    /// of it from both sides.
    pub width: f64,
}

impl Default for LaserTabs {
    fn default() -> Self {
        LaserTabs {
            count: 0,
            width: 0.5,
        }
    }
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
    /// For a layer that cuts, on its closed shapes.
    pub tabs: LaserTabs,
    /// The width of the cut, in mm: the beam goes half of it beside the closed shapes of a layer
    /// that cuts, so that they come out in their size. 0 is along the curves.
    pub kerf: f64,
    /// The shapes are holes, so the beam goes inside them, and not outside as around parts.
    pub inside: bool,
    /// How far beside a closed shape the cut begins, in the waste, in mm; 0 is on its line.
    pub lead: f64,
    /// The air blows while the layer is done.
    pub air: bool,
    /// The values were set by hand, and a choice of a material leaves them.
    pub own: bool,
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
            tabs: LaserTabs::default(),
            kerf: 0.0,
            inside: false,
            lead: 0.0,
            air: false,
            own: false,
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
    /// The values were set by hand, and a choice of a material leaves them.
    pub own: bool,
}

impl Default for Plot {
    fn default() -> Self {
        Plot {
            enabled: false,
            tool: Tool::Knife,
            passes: 1,
            fill: None,
            own: false,
        }
    }
}

/// What a mill does with the curves of a layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MillOperation {
    /// Cuts out a part: the tool goes around the closed shapes outside them, a hole inside it.
    #[default]
    Outside,
    /// Cuts out a window: the tool goes around the closed shapes inside them.
    Inside,
    /// The middle of the tool follows the curves, open or closed.
    On,
    /// Takes away all the material inside the closed shapes; a shape inside another is an
    /// island and stays.
    Pocket,
    /// Drills a hole in the middle of every closed shape.
    Drill,
    /// Follows the curves at a small depth, usually with a V bit.
    Engrave,
    /// Carves the closed shapes with a V bit, as deep as they are wide there but not deeper than the depth.
    VCarve,
}

/// Small bridges that hold a part that is cut out in the sheet, so that it does not come loose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tabs {
    /// On every closed shape that is cut out, evenly; 0 is none. An object with tabs of its own
    /// ([`Object::tabs`]) has those instead.
    pub count: u32,
    /// Of the material that stays, along the cut, in mm.
    pub width: f64,
    /// Of the material that stays, from the bottom of the cut, in mm.
    pub height: f64,
}

impl Default for Tabs {
    fn default() -> Self {
        Tabs {
            count: 0,
            width: 4.0,
            height: 1.0,
        }
    }
}

/// How a mill cuts a material with a tool.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cutting {
    /// Along the material and down into it, in mm/min.
    pub feed: f64,
    pub plunge: f64,
    /// The speed of the spindle.
    pub rpm: u32,
    /// How deep it cuts in one pass, in mm.
    pub pass_depth: f64,
}

/// What a mill does with a layer, beside [`Cut`] and [`Plot`].
#[derive(Debug, Clone, PartialEq)]
pub struct Mill {
    /// A layer is milled only when the user has switched it on.
    pub enabled: bool,
    pub operation: MillOperation,
    /// The number of a tool of the mill.
    pub tool: u32,
    /// How this layer is cut, when not with the values that the tool has in the settings.
    pub cutting: Option<Cutting>,
    /// How deep the cut goes below the top of the material, in mm.
    pub depth: f64,
    /// The depth is the thickness of the material, and follows a change of it.
    pub through: bool,
    /// For a cut outside, inside or on the curves of closed shapes.
    pub tabs: Tabs,
    /// For a cut outside or inside and a pocket: the round tool also clears the inside corners, a
    /// little into the material, so that a part with square corners fits in.
    pub dogbones: bool,
    /// For a cut outside or inside and a pocket: climb milling, where the teeth move
    /// against the feed, instead of conventional milling, where they move along with it.
    pub climb: bool,
    /// How steeply the tool goes down along its way, in degrees; 0 is straight down.
    pub ramp: f64,
    /// What is left at the walls and taken by a last pass at the full depth, in mm; 0 is no such pass.
    pub finish: f64,
    /// The values were set by hand, and a choice of a material leaves them.
    pub own: bool,
}

impl Default for Mill {
    /// Off and shallow: the first thing a user does with a new layer must not go through.
    fn default() -> Self {
        Mill {
            enabled: false,
            operation: MillOperation::Outside,
            tool: 1,
            cutting: None,
            depth: 1.0,
            through: false,
            tabs: Tabs::default(),
            dogbones: false,
            climb: false,
            ramp: 0.0,
            finish: 0.0,
            own: false,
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
    pub mill: Mill,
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
    /// Where the tabs of its outline are, when they were placed by hand: points on its curves,
    /// before the matrix. `None` leaves them to the layer, an empty list is no tabs.
    pub tabs: Option<Vec<Point>>,
    /// What its curves were made of, so that it can be changed. The curves are cut also without the font.
    pub text: Option<Text>,
}

/// To where the lines of a text are aligned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    /// Its lines are divided by `\n`.
    pub content: String,
    /// The name of the font in the list of the computer, with its style.
    pub font: String,
    /// Of a capital letter, in mm.
    pub height: f64,
    /// Added between two letters, in percent of the height.
    pub spacing: f64,
    /// In percent of the distance that the font has.
    pub line_spacing: f64,
    pub align: TextAlign,
}

/// The material that lies on a machine of one kind.
#[derive(Debug, Clone, PartialEq)]
pub struct Stock {
    /// Its name in the library of the machine, or none.
    pub material: Option<String>,
    /// In mm. A plotter does not use it.
    pub thickness: f64,
}

impl Stock {
    fn of(thickness: f64) -> Self {
        Stock {
            material: None,
            thickness,
        }
    }
}

/// The material for each kind of machine, named as the settings of a layer for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Stocks {
    pub cut: Stock,
    pub plot: Stock,
    pub mill: Stock,
}

impl Default for Stocks {
    fn default() -> Self {
        Stocks {
            cut: Stock::of(3.0),
            plot: Stock::of(0.0),
            mill: Stock::of(6.0),
        }
    }
}

/// The order of the layers is the order of cutting, and the order of the objects is the order in
/// which they are drawn and, within a layer, cut. Every object is on a layer of the document.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub layers: Vec<Layer>,
    pub objects: Vec<Object>,
    pub stock: Stocks,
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
