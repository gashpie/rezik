use toolpath::{Op, Point, RasterLine, Toolpath, to_text};

fn p(x: f64, y: f64, z: f64) -> Point {
    Point { x, y, z }
}

#[test]
fn one_line_per_operation_with_three_decimals() {
    let toolpath = Toolpath {
        ops: vec![
            Op::Tool(2),
            Op::Rapid(p(0.0, 0.0, 5.0)),
            Op::Feed {
                to: p(10.5, -2.25, -1.0),
                power: 204,
                feed: 600.0,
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

    assert_eq!(
        to_text(&toolpath),
        "tool 2\n\
         rapid 0.000 0.000 5.000\n\
         feed 10.500 -2.250 -1.000 power 204 feed 600.000\n\
         raster 0.000 1.000 0.000 to 0.600 1.000 0.000 step 0.100 feed 3000.000 pixels 6 sum 400\n"
    );
}

#[test]
fn a_tiny_negative_number_is_written_as_zero_not_minus_zero() {
    let toolpath = Toolpath {
        ops: vec![Op::Rapid(p(-0.0, -0.0001, 0.0))],
    };

    assert_eq!(to_text(&toolpath), "rapid 0.000 0.000 0.000\n");
}

#[test]
fn rounds_to_micrometres() {
    let toolpath = Toolpath {
        ops: vec![Op::Rapid(p(1.00049, 2.00051, -3.0004))],
    };

    assert_eq!(to_text(&toolpath), "rapid 1.000 2.001 -3.000\n");
}

#[test]
fn an_empty_toolpath_is_an_empty_text() {
    assert_eq!(to_text(&Toolpath::default()), "");
}
