use crate::model::{Document, Layer, LayerId, Object, ObjectId, Stocks};
use kurbo::{Affine, Point};
use std::collections::HashSet;
use std::fmt;

/// A change of a document. [`Document::apply`] returns the command that undoes it.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Objects at these places, in increasing order of the place, each place counted with the
    /// objects before it already in.
    Insert(Vec<(usize, Object)>),
    Remove(Vec<ObjectId>),
    /// `by` comes after the matrix that each object has.
    Transform {
        ids: Vec<ObjectId>,
        by: Affine,
    },
    SetTransforms(Vec<(ObjectId, Affine)>),
    SetObjectLayers(Vec<(ObjectId, LayerId)>),
    /// The tabs that objects have of their own, or `None` for those of the layer.
    SetTabs(Vec<(ObjectId, Option<Vec<Point>>)>),
    InsertLayer(usize, Layer),
    /// The layer and all its objects.
    RemoveLayer(LayerId),
    /// The name, colour and cut of the layer with this id.
    UpdateLayer(Layer),
    MoveLayer {
        id: LayerId,
        to: usize,
    },
    /// The materials that the job is for.
    SetStock(Stocks),
    /// Several changes as one step of undo.
    Batch(Vec<Command>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    UnknownObject(ObjectId),
    UnknownLayer(LayerId),
    DuplicateObject(ObjectId),
    DuplicateLayer(LayerId),
    OutOfRange {
        index: usize,
        len: usize,
    },
    /// The places of an insert are not in increasing order.
    OutOfOrder,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnknownObject(id) => write!(f, "there is no object {}", id.0),
            Error::UnknownLayer(id) => write!(f, "there is no layer {}", id.0),
            Error::DuplicateObject(id) => write!(f, "the object {} is there more than once", id.0),
            Error::DuplicateLayer(id) => write!(f, "the layer {} is there more than once", id.0),
            Error::OutOfRange { index, len } => write!(f, "place {index} is out of 0 to {len}"),
            Error::OutOfOrder => write!(f, "the places are not in increasing order"),
        }
    }
}

impl std::error::Error for Error {}

/// The places of the objects, each object there and only once.
fn object_places(
    document: &Document,
    ids: impl IntoIterator<Item = ObjectId>,
) -> Result<Vec<usize>, Error> {
    let mut seen = HashSet::new();
    ids.into_iter()
        .map(|id| {
            if !seen.insert(id) {
                return Err(Error::DuplicateObject(id));
            }
            document.object_index(id).ok_or(Error::UnknownObject(id))
        })
        .collect()
}

impl Document {
    /// Carries out a command and returns the one that undoes it. A command that cannot be carried
    /// out changes nothing: everything is checked before the first change, and the parts of a
    /// batch that were done are undone.
    pub fn apply(&mut self, command: Command) -> Result<Command, Error> {
        match command {
            Command::Insert(items) => self.insert(items),
            Command::Remove(ids) => {
                let mut places = object_places(self, ids)?;
                places.sort_unstable();
                // From the last, so that the places before it do not move.
                let mut removed: Vec<(usize, Object)> = places
                    .iter()
                    .rev()
                    .map(|&i| (i, self.objects.remove(i)))
                    .collect();
                removed.reverse();
                Ok(Command::Insert(removed))
            }
            Command::Transform { ids, by } => {
                let places = object_places(self, ids)?;
                let before = places
                    .into_iter()
                    .map(|i| {
                        let object = &mut self.objects[i];
                        let old = object.transform;
                        object.transform = by * old;
                        (object.id, old)
                    })
                    .collect();
                Ok(Command::SetTransforms(before))
            }
            Command::SetTransforms(items) => {
                let places = object_places(self, items.iter().map(|(id, _)| *id))?;
                let before = places
                    .into_iter()
                    .zip(items)
                    .map(|(i, (id, transform))| {
                        (
                            id,
                            std::mem::replace(&mut self.objects[i].transform, transform),
                        )
                    })
                    .collect();
                Ok(Command::SetTransforms(before))
            }
            Command::SetObjectLayers(items) => {
                let places = object_places(self, items.iter().map(|(id, _)| *id))?;
                if let Some((_, layer)) =
                    items.iter().find(|(_, layer)| self.layer(*layer).is_none())
                {
                    return Err(Error::UnknownLayer(*layer));
                }
                let before = places
                    .into_iter()
                    .zip(items)
                    .map(|(i, (id, layer))| {
                        (id, std::mem::replace(&mut self.objects[i].layer, layer))
                    })
                    .collect();
                Ok(Command::SetObjectLayers(before))
            }
            Command::SetTabs(items) => {
                let places = object_places(self, items.iter().map(|(id, _)| *id))?;
                let before = places
                    .into_iter()
                    .zip(items)
                    .map(|(i, (id, tabs))| (id, std::mem::replace(&mut self.objects[i].tabs, tabs)))
                    .collect();
                Ok(Command::SetTabs(before))
            }
            Command::InsertLayer(index, layer) => {
                if self.layer(layer.id).is_some() {
                    return Err(Error::DuplicateLayer(layer.id));
                }
                if index > self.layers.len() {
                    return Err(Error::OutOfRange {
                        index,
                        len: self.layers.len(),
                    });
                }
                let id = layer.id;
                self.layers.insert(index, layer);
                Ok(Command::RemoveLayer(id))
            }
            Command::RemoveLayer(id) => {
                let index = self.layer_index(id).ok_or(Error::UnknownLayer(id))?;
                let ids: Vec<ObjectId> = self
                    .objects
                    .iter()
                    .filter(|object| object.layer == id)
                    .map(|object| object.id)
                    .collect();
                let objects_back = self.apply(Command::Remove(ids))?;
                let layer = self.layers.remove(index);
                // The layer first, then its objects, which need it.
                Ok(Command::Batch(vec![
                    Command::InsertLayer(index, layer),
                    objects_back,
                ]))
            }
            Command::UpdateLayer(layer) => {
                let index = self
                    .layer_index(layer.id)
                    .ok_or(Error::UnknownLayer(layer.id))?;
                Ok(Command::UpdateLayer(std::mem::replace(
                    &mut self.layers[index],
                    layer,
                )))
            }
            Command::MoveLayer { id, to } => {
                let from = self.layer_index(id).ok_or(Error::UnknownLayer(id))?;
                if to >= self.layers.len() {
                    return Err(Error::OutOfRange {
                        index: to,
                        len: self.layers.len(),
                    });
                }
                let layer = self.layers.remove(from);
                self.layers.insert(to, layer);
                Ok(Command::MoveLayer { id, to: from })
            }
            Command::SetStock(stock) => {
                Ok(Command::SetStock(std::mem::replace(&mut self.stock, stock)))
            }
            Command::Batch(commands) => {
                let mut inverses = Vec::with_capacity(commands.len());
                for command in commands {
                    match self.apply(command) {
                        Ok(inverse) => inverses.push(inverse),
                        Err(error) => {
                            for inverse in inverses.into_iter().rev() {
                                self.apply(inverse)
                                    .expect("the inverse of a command that was done can be done");
                            }
                            return Err(error);
                        }
                    }
                }
                inverses.reverse();
                Ok(Command::Batch(inverses))
            }
        }
    }

    fn insert(&mut self, items: Vec<(usize, Object)>) -> Result<Command, Error> {
        let mut seen = HashSet::new();
        let mut last = None;
        for (k, (index, object)) in items.iter().enumerate() {
            if !seen.insert(object.id) || self.object(object.id).is_some() {
                return Err(Error::DuplicateObject(object.id));
            }
            if self.layer(object.layer).is_none() {
                return Err(Error::UnknownLayer(object.layer));
            }
            if last.is_some_and(|last| *index <= last) {
                return Err(Error::OutOfOrder);
            }
            let len = self.objects.len() + k;
            if *index > len {
                return Err(Error::OutOfRange { index: *index, len });
            }
            last = Some(*index);
        }
        let ids = items.iter().map(|(_, object)| object.id).collect();
        for (index, object) in items {
            self.objects.insert(index, object);
        }
        Ok(Command::Remove(ids))
    }
}
