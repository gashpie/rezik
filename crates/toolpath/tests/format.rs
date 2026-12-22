use toolpath::{Op, Point, RasterLine, Toolpath, from_bytes, to_bytes};

fn p(x: f64, y: f64, z: f64) -> Point {
    Point { x, y, z }
}

#[test]
fn round_trip_keeps_every_kind_of_op() {
    let original = Toolpath {
        ops: vec![
            Op::Tool(3),
            Op::Spindle(Some(12_000)),
            Op::Spindle(None),
            Op::Rapid(p(0.0, 0.0, 5.0)),
            Op::Feed {
                to: p(10.5, -2.25, -1.0),
                power: 200,
                feed: 1500.0,
            },
            Op::Raster(RasterLine {
                start: p(0.0, 1.0, 0.0),
                end: p(0.6, 1.0, 0.0),
                step: 0.1,
                feed: 3000.0,
                power: vec![0, 10, 128, 255, 7, 0],
            }),
        ],
    };

    let bytes = to_bytes(&original).unwrap();
    let loaded = from_bytes(&bytes).unwrap();

    assert_eq!(loaded, original);
}

#[test]
fn empty_toolpath_round_trips() {
    let original = Toolpath::default();

    assert_eq!(from_bytes(&to_bytes(&original).unwrap()).unwrap(), original);
}

#[test]
fn rejects_unknown_version() {
    let mut bytes = to_bytes(&Toolpath::default()).unwrap();
    bytes[0] = bytes[0].wrapping_add(1);

    assert!(from_bytes(&bytes).is_err());
}

#[test]
fn rejects_empty_and_truncated_input() {
    let original = Toolpath {
        ops: vec![Op::Rapid(p(1.0, 2.0, 3.0)), Op::Tool(1)],
    };
    let bytes = to_bytes(&original).unwrap();

    assert!(from_bytes(&[]).is_err());
    assert!(from_bytes(&bytes[..bytes.len() - 1]).is_err());
}

/// An image of 100 by 100 mm at a 0.1 mm step is 1000 lines of 1000 pixels.
#[test]
fn raster_image_100_by_100_mm_stays_small() {
    let ops = (0..1000)
        .map(|row| {
            let y = f64::from(row) * 0.1;
            Op::Raster(RasterLine {
                start: p(0.0, y, 0.0),
                end: p(100.0, y, 0.0),
                step: 0.1,
                feed: 3000.0,
                power: (0..1000).map(|i| (i % 256) as u8).collect(),
            })
        })
        .collect();

    let bytes = to_bytes(&Toolpath { ops }).unwrap();

    assert!(
        bytes.len() < 2_000_000,
        "serialized size is {} bytes",
        bytes.len()
    );
}
