//! The projects of the maintainer's check open and make a job for their machine.

use cam::mill::{Mill, MillTool, ToolShape};
use std::path::Path;
use toolpath::Op;

fn sample(name: &str) -> doc::Document {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/acceptance/samples");
    doc::project::load(&std::fs::read_to_string(folder.join(name)).unwrap()).unwrap()
}

#[test]
fn the_projects_of_the_check_make_their_jobs() {
    let laser = cam::plan_document(&sample("laser-parts.rezik")).unwrap();
    // A rapid to every shape and over its tabs: two on both parts.
    assert!(laser.ops.len() > 15, "{}", toolpath::to_text(&laser));

    let tool = MillTool {
        number: 1,
        shape: ToolShape::Flat,
        diameter: 3.175,
        feed: 600.0,
        plunge: 200.0,
        pass_depth: 1.0,
    };
    let mill = Mill {
        tools: vec![tool],
        safe_z: 5.0,
        mirrored: true,
    };
    let (job, straight) = cam::mill::plan_noting(&sample("mill-parts.rezik"), &mill).unwrap();
    assert!(
        straight.is_empty(),
        "the tool goes straight down on {straight:?}"
    );
    let deepest = job.ops.iter().filter_map(|op| match op {
        Op::Feed { to, .. } => Some(to.z),
        _ => None,
    });
    assert_eq!(deepest.fold(0.0, f64::min), -6.0);

    let plotter = cam::Plotter {
        knife: cam::knife::Knife {
            offset: 0.25,
            overcut: 0.5,
        },
        frame: None,
        panels: None,
    };
    let print = sample("plotter-print.rezik");
    let job = cam::plan_plot(&print, &plotter).unwrap();
    assert_eq!(
        job.ops
            .iter()
            .filter(|op| matches!(op, Op::Rapid(_)))
            .count(),
        2
    );
    let marks = [[-10.0, -70.0], [140.0, -70.0], [-10.0, 0.0], [140.0, 0.0]];
    let svg = doc::print_svg(&print, &marks, 0);
    assert_eq!(svg.matches("<path fill=\"#ff7f0e\"").count(), 3);
}
