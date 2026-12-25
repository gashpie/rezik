//! A generator of random commands from a seed, shared by the tests of the history and of the
//! project format.
#![allow(dead_code)] // every test binary uses a different part

use doc::{
    Affine, BezPath, Command, Cut, Document, Editor, Engrave, Image, Kind, Layer, LayerId, Object,
    ObjectId, Shading,
};
use std::f64::consts::PI;

/// xorshift64*, enough for tests and the same on every computer.
pub struct Random(pub u64);

impl Random {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    /// A number with an awkward binary form, like 0.1 or 1/3, so that a computed inverse would not
    /// come back exactly.
    pub fn number(&mut self) -> f64 {
        (self.next() % 2000) as f64 / 7.3 - 130.0
    }
    pub fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
}

fn matrix(random: &mut Random) -> Affine {
    match random.below(5) {
        0 => Affine::rotate(random.number() / 100.0 * PI),
        1 => {
            Affine::scale_non_uniform(random.number() / 50.0 + 0.01, random.number() / 50.0 - 0.01)
        }
        2 => Affine::FLIP_X,
        3 => Affine::translate((random.number(), random.number())),
        _ => Affine::new([
            random.number(),
            random.number(),
            random.number(),
            random.number(),
            random.number(),
            random.number(),
        ]),
    }
}

fn path(random: &mut Random) -> BezPath {
    let mut path = BezPath::new();
    path.move_to((random.number(), random.number()));
    path.line_to((random.number(), random.number()));
    path.curve_to(
        (random.number(), random.number()),
        (random.number(), random.number()),
        (random.number(), random.number()),
    );
    if random.chance(50) {
        path.close_path();
    }
    path
}

/// A small image with random shades.
fn image(random: &mut Random) -> Image {
    let (width, height) = (1 + random.below(6) as u32, 1 + random.below(6) as u32);
    let pixels: Vec<u8> = (0..width * height).map(|_| random.next() as u8).collect();
    Image {
        width,
        height,
        pixels: pixels.into(),
        width_mm: random.number().abs() + 0.1,
        height_mm: random.number().abs() + 0.1,
    }
}

fn kind(random: &mut Random) -> Kind {
    if random.chance(60) {
        return Kind::Cut;
    }
    if random.chance(30) {
        return Kind::Fill(doc::Fill {
            gap: random.number().abs() + 0.05,
            angle: random.number(),
            rings: false,
        });
    }
    Kind::Engrave(Engrave {
        lines_per_mm: random.number().abs() + 0.5,
        shading: [Shading::Grey, Shading::Threshold, Shading::Dither][random.below(3)],
        overscan: random.number().abs(),
    })
}

fn some_object(random: &mut Random, document: &Document) -> ObjectId {
    if document.objects.is_empty() || random.chance(5) {
        ObjectId(9_999_999) // not there
    } else {
        document.objects[random.below(document.objects.len())].id
    }
}

fn some_layer(random: &mut Random, document: &Document) -> LayerId {
    if document.layers.is_empty() || random.chance(5) {
        LayerId(9_999_999)
    } else {
        document.layers[random.below(document.layers.len())].id
    }
}

/// A command for the document as it is, sometimes one that cannot be done.
pub fn command(random: &mut Random, editor: &mut Editor) -> Command {
    let document = editor.document().clone();
    match random.below(11) {
        0 | 1 => {
            let id = editor.new_object_id();
            let layer = some_layer(random, &document);
            let index = random.below(document.objects.len() + 2);
            // One object in four is an image, and the others are curves.
            let image = random.chance(25).then(|| image(random));
            let paths = match image {
                Some(_) => Vec::new(),
                None => (0..1 + random.below(3)).map(|_| path(random)).collect(),
            };
            Command::Insert(vec![(
                index,
                Object {
                    tabs: None,
                    text: None,
                    id,
                    layer,
                    paths,
                    image,
                    transform: matrix(random),
                },
            )])
        }
        2 => Command::Remove(
            (0..1 + random.below(2))
                .map(|_| some_object(random, &document))
                .collect(),
        ),
        3 | 4 => Command::Transform {
            ids: (0..1 + random.below(3))
                .map(|_| some_object(random, &document))
                .collect(),
            by: matrix(random),
        },
        5 => Command::SetObjectLayers(vec![(
            some_object(random, &document),
            some_layer(random, &document),
        )]),
        6 => {
            let id = editor.new_layer_id();
            let layer = Layer {
                plot: doc::Plot::default(),
                mill: doc::Mill::default(),
                id,
                name: format!("layer {}", id.0),
                color: [1, 2, 3],
                cut: Cut::default(),
            };
            Command::InsertLayer(random.below(document.layers.len() + 2), layer)
        }
        7 => {
            if random.chance(70) {
                let id = some_layer(random, &document);
                let cut = Cut {
                    kerf: 0.0,
                    inside: false,
                    lead: 0.0,
                    air: false,
                    tabs: Default::default(),
                    own: random.chance(50),
                    enabled: random.chance(50),
                    power_percent: random.number(),
                    feed: random.number(),
                    passes: random.below(5) as u32,
                    kind: kind(random),
                };
                Command::UpdateLayer(Layer {
                    plot: doc::Plot::default(),
                    mill: doc::Mill::default(),
                    id,
                    name: format!("renamed {}", random.next() % 100),
                    color: [9, 8, 7],
                    cut,
                })
            } else {
                Command::RemoveLayer(some_layer(random, &document))
            }
        }
        8 => Command::MoveLayer {
            id: some_layer(random, &document),
            to: random.below(document.layers.len() + 1),
        },
        9 => {
            let mut stock = document.stock.clone();
            stock.cut.thickness = random.number();
            Command::SetStock(stock)
        }
        _ => Command::Batch(
            (0..2 + random.below(3))
                .map(|_| command(random, editor))
                .collect(),
        ),
    }
}

/// A document made by a random sequence of commands from this seed.
pub fn random_document(seed: u64, steps: usize) -> Document {
    let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut editor = Editor::new(Document::default());
    for _ in 0..steps {
        let command = command(&mut random, &mut editor);
        let _ = editor.apply(command);
    }
    editor.document().clone()
}
