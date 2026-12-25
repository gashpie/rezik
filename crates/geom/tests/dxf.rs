//! Drawings in DXF, written for the tests: one for each kind of a line.

use geom::dxf::{Drawing, DxfError, import};
use kurbo::{ParamCurveNearest, PathEl, Point, Shape};

/// A file with a unit, the layers, the blocks and the entities. In the texts a space divides, and `;` ends an entity.
fn file(unit: Option<i32>, tables: &str, blocks: &str, entities: &str) -> String {
    let mut out = String::from("0\nSECTION\n2\nHEADER\n");
    if let Some(unit) = unit {
        out += &format!("9\n$INSUNITS\n70\n{unit}\n");
    }
    out += "0\nENDSEC\n";
    for (name, content) in [
        ("TABLES", tables),
        ("BLOCKS", blocks),
        ("ENTITIES", entities),
    ] {
        out += &format!("  0\nSECTION\n  2\n{name}\n");
        for record in content.split(';').map(str::trim).filter(|r| !r.is_empty()) {
            let (kind, rest) = record.split_once(' ').unwrap_or((record, ""));
            out += &format!("  0\n{kind}\n");
            for pair in rest.split_whitespace() {
                let (code, value) = pair.split_once('=').unwrap();
                out += &format!("{code:>3}\n{value}\n");
            }
        }
        out += "  0\nENDSEC\n";
    }
    out + "  0\nEOF\n"
}

fn read(entities: &str) -> Drawing {
    import(&file(Some(4), "", "", entities), None).unwrap()
}

fn close(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} and not {b}");
}

fn is_closed(drawing: &Drawing, k: usize) -> bool {
    drawing.curves[k].path.elements().last() == Some(&PathEl::ClosePath)
}

/// The greatest distance of the points of a curve from a point, and the smallest one.
fn radii(drawing: &Drawing, k: usize, centre: (f64, f64)) -> (f64, f64) {
    let mut radii: Vec<f64> = Vec::new();
    for segment in drawing.curves[k].path.segments() {
        use kurbo::ParamCurve;
        radii.extend((0..=10).map(|t| segment.eval(f64::from(t) / 10.0).distance(centre.into())));
    }
    radii.sort_by(f64::total_cmp);
    (radii[0], *radii.last().unwrap())
}

#[test]
fn a_line_lies_with_y_down_from_the_corner() {
    let drawing = read("LINE 8=cut 10=5 20=7 11=25 21=17");
    assert_eq!((drawing.width, drawing.height), (20.0, 10.0));
    assert_eq!(drawing.curves[0].layer, "cut");
    let elements = drawing.curves[0].path.elements();
    assert_eq!(
        elements,
        [
            PathEl::MoveTo(Point::new(0.0, 10.0)),
            PathEl::LineTo(Point::new(20.0, 0.0))
        ]
    );
    assert!(drawing.left_out.is_empty());
}

#[test]
fn units() {
    for (unit, mm) in [
        (1, 25.4),
        (2, 304.8),
        (4, 1.0),
        (5, 10.0),
        (6, 1000.0),
        (9, 0.0254),
        (13, 0.001),
        (14, 100.0),
    ] {
        let text = file(Some(unit), "", "", "LINE 10=0 20=0 11=10 21=0");
        // What the file says goes before what is asked for.
        for asked in [None, Some(3.0)] {
            close(import(&text, asked).unwrap().width, 10.0 * mm, 1e-9);
        }
    }
    for unit in [None, Some(0), Some(3), Some(999)] {
        let text = file(unit, "", "", "LINE 10=0 20=0 11=10 21=4");
        assert_eq!(
            import(&text, None),
            Err(DxfError::NoUnit {
                width: 10.0,
                height: 4.0
            })
        );
        assert_eq!(import(&text, Some(25.4)).unwrap().width, 254.0);
    }
}

#[test]
fn circles_and_arcs() {
    let circle = read("CIRCLE 10=100 20=50 40=20");
    assert!(is_closed(&circle, 0));
    let (near, far) = radii(&circle, 0, (20.0, 20.0));
    close(near, 20.0, 2e-3);
    close(far, 20.0, 2e-3);

    // A quarter from the right to the top: up is a smaller y here.
    let arc = read("ARC 10=0 20=0 40=10 50=0 51=90");
    close(arc.width, 10.0, 2e-3);
    let ends = arc.curves[0].path.elements();
    assert!(matches!(ends[0], PathEl::MoveTo(p) if p.distance(Point::new(10.0, 10.0)) < 1e-6));
    let (near, far) = radii(&arc, 0, (0.0, 10.0));
    close(near, 10.0, 2e-3);
    close(far, 10.0, 2e-3);
    // Over the zero of the angles, and one drawn from the other side.
    close(
        read("ARC 10=0 20=0 40=10 50=315 51=45").width,
        10.0 - 50f64.sqrt(),
        2e-3,
    );
    let both = read("ARC 10=0 20=0 40=10 50=0 51=90;ARC 10=0 20=0 40=10 50=0 51=90 230=-1");
    close(both.width, 20.0, 2e-3);
    close(both.height, 10.0, 2e-3);
}

#[test]
fn ellipses() {
    let whole = read("ELLIPSE 10=0 20=0 11=0 21=30 40=0.5 41=0 42=6.283185307179586");
    assert!(is_closed(&whole, 0));
    close(whole.width, 30.0, 5e-3);
    close(whole.height, 60.0, 5e-3);
    // From the end of the longer half to the end of the shorter one, counter clockwise: to the left and up.
    let quarter = read(
        "ELLIPSE 10=0 20=0 11=-30 21=0 40=0.5 41=0 42=1.5707963267948966;LINE 10=0 20=0 11=0 21=1",
    );
    close(quarter.width, 30.0, 5e-3);
    close(quarter.height, 16.0, 5e-3);
}

#[test]
fn polylines_have_arcs() {
    // A slot: two lines and two half circles.
    let slot = "10=0 20=0 10=30 20=0 42=1 10=30 20=10 10=0 20=10 42=1";
    let old =
        "VERTEX 10=0 20=0;VERTEX 10=30 20=0 42=1;VERTEX 10=30 20=10;VERTEX 10=0 20=10 42=1;SEQEND";
    for text in [
        format!("LWPOLYLINE 90=4 70=1 {slot}"),
        format!("POLYLINE 66=1 70=1 10=0 20=0;{old}"),
    ] {
        let drawing = read(&text);
        assert_eq!(drawing.curves.len(), 1);
        assert!(is_closed(&drawing, 0));
        close(drawing.width, 40.0, 2e-3);
        close(drawing.height, 10.0, 2e-3);
        close(
            drawing.curves[0].path.area().abs(),
            300.0 + 25.0 * std::f64::consts::PI,
            0.1,
        );
    }
    // A bulge below zero goes to the other side, and a small one is a flat arc.
    let cup = read("LWPOLYLINE 90=2 70=0 10=0 20=0 42=-0.2 10=20 20=0");
    close(cup.height, 2.0, 2e-3);
    let up = cup.curves[0].path.elements()[0];
    assert!(
        matches!(up, PathEl::MoveTo(p) if (p.y - 2.0).abs() < 2e-3),
        "{up:?}"
    );
    // One that ends where it began is closed, though the file does not say it.
    let square = read("LWPOLYLINE 70=0 10=0 20=0 10=9 20=0 10=9 20=9 10=0 20=0.000001");
    assert!(is_closed(&square, 0));
}

#[test]
fn splines() {
    // One Bézier curve.
    let one = read(
        "SPLINE 70=8 71=3 40=0 40=0 40=0 40=0 40=1 40=1 40=1 40=1 10=0 20=0 10=0 20=10 10=20 20=10 10=20 20=0",
    );
    let wanted = kurbo::CubicBez::new((0.0, 7.5), (0.0, -2.5), (20.0, -2.5), (20.0, 7.5));
    assert_eq!(one.curves[0].path.elements().len(), 2);
    for segment in one.curves[0].path.segments() {
        use kurbo::ParamCurve;
        for t in 0..=10 {
            assert!(
                wanted
                    .nearest(segment.eval(f64::from(t) / 10.0), 1e-9)
                    .distance_sq
                    < 1e-12
            );
        }
    }
    // A quarter of a circle as a rational one of degree 2.
    let quarter = read(
        "SPLINE 70=12 71=2 40=0 40=0 40=0 40=1 40=1 40=1 41=1 41=0.7071067811865476 41=1 10=10 20=0 10=10 20=10 10=0 20=10",
    );
    let (near, far) = radii(&quarter, 0, (0.0, 10.0));
    close(near, 10.0, 1e-3);
    close(far, 10.0, 1e-3);
    // With more knots: a curve of degree 3 in two parts, smooth between them.
    let two = read(
        "SPLINE 71=3 40=0 40=0 40=0 40=0 40=2 40=3 40=3 40=3 40=3 10=0 20=0 10=5 20=9 10=9 20=9 10=14 20=2 10=20 20=0",
    );
    let parts: Vec<_> = two.curves[0].path.segments().collect();
    assert_eq!(parts.len(), 2);
    let (a, b) = (parts[0].to_cubic(), parts[1].to_cubic());
    let (before, after) = (a.p3 - a.p2, b.p1 - b.p0);
    assert!(before.cross(after).abs() < 1e-9 && before.dot(after) > 0.0);

    for bad in [
        "SPLINE 71=3 40=0 40=1 10=0 20=0 10=5 20=9",
        "SPLINE 71=99 40=0 10=0 20=0",
        "SPLINE 71=1 40=0 40=2 40=1 40=1 10=0 20=0 10=5 20=9",
    ] {
        assert_eq!(
            read(&format!("{bad};LINE 10=0 20=0 11=1 21=1")).left_out,
            [("damaged".to_string(), 1)]
        );
    }
}

#[test]
fn blocks_are_placed_turned_and_repeated() {
    let block = "BLOCK 2=hole 10=1 20=1;LINE 8=0 10=1 20=1 11=3 21=1;CIRCLE 8=own 10=1 20=1 40=1;ENDBLK;\
                 BLOCK 2=pair 10=0 20=0;INSERT 8=0 2=hole 10=0 20=0;INSERT 8=0 2=hole 10=10 20=0;ENDBLK";
    let place = |entities: &str| import(&file(Some(4), "", block, entities), None).unwrap();

    // The line of 2 mm is 6 mm long and goes up; what is on the layer 0 is on the layer of the place.
    let one = place("INSERT 8=part 2=hole 10=50 20=50 41=3 42=3 50=90");
    let layers: Vec<&str> = one.curves.iter().map(|c| c.layer.as_str()).collect();
    assert_eq!(layers, ["part", "own"]);
    close(one.curves[0].path.bounding_box().height(), 6.0, 1e-9);
    close(one.curves[1].path.bounding_box().width(), 6.0, 5e-3);

    let many = place("INSERT 8=part 2=pair 10=0 20=0 70=3 71=2 44=30 45=20");
    assert_eq!(many.curves.len(), 3 * 2 * 2 * 2);
    close(many.width, 1.0 + 60.0 + 10.0 + 2.0, 5e-3);
    close(many.height, 1.0 + 20.0 + 1.0, 5e-3);

    // A mirrored one.
    let mirrored = place("INSERT 2=hole 10=0 20=0 41=-1;INSERT 2=hole 10=0 20=0");
    close(mirrored.width, 4.0, 5e-3);
}

#[test]
fn ends_that_meet_are_joined() {
    // A square of four lines in any order and direction, with an arc instead of a corner, and with a hair between.
    let square = read(
        "LINE 10=10 20=0 11=0 21=0;LINE 10=10 20=10 11=2 21=10;LINE 10=10 20=0.004 11=10 21=10;LINE 10=0 20=8 11=0 21=0;ARC 10=2 20=8 40=2 50=90 51=180",
    );
    assert_eq!(square.curves.len(), 1);
    assert!(is_closed(&square, 0));
    close(
        square.curves[0].path.area().abs(),
        100.0 - (4.0 - std::f64::consts::PI),
        0.05,
    );

    // A line of three is one open curve; another layer is not joined, nor is a gap that can be seen.
    let open = read(
        "LINE 8=a 10=10 20=0 11=20 21=5;LINE 8=a 10=0 20=0 11=10 21=0;LINE 8=a 10=30 20=0 11=20 21=5;LINE 8=b 10=30 20=0 11=40 21=0;LINE 8=b 10=40.1 20=0 11=50 21=0",
    );
    assert_eq!(open.curves.len(), 3);
    assert_eq!(open.curves[0].path.elements().len(), 4);
    assert!(!is_closed(&open, 0));

    // Where three meet, nothing is guessed.
    assert_eq!(
        read("LINE 10=0 20=0 11=10 21=0;LINE 10=0 20=0 11=0 21=10;LINE 10=0 20=0 11=-9 21=-9")
            .curves
            .len(),
        3
    );
}

#[test]
fn what_is_left_out_is_counted() {
    let layers =
        "TABLE 2=LAYER;LAYER 2=off 70=0 62=-3;LAYER 2=frozen 70=1 62=3;LAYER 2=on 70=0 62=3";
    let entities = "LINE 8=on 10=0 20=0 11=1 21=1;LINE 8=off 10=0 20=0 11=1 21=1;LINE 8=frozen 10=0 20=0 11=1 21=1;LINE 67=1 10=0 20=0 11=1 21=1;\
        TEXT 10=0 20=0 1=Hi;TEXT 10=0 20=0 1=Hi;HATCH 10=0 20=0;INSERT 2=nowhere 10=0 20=0;LINE 10=x 20=0 11=1 21=1;CIRCLE 10=0 20=0 40=-1;CIRCLE 10=0 20=0 40=5 210=0.7 230=0.7;POLYLINE 70=64;VERTEX 10=0 20=0;SEQEND";
    let drawing = import(&file(Some(4), layers, "", entities), None).unwrap();
    assert_eq!(drawing.curves.len(), 1);
    let left_out: Vec<(&str, usize)> = drawing
        .left_out
        .iter()
        .map(|(w, n)| (w.as_str(), *n))
        .collect();
    assert_eq!(
        left_out,
        [
            ("HATCH", 1),
            ("POLYLINE", 1),
            ("TEXT", 2),
            ("damaged", 4),
            ("hidden", 2),
            ("paper", 1)
        ]
    );

    let nothing = import(&file(Some(4), "", "", "TEXT 1=Hi"), None);
    assert_eq!(
        nothing.unwrap_err().to_string(),
        "there are no lines to cut in the drawing, only TEXT (1)"
    );
    let empty = import(&file(None, "", "", ""), None);
    assert_eq!(empty, Err(DxfError::Nothing(Vec::new())));
}

#[test]
fn names_of_layers_have_their_accents() {
    assert_eq!(
        read("LINE 8=Dr\\U+00E1\\U+017Eka 10=0 20=0 11=1 21=1").curves[0].layer,
        "Drážka"
    );
    assert_eq!(
        read("LINE 8=a\\U+zz\\U+1\\U+ž 10=0 20=0 11=1 21=1").curves[0].layer,
        "a\\U+zz\\U+1\\U+ž"
    );
}

#[test]
fn damaged_files_never_crash() {
    for (text, wanted) in [
        ("", DxfError::NotDxf),
        ("<svg/>\n\n", DxfError::NotDxf),
        ("0\nEOF\n", DxfError::NotDxf),
        ("AutoCAD Binary DXF\r\n\u{1a}\0", DxfError::Binary),
    ] {
        assert_eq!(import(text, None), Err(wanted));
    }
    let blocks = "BLOCK 2=a 10=0 20=0;INSERT 2=b 10=1 20=0;INSERT 2=a 10=1 20=0;ENDBLK;BLOCK 2=b 10=0 20=0;INSERT 2=a 10=1 20=0;CIRCLE 10=0 20=0 40=5;ENDBLK";
    let entities = "INSERT 2=a 10=0 20=0;LWPOLYLINE 70=1 10=0 20=0 42=1 10=30 20=0 42=1;SPLINE 70=8 71=3 40=0 40=0 40=0 40=0 40=1 40=1 40=1 40=1 10=0 20=0 10=0 20=10 10=20 20=10 10=20 20=0;\
        POLYLINE 70=1;VERTEX 10=0 20=0;VERTEX 10=5 20=0;SEQEND;ELLIPSE 10=0 20=0 11=30 21=0 40=0.5;LINE 10=0 20=0 11=1 21=1";
    let good = file(Some(4), "LAYER 2=0 70=0 62=7", blocks, entities);
    let drawing = import(&good, None).unwrap();
    assert_eq!(
        drawing.left_out,
        [("damaged".to_string(), 2)],
        "the block in itself"
    );

    // Cut off anywhere, or with one line changed to nonsense: an answer, and all its numbers are numbers.
    let check = |text: &str| {
        for unit in [None, Some(1.0)] {
            if let Ok(drawing) = import(text, unit) {
                assert!(drawing.curves.iter().all(|curve| curve.path.is_finite()));
                assert!(drawing.width.is_finite() && drawing.height.is_finite());
            }
        }
    };
    for end in 0..good.len() {
        check(&good[..end]);
    }
    let lines: Vec<&str> = good.lines().collect();
    for k in 0..lines.len() {
        for nonsense in [
            "",
            "-1",
            "0",
            "1e308",
            "-1e308",
            "nan",
            "inf",
            "99999999999999999999",
            "ENDSEC",
            "INSERT",
            "ž",
        ] {
            let mut lines = lines.clone();
            lines[k] = nonsense;
            check(&lines.join("\n"));
        }
        let mut lines = lines.clone();
        lines.remove(k);
        check(&lines.join("\n"));
    }

    // Blocks that grow without an end are refused, and quickly.
    let mut bomb = String::from("BLOCK 2=b0 10=0 20=0;ENDBLK;");
    for k in 1..12 {
        bomb += &format!(
            "BLOCK 2=b{k} 10=0 20=0;INSERT 2=b{} 10=0 20=0 70=30000 71=30000;ENDBLK;",
            k - 1
        );
    }
    let started = std::time::Instant::now();
    assert_eq!(
        import(&file(Some(4), "", &bomb, "INSERT 2=b11 10=0 20=0"), None),
        Err(DxfError::TooLarge)
    );
    assert!(started.elapsed().as_secs() < 5);
}

#[test]
fn what_comes_after_the_end_of_a_file_is_not_read() {
    let good = file(Some(4), "", "", "LINE 10=0 20=0 11=5 21=0");
    for more in ["\n\n", "\n\n\n", "\u{1a}\n\n"] {
        let text = format!("{}\n{more}", good.trim_end());
        assert!(import(&text, None).is_ok(), "{more:?}");
    }
}
