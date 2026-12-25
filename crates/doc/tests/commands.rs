use doc::{
    Affine, BezPath, Command, Cut, Document, Engrave, Error, Kind, Layer, LayerId, Object, ObjectId,
};

fn layer(id: u64, name: &str) -> Layer {
    Layer {
        plot: doc::Plot::default(),
        mill: doc::Mill::default(),
        id: LayerId(id),
        name: name.to_string(),
        color: [10, 20, 30],
        cut: Cut::default(),
    }
}

fn square() -> BezPath {
    BezPath::from_svg("M 0 0 L 10 0 L 10 10 L 0 10 Z").unwrap()
}

fn object(id: u64, layer: u64) -> Object {
    Object {
        tabs: None,
        text: None,
        id: ObjectId(id),
        layer: LayerId(layer),
        paths: vec![square()],
        image: None,
        transform: Affine::IDENTITY,
    }
}

/// Two layers, `cut` (1) and `mark` (2), and three objects: 10 and 11 on `cut`, 12 on `mark`.
fn sample() -> Document {
    Document {
        stock: Default::default(),
        layers: vec![layer(1, "cut"), layer(2, "mark")],
        objects: vec![object(10, 1), object(11, 1), object(12, 2)],
    }
}

fn ids(document: &Document) -> Vec<u64> {
    document.objects.iter().map(|o| o.id.0).collect()
}

fn layer_ids(document: &Document) -> Vec<u64> {
    document.layers.iter().map(|l| l.id.0).collect()
}

/// Applies a command, checks that its inverse brings back exactly the document before it, and
/// gives the document after it.
fn round_trip(command: Command) -> Document {
    let before = sample();
    let mut document = before.clone();
    let inverse = document.apply(command).unwrap();
    let after = document.clone();
    let again = document.apply(inverse).unwrap();
    assert_eq!(
        document, before,
        "the inverse does not bring back the document"
    );
    document.apply(again).unwrap();
    assert_eq!(
        document, after,
        "the inverse of the inverse does not bring back the change"
    );
    after
}

#[test]
fn a_new_layer_is_off_with_a_low_power() {
    assert_eq!(
        Cut::default(),
        Cut {
            kerf: 0.0,
            inside: false,
            lead: 0.0,
            air: false,
            tabs: Default::default(),
            own: false,
            enabled: false,
            power_percent: 10.0,
            feed: 600.0,
            passes: 1,
            kind: Kind::Cut,
        }
    );
}

#[test]
fn objects_are_inserted_where_they_are_told_to_and_removed_from_there() {
    let after = round_trip(Command::Insert(vec![
        (0, object(20, 2)),
        (2, object(21, 1)),
    ]));
    assert_eq!(ids(&after), [20, 10, 21, 11, 12]);

    let after = round_trip(Command::Remove(vec![ObjectId(12), ObjectId(10)]));
    assert_eq!(ids(&after), [11]);
}

#[test]
fn a_transform_comes_after_the_matrix_that_an_object_has() {
    let mut document = sample();
    document.objects[0].transform = Affine::rotate(0.3);
    let by = Affine::translate((5.0, 7.0));

    let inverse = document
        .apply(Command::Transform {
            ids: vec![ObjectId(10)],
            by,
        })
        .unwrap();

    assert_eq!(document.objects[0].transform, by * Affine::rotate(0.3));
    // The inverse holds the matrix that was there, not a computed one, so it is exact.
    assert_eq!(
        inverse,
        Command::SetTransforms(vec![(ObjectId(10), Affine::rotate(0.3))])
    );
    round_trip(Command::Transform {
        ids: vec![ObjectId(10), ObjectId(12)],
        by: Affine::scale_non_uniform(-1.0, 3.7),
    });
    round_trip(Command::SetTransforms(vec![(
        ObjectId(11),
        Affine::new([1.0, 2.0, 3.0, 4.0, 5.0, 6.0]),
    )]));
}

#[test]
fn objects_move_to_another_layer_and_back() {
    let after = round_trip(Command::SetObjectLayers(vec![
        (ObjectId(10), LayerId(2)),
        (ObjectId(12), LayerId(1)),
    ]));

    assert_eq!(after.object(ObjectId(10)).unwrap().layer, LayerId(2));
    assert_eq!(after.object(ObjectId(12)).unwrap().layer, LayerId(1));
}

#[test]
fn layers_are_inserted_updated_and_moved() {
    let after = round_trip(Command::InsertLayer(1, layer(3, "engrave")));
    assert_eq!(layer_ids(&after), [1, 3, 2]);

    let mut renamed = layer(2, "marks");
    renamed.cut = Cut {
        kerf: 0.0,
        inside: false,
        lead: 0.0,
        air: false,
        tabs: Default::default(),
        own: false,
        enabled: true,
        power_percent: 80.0,
        feed: 300.0,
        passes: 2,
        kind: Kind::Engrave(Engrave::default()),
    };
    let after = round_trip(Command::UpdateLayer(renamed.clone()));
    assert_eq!(after.layer(LayerId(2)), Some(&renamed));

    let after = round_trip(Command::MoveLayer {
        id: LayerId(1),
        to: 1,
    });
    assert_eq!(layer_ids(&after), [2, 1]);
}

#[test]
fn removing_a_layer_removes_its_objects_and_the_undo_brings_them_back_where_they_were() {
    let after = round_trip(Command::RemoveLayer(LayerId(1)));

    assert_eq!(layer_ids(&after), [2]);
    assert_eq!(ids(&after), [12]);
}

#[test]
fn a_batch_is_one_step_and_its_inverse_undoes_it_in_the_opposite_order() {
    let after = round_trip(Command::Batch(vec![
        Command::InsertLayer(2, layer(3, "new")),
        Command::Insert(vec![(3, object(30, 3))]),
        Command::Transform {
            ids: vec![ObjectId(30)],
            by: Affine::rotate(1.0),
        },
    ]));

    assert_eq!(layer_ids(&after), [1, 2, 3]);
    assert_eq!(ids(&after), [10, 11, 12, 30]);
}

/// Every one of these fails, and leaves the document as it was.
#[test]
fn a_command_that_cannot_be_done_changes_nothing() {
    let failures = [
        (
            Command::Remove(vec![ObjectId(10), ObjectId(99)]),
            Error::UnknownObject(ObjectId(99)),
        ),
        (
            Command::Remove(vec![ObjectId(10), ObjectId(10)]),
            Error::DuplicateObject(ObjectId(10)),
        ),
        (
            Command::Insert(vec![(0, object(10, 1))]),
            Error::DuplicateObject(ObjectId(10)),
        ),
        (
            Command::Insert(vec![(0, object(20, 9))]),
            Error::UnknownLayer(LayerId(9)),
        ),
        (
            Command::Insert(vec![(0, object(20, 1)), (0, object(20, 1))]),
            Error::DuplicateObject(ObjectId(20)),
        ),
        (
            Command::Insert(vec![(9, object(20, 1))]),
            Error::OutOfRange { index: 9, len: 3 },
        ),
        (
            Command::Insert(vec![(2, object(20, 1)), (1, object(21, 1))]),
            Error::OutOfOrder,
        ),
        (
            Command::Transform {
                ids: vec![ObjectId(99)],
                by: Affine::IDENTITY,
            },
            Error::UnknownObject(ObjectId(99)),
        ),
        (
            Command::Transform {
                ids: vec![ObjectId(10), ObjectId(10)],
                by: Affine::IDENTITY,
            },
            Error::DuplicateObject(ObjectId(10)),
        ),
        (
            Command::SetObjectLayers(vec![(ObjectId(10), LayerId(9))]),
            Error::UnknownLayer(LayerId(9)),
        ),
        (
            Command::InsertLayer(0, layer(2, "again")),
            Error::DuplicateLayer(LayerId(2)),
        ),
        (
            Command::InsertLayer(3, layer(3, "far")),
            Error::OutOfRange { index: 3, len: 2 },
        ),
        (
            Command::RemoveLayer(LayerId(9)),
            Error::UnknownLayer(LayerId(9)),
        ),
        (
            Command::UpdateLayer(layer(9, "none")),
            Error::UnknownLayer(LayerId(9)),
        ),
        (
            Command::MoveLayer {
                id: LayerId(1),
                to: 2,
            },
            Error::OutOfRange { index: 2, len: 2 },
        ),
    ];
    for (command, error) in failures {
        let mut document = sample();
        let shown = format!("{command:?}");

        assert_eq!(document.apply(command), Err(error), "{shown}");
        assert_eq!(document, sample(), "{shown} changed the document");
    }
}

#[test]
fn a_batch_that_fails_in_the_middle_is_undone_as_a_whole() {
    let mut document = sample();

    let result = document.apply(Command::Batch(vec![
        Command::Remove(vec![ObjectId(11)]),
        Command::MoveLayer {
            id: LayerId(2),
            to: 0,
        },
        Command::Remove(vec![ObjectId(99)]),
        Command::Remove(vec![ObjectId(10)]),
    ]));

    assert_eq!(result, Err(Error::UnknownObject(ObjectId(99))));
    assert_eq!(document, sample());
}
