//! Document model, commands with undo and project format.
//!
//! A [`Document`] is changed only by [`Command`]s. Every command returns its inverse, which holds
//! the state that it replaced instead of computing it back, so that an undo gives exactly the
//! document there was. The [`Editor`] keeps the history.

pub mod base64;
mod command;
mod editor;
mod geometry;
mod image;
mod model;
mod print;
pub mod project;

pub use command::{Command, Error};
pub use editor::Editor;
pub use geom::align::{Align, Axis};
pub use geometry::{
    align, distribute, import_curves, import_svg, object_bounds, palette_colour, pick, pick_inside,
};
pub use image::{ImageError, import_image};
pub use kurbo::{Affine, BezPath, PathEl, Point, Rect, Shape};
pub use model::{
    Cut, Cutting, Document, Engrave, Fill, Image, Kind, LaserTabs, Layer, LayerId, Mill,
    MillOperation, Object, ObjectId, Plot, Shading, Stock, Stocks, Tabs, Text, TextAlign, Tool,
};
pub use print::print_svg;
