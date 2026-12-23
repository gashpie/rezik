use crate::command::{Command, Error};
use crate::model::{Document, LayerId, ObjectId};

/// A document with its history of undo and redo, and the ids for new things.
pub struct Editor {
    document: Document,
    undo: Vec<Command>,
    redo: Vec<Command>,
    next_id: u64,
    revision: u64,
}

impl Editor {
    /// An editor of a document, which gives new ids above the ones in it.
    pub fn new(document: Document) -> Self {
        let highest = document
            .layers
            .iter()
            .map(|layer| layer.id.0)
            .chain(document.objects.iter().map(|object| object.id.0))
            .max()
            .unwrap_or(0);
        Editor {
            document,
            undo: Vec::new(),
            redo: Vec::new(),
            next_id: highest + 1,
            revision: 0,
        }
    }

    pub fn document(&self) -> &Document {
        &self.document
    }

    /// Grows with every change, also with an undo and a redo.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Carries out a command as one step of the history. What could be redone is dropped.
    pub fn apply(&mut self, command: Command) -> Result<(), Error> {
        let inverse = self.document.apply(command)?;
        self.undo.push(inverse);
        self.redo.clear();
        self.revision += 1;
        Ok(())
    }

    /// Carries out a command as a part of the last step of the history: one undo takes both back.
    pub fn amend(&mut self, command: Command) -> Result<(), Error> {
        let last = self.undo.pop();
        let done = self.apply(command);
        if let Some(last) = last {
            let step = match done {
                Ok(()) => {
                    let inverse = self.undo.pop().expect("the command that was just done");
                    Command::Batch(vec![inverse, last])
                }
                Err(_) => last,
            };
            self.undo.push(step);
        }
        done
    }

    pub fn undo(&mut self) -> bool {
        Self::step(
            &mut self.document,
            &mut self.undo,
            &mut self.redo,
            &mut self.revision,
        )
    }

    pub fn redo(&mut self) -> bool {
        Self::step(
            &mut self.document,
            &mut self.redo,
            &mut self.undo,
            &mut self.revision,
        )
    }

    /// Takes the last command of `from`, carries it out, and puts its inverse on `to`.
    fn step(
        document: &mut Document,
        from: &mut Vec<Command>,
        to: &mut Vec<Command>,
        revision: &mut u64,
    ) -> bool {
        let Some(command) = from.pop() else {
            return false;
        };
        let inverse = document
            .apply(command)
            .expect("a command of the history fits the document, which only the history changes");
        to.push(inverse);
        *revision += 1;
        true
    }

    pub fn new_object_id(&mut self) -> ObjectId {
        ObjectId(self.next())
    }

    pub fn new_layer_id(&mut self) -> LayerId {
        LayerId(self.next())
    }

    fn next(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
}
