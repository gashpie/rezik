//! Random sequences of commands, made from a seed so that a failure can be repeated. After undoing
//! a whole sequence the document must be exactly the one at its start, and after redoing it exactly
//! the one at its end, to the last bit of every number.

mod common;

use common::{Random, command};
use doc::{Document, Editor};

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
        // A sequence may remove a layer with most of the objects on it, after which more commands
        // fail: at least a quarter of them must still have succeeded.
        assert!(
            states.len() > 75,
            "seed {seed}: only {} commands succeeded, too few to say anything",
            states.len()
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
