//! Random sequences of commands, made from a seed so that a failure can be repeated. After undoing
//! a whole sequence the document must be exactly the one at its start, and after redoing it exactly
//! the one at its end, to the last bit of every number.

use doc::{Affine, BezPath, Command, Cut, Document, Editor, Layer, LayerId, Object, ObjectId};
use std::f64::consts::PI;

/// xorshift64*, enough for tests and the same on every computer.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    /// A number with an awkward binary form, like 0.1 or 1/3, so that a computed inverse would not
    /// come back exactly.
    fn number(&mut self) -> f64 {
        (self.next() % 2000) as f64 / 7.3 - 130.0
    }
    fn chance(&mut self, percent: u64) -> bool {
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
fn command(random: &mut Random, editor: &mut Editor) -> Command {
    let document = editor.document().clone();
    match random.below(10) {
        0 | 1 => {
            let id = editor.new_object_id();
            let layer = some_layer(random, &document);
            let index = random.below(document.objects.len() + 2);
            let paths = (0..1 + random.below(3)).map(|_| path(random)).collect();
            Command::Insert(vec![(
                index,
                Object {
                    id,
                    layer,
                    paths,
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
                    enabled: random.chance(50),
                    power_percent: random.number(),
                    feed: random.number(),
                    passes: random.below(5) as u32,
                };
                Command::UpdateLayer(Layer {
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
        _ => Command::Batch(
            (0..2 + random.below(3))
                .map(|_| command(random, editor))
                .collect(),
        ),
    }
}

/// The states of the document along a sequence, the first one before any command.
fn run(seed: u64, steps: usize) -> (Editor, Vec<Document>) {
    let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut editor = Editor::new(Document::default());
    let mut states = vec![editor.document().clone()];
    for step in 0..steps {
        let command = command(&mut random, &mut editor);
        let before = editor.document().clone();
        match editor.apply(command) {
            Ok(()) => states.push(editor.document().clone()),
            Err(_) => assert_eq!(
                editor.document(),
                &before,
                "seed {seed}, step {step}: a failed command changed the document"
            ),
        }
    }
    (editor, states)
}

#[test]
fn undoing_a_whole_sequence_gives_back_exactly_the_start_and_redoing_it_exactly_the_end() {
    for seed in 1..=50 {
        let (mut editor, states) = run(seed, 300);
        assert!(
            states.len() > 100,
            "seed {seed}: too few commands succeeded to say anything"
        );

        for k in (0..states.len() - 1).rev() {
            assert!(editor.undo(), "seed {seed}: no undo at {k}");
            assert_eq!(
                editor.document(),
                &states[k],
                "seed {seed}: undo to state {k}"
            );
        }
        assert!(!editor.undo());
        for (k, state) in states.iter().enumerate().skip(1) {
            assert!(editor.redo(), "seed {seed}: no redo at {k}");
            assert_eq!(editor.document(), state, "seed {seed}: redo to state {k}");
        }
        assert!(!editor.redo());
    }
}

#[test]
fn undo_and_redo_in_any_order_always_give_the_state_of_that_place_in_the_history() {
    for seed in 51..=80 {
        let (mut editor, states) = run(seed, 200);
        let mut random = Random(seed);
        let mut at = states.len() - 1;
        for step in 0..1000 {
            if random.chance(50) {
                if editor.undo() {
                    at -= 1;
                }
            } else if editor.redo() {
                at += 1;
            }
            assert_eq!(
                editor.document(),
                &states[at],
                "seed {seed}, step {step}, at {at}"
            );
        }
    }
}
