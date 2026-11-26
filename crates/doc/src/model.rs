use kurbo::{Affine, BezPath};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LayerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjectId(pub u64);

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
}

impl Default for Cut {
    /// Off, and with a low power: the first thing a user does with a new layer must not burn it.
    fn default() -> Self {
        Cut {
            enabled: false,
            power_percent: 10.0,
            feed: 600.0,
            passes: 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub id: LayerId,
    pub name: String,
    /// The colour it is drawn in, as red, green and blue.
    pub color: [u8; 3],
    pub cut: Cut,
}

/// The original curves of a drawing in millimetres and the matrix that places them.
#[derive(Debug, Clone, PartialEq)]
pub struct Object {
    pub id: ObjectId,
    pub layer: LayerId,
    pub paths: Vec<BezPath>,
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
