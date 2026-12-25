//! The editor of the application: the document with its history, where it is saved, and whether
//! there is work that is not saved. The UI changes it only through the core commands `doc.*` and
//! `project.*`, and gets back what changed, so that it never holds the document itself.

use doc::{
    Affine, Align, Axis, Command, Cut, Cutting, Document, Editor, Engrave, Fill, Kind, LaserTabs,
    Layer, LayerId, Mill, MillOperation, Object, ObjectId, Plot, Point, Shading, Stock, Stocks,
    Tabs, Text, Tool, project,
};

use crate::fonts::{self, TextArgs, text_view};
use geom::dxf::DxfError;

use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The questions to the user that the commands need. The application asks with native dialogs,
/// a test mode answers without a window.
pub trait Dialogs {
    /// The project to open, or `None` if the user cancels.
    fn open_path(&self) -> Option<PathBuf>;
    /// Where to save, or `None` if the user cancels.
    fn save_path(&self, suggested: Option<&Path>) -> Option<PathBuf>;
    /// Where to save the sheet for the printer, or `None` if the user cancels.
    fn print_path(&self) -> Option<PathBuf>;
    /// Whether the work that is not saved may be thrown away.
    fn discard_changes(&self) -> bool;
}

pub struct Session {
    editor: Editor,
    path: Option<PathBuf>,
    /// The revision of the editor when it was last saved or opened.
    saved: u64,
    /// Added to the revision of the editor, so that the revision the UI sees grows also across
    /// projects: a job made from one project is never taken for one of the next.
    offset: u64,
}

impl Session {
    /// A project that is not the one on the screen, for work on a copy of its document.
    pub fn of(document: Document) -> Session {
        Session {
            editor: Editor::new(document),
            ..Session::default()
        }
    }
}

/// The answers of the user to the questions of a command, asked before the session is locked for it: the window must
/// not wait for the lock while a dialog is open.
#[derive(Default)]
pub struct Answers {
    open: Option<PathBuf>,
    save: Option<PathBuf>,
    print: Option<PathBuf>,
    discard: bool,
}

impl Answers {
    pub fn ask(
        command: &str,
        args: &Value,
        session: &Mutex<Session>,
        dialogs: &dyn Dialogs,
    ) -> Self {
        let args: FileArgs = parse(args.clone()).unwrap_or_default();
        let (dirty, path) = {
            let session = session.lock().unwrap();
            (session.is_dirty(), session.path.clone())
        };
        let mut answers = Answers::default();
        match command {
            "project.new" | "project.open" => {
                let asks = dirty && !args.discard;
                answers.discard = asks && dialogs.discard_changes();
                if command == "project.open" && args.path.is_none() && (!asks || answers.discard) {
                    answers.open = dialogs.open_path();
                }
            }
            "project.save" if args.path.is_none() && path.is_none() => {
                answers.save = dialogs.save_path(None);
            }
            "project.save_as" if args.path.is_none() => {
                answers.save = dialogs.save_path(path.as_deref());
            }
            "doc.print_sheet" => answers.print = dialogs.print_path(),
            _ => {}
        }
        answers
    }
}

impl Dialogs for Answers {
    fn open_path(&self) -> Option<PathBuf> {
        self.open.clone()
    }
    fn save_path(&self, _: Option<&Path>) -> Option<PathBuf> {
        self.save.clone()
    }
    fn print_path(&self) -> Option<PathBuf> {
        self.print.clone()
    }
    fn discard_changes(&self) -> bool {
        self.discard
    }
}

impl Default for Session {
    fn default() -> Self {
        Session {
            editor: Editor::new(Document::default()),
            path: None,
            saved: 0,
            offset: 0,
        }
    }
}

#[derive(Deserialize)]
struct Ids {
    ids: Vec<u64>,
}

#[derive(Deserialize)]
struct TransformArgs {
    ids: Vec<u64>,
    /// The six numbers of the matrix, `[a, b, c, d, e, f]` as in SVG.
    matrix: [f64; 6],
}

#[derive(Deserialize)]
struct MoveToLayerArgs {
    ids: Vec<u64>,
    layer: u64,
}

#[derive(Deserialize)]
struct LayerArgs {
    id: u64,
}

#[derive(Deserialize)]
struct AddLayerArgs {
    name: String,
}

#[derive(Deserialize)]
struct CutArgs {
    enabled: bool,
    power_percent: f64,
    feed: f64,
    passes: u32,
    /// What the layer does. It stays as it is when it is not given.
    kind: Option<KindArgs>,
    /// They stay as they are when they are not given.
    tabs: Option<LaserTabsArgs>,
    /// As the tabs.
    kerf: Option<f64>,
    inside: Option<bool>,
    lead: Option<f64>,
    air: Option<bool>,
    #[serde(default)]
    own: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LaserTabsArgs {
    count: u32,
    width: f64,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum KindArgs {
    Cut,
    Engrave {
        lines_per_mm: f64,
        shading: ShadingArg,
        overscan: f64,
    },
    Fill {
        gap: f64,
        angle: f64,
        #[serde(default)]
        rings: bool,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum ShadingArg {
    Grey,
    Threshold,
    Dither,
}

fn kind_of(args: KindArgs) -> Kind {
    match args {
        KindArgs::Cut => Kind::Cut,
        KindArgs::Engrave {
            lines_per_mm,
            shading,
            overscan,
        } => Kind::Engrave(Engrave {
            lines_per_mm,
            shading: match shading {
                ShadingArg::Grey => Shading::Grey,
                ShadingArg::Threshold => Shading::Threshold,
                ShadingArg::Dither => Shading::Dither,
            },
            overscan,
        }),
        KindArgs::Fill { gap, angle, rings } => Kind::Fill(Fill { gap, angle, rings }),
    }
}

fn kind_view(kind: &Kind) -> Value {
    match kind {
        Kind::Cut => json!({ "type": "cut" }),
        Kind::Engrave(engrave) => json!({
            "type": "engrave",
            "lines_per_mm": engrave.lines_per_mm,
            "shading": match engrave.shading {
                Shading::Grey => "grey",
                Shading::Threshold => "threshold",
                Shading::Dither => "dither",
            },
            "overscan": engrave.overscan,
        }),
        Kind::Fill(fill) => {
            json!({ "type": "fill", "gap": fill.gap, "angle": fill.angle, "rings": fill.rings })
        }
    }
}

/// What the plotter does with a layer, as the UI sends it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlotArgs {
    enabled: bool,
    tool: ToolArg,
    passes: u32,
    fill: Option<FillArgs>,
    #[serde(default)]
    own: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum ToolArg {
    Knife,
    Pen,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FillArgs {
    gap: f64,
    angle: f64,
}

/// What the mill does with a layer, as the UI sends it and gets it: the names of the project file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MillArgs {
    enabled: bool,
    operation: MillOperationArg,
    tool: u32,
    cutting: Option<CuttingArgs>,
    depth: f64,
    #[serde(default)]
    through: bool,
    tabs: TabsArgs,
    #[serde(default)]
    dogbones: bool,
    #[serde(default)]
    climb: bool,
    #[serde(default)]
    ramp: f64,
    #[serde(default)]
    finish: f64,
    #[serde(default)]
    own: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CuttingArgs {
    feed: f64,
    plunge: f64,
    rpm: u32,
    pass_depth: f64,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum MillOperationArg {
    Outside,
    Inside,
    On,
    Pocket,
    Drill,
    Engrave,
    VCarve,
}

const MILL_OPERATIONS: [(MillOperationArg, MillOperation, &str); 7] = [
    (MillOperationArg::Outside, MillOperation::Outside, "outside"),
    (MillOperationArg::Inside, MillOperation::Inside, "inside"),
    (MillOperationArg::On, MillOperation::On, "on"),
    (MillOperationArg::Pocket, MillOperation::Pocket, "pocket"),
    (MillOperationArg::Drill, MillOperation::Drill, "drill"),
    (MillOperationArg::Engrave, MillOperation::Engrave, "engrave"),
    (MillOperationArg::VCarve, MillOperation::VCarve, "vcarve"),
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TabsArgs {
    count: u32,
    width: f64,
    height: f64,
}

/// For which machine a job is made. Without a plotter or a mill it is the laser.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanArgs {
    plotter: Option<PlotterArgs>,
    mill: Option<MillJobArgs>,
    /// Only these objects are in the job; without it all of them.
    only: Option<Vec<u64>>,
    /// The place of the drawing, in mm, that lies at the origin of the machine; without it the origin of the drawing.
    at: Option<[f64; 2]>,
}

impl PlanArgs {
    fn only(&self) -> Option<Vec<ObjectId>> {
        let ids = self.only.as_ref()?;
        Some(ids.iter().map(|&id| ObjectId(id)).collect())
    }
}

/// The document moved so that `at` lies at the origin.
fn moved(document: &Document, at: Option<[f64; 2]>) -> Result<Document, String> {
    let mut job = document.clone();
    if let Some([x, y]) = at {
        if !x.is_finite() || !y.is_finite() {
            return Err("the start of the job is no place".to_string());
        }
        for object in &mut job.objects {
            object.transform = Affine::translate((-x, -y)) * object.transform;
        }
    }
    Ok(job)
}

/// The corner of all that the head of a plotter does in a job, on the side that it counts from, with the origin of the drawing:
/// where the postprocessor lays the job of a whole drawing.
fn start_of(toolpath: &toolpath::Toolpath, corner: Corner) -> [f64; 2] {
    let mut start = [0.0_f64; 2];
    for op in &toolpath.ops {
        if let toolpath::Op::Rapid(to) | toolpath::Op::Feed { to, .. } = op {
            for (k, (v, far)) in [(to.x, corner.right), (to.y, corner.bottom)]
                .into_iter()
                .enumerate()
            {
                start[k] = if far {
                    start[k].max(v)
                } else {
                    start[k].min(v)
                };
            }
        }
    }
    start
}

/// What the beam of a laser burns, in the place of the drawing.
pub fn burned(document: &Document, args: &Value) -> Result<Value, String> {
    let args: PlanArgs = parse(args.clone())?;
    Ok(cam::burned(document, args.only().as_deref())
        .into_iter()
        .map(|line| json!({ "kerf": line.kerf, "points": line.points }))
        .collect())
}

/// The tools of the mill from its settings, and the safe height of this job.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MillJobArgs {
    pub(crate) safe_z: f64,
    /// As [`cam::mill::Mill::mirrored`], from the axes in the settings of the mill.
    pub(crate) mirrored: bool,
    pub(crate) tools: Vec<MillToolArgs>,
}

/// What a job of the mill does, for its preview: the cuts by their depth, the time, and the
/// layers that are on for the mill and cut nothing (a tool too wide for their shapes, or no
/// curves on them), those with a ramp where the tool goes straight down somewhere, and where the layers place tabs on their own. The arguments are those of `plan` with a mill.
pub fn mill_preview(document: &Document, args: &Value) -> Result<Value, String> {
    let args: PlanArgs = parse(args.clone())?;
    let only = args.only();
    let mill = mill_of(args.mill.ok_or("bad arguments: mill is missing")?);
    // The tabs are those of the whole drawing, also where only a part of it is cut.
    let tabs = tabs_view(&cam::mill::automatic_tabs(document, &mill));
    let only = only.as_deref();
    let (toolpath, straight) =
        cam::mill::plan_only(document, &mill, only).map_err(|e| e.to_string())?;
    let straight: Vec<&str> = straight
        .iter()
        .filter_map(|&id| document.layer(id))
        .map(|layer| layer.name.as_str())
        .collect();
    let preview = cam::mill::preview(&toolpath);
    // ponytail: a layer is planned alone for this; a shape too small among others that fit is not found.
    let mut idle = Vec::new();
    for layer in document.layers.iter().filter(|layer| layer.mill.enabled) {
        // A layer of which nothing was chosen cuts nothing, as it should.
        if only.is_some_and(|only| {
            let mut objects = document.objects.iter();
            !objects.any(|o| o.layer == layer.id && only.contains(&o.id))
        }) {
            continue;
        }
        let mut alone = document.clone();
        for other in &mut alone.layers {
            other.mill.enabled = other.id == layer.id;
        }
        let (cut, _) = cam::mill::plan_only(&alone, &mill, only).map_err(|e| e.to_string())?;
        if !cut
            .ops
            .iter()
            .any(|op| matches!(op, toolpath::Op::Feed { .. }))
        {
            idle.push(layer.name.clone());
        }
    }
    let cuts: Vec<Value> = preview
        .cuts
        .iter()
        .map(|(depth, points)| json!({ "depth": depth, "points": points }))
        .collect();
    // The tool that has to be in the collet when the job starts.
    let first_tool = toolpath.ops.iter().find_map(|op| match op {
        toolpath::Op::Tool(number) => Some(*number),
        _ => None,
    });
    Ok(
        json!({ "cuts": cuts, "seconds": preview.seconds, "idle": idle, "straight": straight, "first_tool": first_tool, "tabs": tabs }),
    )
}

/// The mill of `cam` with the tools that the UI gave.
pub(crate) fn mill_of(mill: MillJobArgs) -> cam::mill::Mill {
    cam::mill::Mill {
        safe_z: mill.safe_z,
        mirrored: mill.mirrored,
        tools: mill
            .tools
            .into_iter()
            .map(|tool| cam::mill::MillTool {
                number: tool.number,
                shape: match tool.shape {
                    ShapeArg::Flat => cam::mill::ToolShape::Flat,
                    ShapeArg::Ball => cam::mill::ToolShape::Ball,
                    ShapeArg::V => cam::mill::ToolShape::V(tool.angle),
                },
                diameter: tool.diameter,
                feed: tool.feed,
                plunge: tool.plunge,
                pass_depth: tool.pass_depth,
            })
            .collect(),
    }
}

/// A tool as the settings of the machine have it; its name and its speed are not needed here.
#[derive(Deserialize)]
pub(crate) struct MillToolArgs {
    pub(crate) number: u32,
    shape: ShapeArg,
    diameter: f64,
    angle: f64,
    feed: f64,
    plunge: f64,
    pass_depth: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ShapeArg {
    Flat,
    Ball,
    V,
}

/// The blade of the plotter, from the settings of the machine.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlotterArgs {
    knife_offset: f64,
    overcut: f64,
    /// The weeding frame of this job, if it has one.
    #[serde(default)]
    frame: Option<FrameArgs>,
    /// The panels of a long job, if it is done in panels.
    #[serde(default)]
    panels: Option<PanelsArgs>,
    /// The printed sheet that is cut around, if it is one.
    #[serde(default)]
    sheet: Option<SheetArgs>,
    /// Only some objects are cut, each where it would lie in the job of the whole drawing, from this corner of the plotter.
    #[serde(default)]
    as_whole: Option<Corner>,
}

/// The marks around a print: those of the drawing and those that were found, in the order of [`cam::sheet::Sheet`].
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SheetArgs {
    marks: [[f64; 2]; 4],
    found: [[f64; 2]; 4],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PrintArgs {
    marks: [[f64; 2]; 4],
    /// The mark that the plotter starts from.
    first: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PanelsArgs {
    length: f64,
    along: FeedAxisArg,
    /// The head starts at the end with the larger numbers.
    from_end: bool,
}

/// An axis of the drawing.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FeedAxisArg {
    X,
    Y,
}

impl From<FeedAxisArg> for cam::Axis {
    fn from(axis: FeedAxisArg) -> Self {
        match axis {
            FeedAxisArg::X => cam::Axis::X,
            FeedAxisArg::Y => cam::Axis::Y,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameArgs {
    margin: f64,
    divide: bool,
}

#[derive(Deserialize)]
struct UpdateLayerArgs {
    id: u64,
    name: Option<String>,
    color: Option<String>,
    cut: Option<CutArgs>,
    plot: Option<PlotArgs>,
    mill: Option<MillArgs>,
}

#[derive(Deserialize)]
struct StockArgs {
    material: Option<String>,
    thickness: f64,
}

impl From<StockArgs> for Stock {
    fn from(args: StockArgs) -> Self {
        Stock {
            material: args.material,
            thickness: args.thickness,
        }
    }
}

#[derive(Deserialize)]
struct StocksArgs {
    cut: StockArgs,
    plot: StockArgs,
    mill: StockArgs,
}

impl From<StocksArgs> for Stocks {
    fn from(args: StocksArgs) -> Self {
        Stocks {
            cut: args.cut.into(),
            plot: args.plot.into(),
            mill: args.mill.into(),
        }
    }
}

#[derive(Deserialize)]
struct SetStockArgs {
    stock: Option<StocksArgs>,
    layers: Vec<UpdateLayerArgs>,
    /// It belongs to the last command, such as the import of the layers: one undo takes both back.
    #[serde(default)]
    amend: bool,
}

#[derive(Deserialize)]
struct SetTabsArgs {
    items: Vec<TabsOfArgs>,
}

/// The tabs of an object by hand, as points of the drawing, or null for those of its layer.
#[derive(Deserialize)]
struct TabsOfArgs {
    id: u64,
    points: Option<Vec<[f64; 2]>>,
}

#[derive(Deserialize)]
struct MoveLayerArgs {
    id: u64,
    to: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum ShapeKind {
    Rectangle,
    Ellipse,
    Line,
}

#[derive(Deserialize)]
struct ShapeArgs {
    shape: ShapeKind,
    layer: u64,
    x: f64,
    y: f64,
    /// For a line, how far it goes in x and in y, which may be negative.
    width: f64,
    height: f64,
}

#[derive(Deserialize)]
struct ImportDxfArgs {
    dxf: String,
    /// What the unit of the drawing is in mm, for a file that does not say it.
    unit: Option<f64>,
    corner: Corner,
}

/// A new text at a place, or another one in the place of a text that is there.
#[derive(Deserialize)]
struct SetTextArgs {
    text: TextArgs,
    #[serde(flatten)]
    at: TextPlace,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TextPlace {
    Changed { id: u64 },
    New { layer: u64, x: f64, y: f64 },
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum AlignArg {
    Left,
    Centerx,
    Right,
    Top,
    Centery,
    Bottom,
}

#[derive(Deserialize)]
struct AlignArgs {
    ids: Vec<u64>,
    how: AlignArg,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum AxisArg {
    Horizontal,
    Vertical,
}

#[derive(Deserialize)]
struct DistributeArgs {
    ids: Vec<u64>,
    axis: AxisArg,
}

#[derive(Deserialize)]
struct PickArgs {
    x: f64,
    y: f64,
    tolerance: f64,
}

#[derive(Deserialize)]
struct PickInsideArgs {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct FileArgs {
    /// Instead of asking with a dialog.
    path: Option<PathBuf>,
    /// The work that is not saved may be thrown away without asking.
    discard: bool,
}

#[derive(Deserialize)]
struct RepeatArgs {
    ids: Vec<u64>,
    columns: u32,
    rows: u32,
    /// From one column to the next and from one row to the next, in mm.
    dx: f64,
    dy: f64,
}

/// More than any job has, so that a wrong number does not take all the memory.
const MOST_OBJECTS: u64 = 20_000;

fn parse<T: serde::de::DeserializeOwned>(args: Value) -> Result<T, String> {
    serde_json::from_value(if args.is_null() { json!({}) } else { args })
        .map_err(|e| format!("bad arguments: {e}"))
}

fn object_ids(ids: Vec<u64>) -> Vec<ObjectId> {
    ids.into_iter().map(ObjectId).collect()
}

fn layer_view(layer: &Layer) -> Value {
    json!({
        "id": layer.id.0,
        "name": layer.name,
        "color": project::colour_text(layer.color),
        "cut": {
            "enabled": layer.cut.enabled,
            "power_percent": layer.cut.power_percent,
            "feed": layer.cut.feed,
            "passes": layer.cut.passes,
            "kind": kind_view(&layer.cut.kind),
            "tabs": { "count": layer.cut.tabs.count, "width": layer.cut.tabs.width },
            "kerf": layer.cut.kerf,
            "inside": layer.cut.inside,
            "lead": layer.cut.lead,
            "air": layer.cut.air,
            "own": layer.cut.own,
        },
        "plot": {
            "enabled": layer.plot.enabled,
            "tool": match layer.plot.tool {
                Tool::Knife => "knife",
                Tool::Pen => "pen",
            },
            "passes": layer.plot.passes,
            "fill": layer.plot.fill.as_ref().map(|fill| json!({ "gap": fill.gap, "angle": fill.angle })),
            "own": layer.plot.own,
        },
        "mill": {
            "enabled": layer.mill.enabled,
            "operation": MILL_OPERATIONS
                .iter()
                .find(|(_, operation, _)| *operation == layer.mill.operation)
                .map(|(_, _, name)| *name),
            "tool": layer.mill.tool,
            "cutting": layer.mill.cutting.map(|own| json!({
                "feed": own.feed, "plunge": own.plunge, "rpm": own.rpm, "pass_depth": own.pass_depth,
            })),
            "depth": layer.mill.depth,
            "through": layer.mill.through,
            "dogbones": layer.mill.dogbones,
            "climb": layer.mill.climb,
            "ramp": layer.mill.ramp,
            "finish": layer.mill.finish,
            "own": layer.mill.own,
            "tabs": {
                "count": layer.mill.tabs.count,
                "width": layer.mill.tabs.width,
                "height": layer.mill.tabs.height,
            },
        },
    })
}

/// The tabs that layers place on their own.
fn tabs_view(tabs: &[(ObjectId, [f64; 2])]) -> Vec<Value> {
    tabs.iter()
        .map(|(object, at)| json!({ "object": object.0, "at": at }))
        .collect()
}

fn stock_view(stock: &Stock) -> Value {
    json!({ "material": stock.material, "thickness": stock.thickness })
}

/// What the UI draws of an object: its curves divided into segments in its own coordinates, its
/// matrix, and its bounds after the matrix. Of an image only its size: the UI asks for the pixels
/// once (`doc.image`), and not with every answer that has the object in it.
/// How many times higher a matrix makes a text.
fn scale_of(transform: Affine) -> f64 {
    let [_, _, c, d, _, _] = transform.as_coeffs();
    let scale = c.hypot(d);
    if scale > 0.0 { scale } else { 1.0 }
}

fn object_view(object: &Object) -> Value {
    let paths: Vec<Value> = object
        .paths
        .iter()
        .flat_map(|path| geom::flatten(path, ""))
        .map(|path| json!({ "points": path.points, "closed": path.closed }))
        .collect();
    // Of its curves or of its image.
    let bounds = doc::object_bounds(object).map(|b| [b.x0, b.y0, b.x1, b.y1]);
    json!({
        "id": object.id.0,
        "layer": object.layer.0,
        "transform": object.transform.as_coeffs(),
        "bounds": bounds,
        "paths": paths,
        "image": object.image.as_ref().map(|image| json!({
            "width": image.width,
            "height": image.height,
            "width_mm": image.width_mm,
            "height_mm": image.height_mm,
        })),
        "tabs": object.tabs.as_ref().map(|tabs| tabs.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>()),
        // As high as it is on the drawing.
        "text": object.text.as_ref().map(|text| text_view(&Text {
            height: text.height * scale_of(object.transform),
            ..text.clone()
        })),
    })
}

const CANCELLED: &str = "cancelled";

impl Session {
    pub fn editor(&mut self) -> &mut Editor {
        &mut self.editor
    }

    pub fn document(&self) -> &Document {
        self.editor.document()
    }

    /// Grows with every change, also across projects.
    pub fn revision(&self) -> u64 {
        self.offset + self.editor.revision()
    }

    pub fn is_dirty(&self) -> bool {
        self.editor.revision() != self.saved
    }

    /// What changed since `before`, or everything when there is no `before` (a new or opened
    /// project). `created` are the objects that the command made, for the UI to select them.
    fn change(&self, before: Option<&Document>, created: &[ObjectId]) -> Value {
        let document = self.document();
        let (changed, removed): (Vec<Value>, Vec<u64>) = match before {
            None => (
                document.objects.iter().map(object_view).collect(),
                Vec::new(),
            ),
            Some(before) => {
                let old: HashMap<ObjectId, &Object> =
                    before.objects.iter().map(|o| (o.id, o)).collect();
                let changed = document
                    .objects
                    .iter()
                    .filter(|object| old.get(&object.id) != Some(object))
                    .map(object_view)
                    .collect();
                let removed = before
                    .objects
                    .iter()
                    .filter(|object| document.object(object.id).is_none())
                    .map(|object| object.id.0)
                    .collect();
                (changed, removed)
            }
        };
        json!({
            "reset": before.is_none(),
            "revision": self.revision(),
            "dirty": self.is_dirty(),
            "path": self.path,
            "can_undo": self.editor.can_undo(),
            "can_redo": self.editor.can_redo(),
            "layers": document.layers.iter().map(layer_view).collect::<Vec<_>>(),
            "stock": {
                "cut": stock_view(&document.stock.cut),
                "plot": stock_view(&document.stock.plot),
                "mill": stock_view(&document.stock.mill),
            },
            "laser_tabs": tabs_view(&cam::automatic_tabs(document)),
            "order": document.objects.iter().map(|o| o.id.0).collect::<Vec<_>>(),
            "changed": changed,
            "removed": removed,
            "created": created.iter().map(|id| id.0).collect::<Vec<_>>(),
        })
    }

    /// Carries out a command as one step of undo and says what changed.
    pub(crate) fn apply(
        &mut self,
        command: Command,
        created: &[ObjectId],
    ) -> Result<Value, String> {
        let before = self.document().clone();
        // A command that changes nothing (an align of what is aligned) is no step of undo, which
        // would only make the next Undo seem to do nothing.
        if matches!(&command, Command::Batch(parts) if parts.is_empty()) {
            return Ok(self.change(Some(&before), created));
        }
        self.editor.apply(command).map_err(|e| e.to_string())?;
        Ok(self.change(Some(&before), created))
    }

    /// Starts again with a document, keeping the revision growing.
    fn replace(&mut self, document: Document, path: Option<PathBuf>) -> Value {
        self.offset = self.revision() + 1;
        self.editor = Editor::new(document);
        self.saved = self.editor.revision();
        self.path = path;
        self.change(None, &[])
    }

    /// A document that was not saved before the program ended.
    pub(crate) fn restore(&mut self, document: Document, path: Option<PathBuf>) -> Value {
        self.replace(document, path);
        // No revision is the saved one.
        self.saved = u64::MAX;
        self.change(None, &[])
    }

    pub(crate) fn path(&self) -> Option<&PathBuf> {
        self.path.as_ref()
    }

    fn may_throw_away(&self, discard: bool, dialogs: &dyn Dialogs) -> bool {
        !self.is_dirty() || discard || dialogs.discard_changes()
    }

    fn layer(&self, id: u64) -> Result<&Layer, String> {
        self.document()
            .layer(LayerId(id))
            .ok_or_else(|| format!("there is no layer {id}"))
    }

    /// The layer with the changes of the arguments.
    fn updated(&self, a: UpdateLayerArgs) -> Result<Layer, String> {
        let mut layer = self.layer(a.id)?.clone();
        if let Some(name) = a.name {
            layer.name = name;
        }
        if let Some(colour) = a.color {
            layer.color = project::colour(&colour).map_err(|e| e.to_string())?;
        }
        if let Some(cut) = a.cut {
            layer.cut = Cut {
                enabled: cut.enabled,
                power_percent: cut.power_percent,
                feed: cut.feed,
                passes: cut.passes,
                kind: cut.kind.map_or(layer.cut.kind.clone(), kind_of),
                tabs: cut.tabs.map_or(layer.cut.tabs, |tabs| LaserTabs {
                    count: tabs.count,
                    width: tabs.width,
                }),
                kerf: cut.kerf.unwrap_or(layer.cut.kerf),
                inside: cut.inside.unwrap_or(layer.cut.inside),
                lead: cut.lead.unwrap_or(layer.cut.lead),
                air: cut.air.unwrap_or(layer.cut.air),
                own: cut.own,
            };
        }
        if let Some(plot) = a.plot {
            layer.plot = Plot {
                enabled: plot.enabled,
                tool: match plot.tool {
                    ToolArg::Knife => Tool::Knife,
                    ToolArg::Pen => Tool::Pen,
                },
                passes: plot.passes,
                fill: plot.fill.map(|fill| Fill {
                    gap: fill.gap,
                    angle: fill.angle,
                    rings: false,
                }),
                own: plot.own,
            };
        }
        if let Some(mill) = a.mill {
            layer.mill = Mill {
                enabled: mill.enabled,
                operation: MILL_OPERATIONS
                    .iter()
                    .find(|(arg, _, _)| *arg as u8 == mill.operation as u8)
                    .map(|(_, operation, _)| *operation)
                    .expect("every operation is in the list"),
                tool: mill.tool,
                cutting: mill.cutting.map(|own| Cutting {
                    feed: own.feed,
                    plunge: own.plunge,
                    rpm: own.rpm,
                    pass_depth: own.pass_depth,
                }),
                depth: mill.depth,
                through: mill.through,
                dogbones: mill.dogbones,
                climb: mill.climb,
                ramp: mill.ramp,
                finish: mill.finish,
                own: mill.own,
                tabs: Tabs {
                    count: mill.tabs.count,
                    width: mill.tabs.width,
                    height: mill.tabs.height,
                },
            };
        }
        Ok(layer)
    }

    /// The tabs in the coordinates of their object, so that they go with it.
    fn tabs_of(&self, a: TabsOfArgs) -> Result<(ObjectId, Option<Vec<Point>>), String> {
        let id = ObjectId(a.id);
        let object = self
            .document()
            .object(id)
            .ok_or(format!("there is no object {}", a.id))?;
        let back = object.transform.inverse();
        let tabs: Option<Vec<Point>> = a.points.map(|points| {
            points
                .into_iter()
                .map(|[x, y]| back * Point::new(x, y))
                .collect()
        });
        // An object squashed to a line has no way back.
        if tabs.iter().flatten().any(|p| !p.is_finite()) {
            return Err("a tab cannot be placed on this shape".to_string());
        }
        Ok((id, tabs))
    }

    /// Another material or thickness, and the layers with the values that they have for it.
    fn set_stock(&mut self, a: SetStockArgs) -> Result<Value, String> {
        let mut parts = Vec::new();
        if let Some(stock) = a.stock.map(Stocks::from)
            && stock != self.document().stock
        {
            parts.push(Command::SetStock(stock));
        }
        for layer in a.layers {
            parts.push(Command::UpdateLayer(self.updated(layer)?));
        }
        if !a.amend || parts.is_empty() {
            return self.apply(Command::Batch(parts), &[]);
        }
        let before = self.document().clone();
        self.editor
            .amend(Command::Batch(parts))
            .map_err(|e| e.to_string())?;
        Ok(self.change(Some(&before), &[]))
    }

    /// The bytes of the toolpath of the document, for the laser or, when the arguments name one,
    /// for a plotter with its blade or a mill with its tools.
    pub fn plan(&self, args: &Value) -> Result<Vec<u8>, String> {
        let args: PlanArgs = parse(args.clone())?;
        let only = args.only();
        let document = moved(self.document(), args.at)?;
        let toolpath = match (args.plotter, args.mill) {
            (Some(_), Some(_)) => return Err("a job is for a plotter or for a mill".to_string()),
            (None, Some(mill)) => cam::mill::plan_only(&document, &mill_of(mill), only.as_deref())
                .map(|(toolpath, _)| toolpath),
            (None, None) => cam::plan_only(&document, only.as_deref()),
            (Some(plotter), None) => {
                let positive = |v: f64| v.is_finite() && v >= 0.0;
                if !positive(plotter.knife_offset) || !positive(plotter.overcut) {
                    return Err(
                        "the offset of the knife and the overcut must be 0 or more".to_string()
                    );
                }
                if plotter.frame.as_ref().is_some_and(|f| !positive(f.margin)) {
                    return Err("the margin of the frame must be 0 or more".to_string());
                }
                if plotter
                    .panels
                    .as_ref()
                    .is_some_and(|p| p.length.is_nan() || p.length <= 0.0)
                {
                    return Err("the length of a panel must be more than 0".to_string());
                }
                let (sheet, as_whole) = (plotter.sheet, plotter.as_whole);
                let plotter = cam::Plotter {
                    knife: cam::knife::Knife {
                        offset: plotter.knife_offset,
                        overcut: plotter.overcut,
                    },
                    frame: plotter.frame.map(|f| cam::frame::Frame {
                        margin: f.margin,
                        divide: f.divide,
                    }),
                    panels: plotter.panels.map(|p| cam::Panels {
                        length: p.length,
                        along: p.along.into(),
                        from_end: p.from_end,
                    }),
                };
                let mut document = document;
                if let Some(only) = &only {
                    if let Some(corner) = as_whole {
                        let whole =
                            cam::plan_plot(&document, &plotter).map_err(|e| e.to_string())?;
                        document = moved(&document, Some(start_of(&whole, corner)))?;
                    }
                    document.objects.retain(|object| only.contains(&object.id));
                }
                let toolpath = cam::plan_plot(&document, &plotter);
                match sheet {
                    Some(SheetArgs { marks, found }) => toolpath.and_then(|toolpath| {
                        cam::sheet::lay(toolpath, &cam::sheet::Sheet { marks, found })
                    }),
                    None => toolpath,
                }
            }
        }
        .map_err(|e| e.to_string())?;
        toolpath::to_bytes(&toolpath).map_err(|e| e.to_string())
    }

    /// The shades of grey of the image of an object, a byte per pixel, row by row from the top.
    pub fn image_pixels(&self, args: &Value) -> Result<Vec<u8>, String> {
        let id = args
            .get("id")
            .and_then(Value::as_u64)
            .ok_or("bad arguments: id is missing")?;
        let object = self
            .document()
            .object(ObjectId(id))
            .ok_or(format!("there is no object {id}"))?;
        let image = object
            .image
            .as_ref()
            .ok_or(format!("the object {id} is not an image"))?;
        Ok(image.pixels.to_vec())
    }

    /// A core command of the editor, or `None` if the command is not one of them.
    pub fn handle(
        &mut self,
        command: &str,
        args: Value,
        dialogs: &dyn Dialogs,
    ) -> Option<Result<Value, String>> {
        let result = match command {
            "doc.state" => Ok(self.change(None, &[])),
            "doc.undo" => {
                let before = self.document().clone();
                self.editor.undo();
                Ok(self.change(Some(&before), &[]))
            }
            "doc.redo" => {
                let before = self.document().clone();
                self.editor.redo();
                Ok(self.change(Some(&before), &[]))
            }
            "doc.import_svg" => (|| {
                let svg = args
                    .get("svg")
                    .and_then(Value::as_str)
                    .ok_or("bad arguments: svg is missing")?;
                let command = doc::import_svg(&mut self.editor, svg).map_err(|e| e.to_string())?;
                let page = geom::svg::page_size_mm(svg).map_err(|e| e.to_string())?;
                let command = in_corner(command, Some(page), corner_of(&args)?);
                let created = created_by(&command);
                self.apply(command, &created)
            })(),
            "doc.import_dxf" => parse::<ImportDxfArgs>(args).and_then(|a| self.import_dxf(a)),
            "doc.import_image" => (|| {
                let data = args
                    .get("data")
                    .and_then(Value::as_str)
                    .ok_or("bad arguments: data is missing")?;
                let bytes = doc::base64::decode(data).ok_or("bad arguments: data is not base64")?;
                let command =
                    doc::import_image(&mut self.editor, &bytes).map_err(|e| e.to_string())?;
                let command = in_corner(command, None, corner_of(&args)?);
                let created = created_by(&command);
                self.apply(command, &created)
            })(),
            "doc.set_tabs" => parse::<SetTabsArgs>(args).and_then(|a| {
                let items = a.items.into_iter().map(|item| self.tabs_of(item));
                let items = items.collect::<Result<Vec<_>, _>>()?;
                self.apply(Command::SetTabs(items), &[])
            }),
            "doc.transform" => parse::<TransformArgs>(args).and_then(|a| {
                self.apply(
                    Command::Transform {
                        ids: object_ids(a.ids),
                        by: Affine::new(a.matrix),
                    },
                    &[],
                )
            }),
            "doc.remove" => {
                parse::<Ids>(args).and_then(|a| self.apply(Command::Remove(object_ids(a.ids)), &[]))
            }
            "doc.repeat" => parse::<RepeatArgs>(args).and_then(|a| self.repeat(a)),
            "doc.duplicate" => parse::<Ids>(args).and_then(|a| self.duplicate(a.ids)),
            "doc.move_to_layer" => parse::<MoveToLayerArgs>(args).and_then(|a| {
                let moves = a
                    .ids
                    .into_iter()
                    .map(|id| (ObjectId(id), LayerId(a.layer)))
                    .collect();
                self.apply(Command::SetObjectLayers(moves), &[])
            }),
            "doc.add_layer" => parse::<AddLayerArgs>(args).and_then(|a| {
                let id = self.editor.new_layer_id();
                let index = self.document().layers.len();
                let layer = Layer {
                    id,
                    name: a.name,
                    color: doc::palette_colour(index),
                    cut: Cut::default(),
                    plot: Plot::default(),
                    mill: Mill::default(),
                };
                self.apply(Command::InsertLayer(index, layer), &[])
            }),
            "doc.update_layer" => parse::<UpdateLayerArgs>(args).and_then(|a| {
                let layer = self.updated(a)?;
                self.apply(Command::UpdateLayer(layer), &[])
            }),
            "doc.set_stock" => parse::<SetStockArgs>(args).and_then(|a| self.set_stock(a)),
            "doc.remove_layer" => parse::<LayerArgs>(args)
                .and_then(|a| self.apply(Command::RemoveLayer(LayerId(a.id)), &[])),
            "doc.move_layer" => parse::<MoveLayerArgs>(args).and_then(|a| {
                self.apply(
                    Command::MoveLayer {
                        id: LayerId(a.id),
                        to: a.to,
                    },
                    &[],
                )
            }),
            "doc.add_shape" => parse::<ShapeArgs>(args).and_then(|a| self.add_shape(a)),
            "doc.print_sheet" => parse::<PrintArgs>(args).and_then(|a| {
                let Some(path) = dialogs.print_path() else {
                    return Ok(json!({ CANCELLED: true }));
                };
                std::fs::write(&path, doc::print_svg(self.document(), &a.marks, a.first))
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                Ok(Value::Null)
            }),
            "doc.set_text" => parse::<SetTextArgs>(args).and_then(|a| self.set_text(a)),
            "doc.align" => parse::<AlignArgs>(args).and_then(|a| {
                let how = match a.how {
                    AlignArg::Left => Align::Left,
                    AlignArg::Centerx => Align::CenterX,
                    AlignArg::Right => Align::Right,
                    AlignArg::Top => Align::Top,
                    AlignArg::Centery => Align::CenterY,
                    AlignArg::Bottom => Align::Bottom,
                };
                let command = doc::align(self.document(), &object_ids(a.ids), how)
                    .map_err(|e| e.to_string())?;
                self.apply(command, &[])
            }),
            "doc.distribute" => parse::<DistributeArgs>(args).and_then(|a| {
                let axis = match a.axis {
                    AxisArg::Horizontal => Axis::Horizontal,
                    AxisArg::Vertical => Axis::Vertical,
                };
                let command = doc::distribute(self.document(), &object_ids(a.ids), axis)
                    .map_err(|e| e.to_string())?;
                self.apply(command, &[])
            }),
            "doc.pick" => parse::<PickArgs>(args).map(|a| {
                json!(
                    doc::pick(self.document(), doc::Point::new(a.x, a.y), a.tolerance)
                        .map(|id| id.0)
                )
            }),
            "doc.pick_inside" => parse::<PickInsideArgs>(args).map(|a| {
                let ids = doc::pick_inside(self.document(), doc::Rect::new(a.x0, a.y0, a.x1, a.y1));
                json!(ids.iter().map(|id| id.0).collect::<Vec<_>>())
            }),
            "project.new" => parse::<FileArgs>(args).map(|a| {
                if !self.may_throw_away(a.discard, dialogs) {
                    return json!({ CANCELLED: true });
                }
                self.replace(Document::default(), None)
            }),
            "project.open" => parse::<FileArgs>(args).and_then(|a| self.open(a, dialogs)),
            "project.save" => parse::<FileArgs>(args).and_then(|a| {
                let path = a
                    .path
                    .or_else(|| self.path.clone())
                    .or_else(|| dialogs.save_path(None));
                self.save(path)
            }),
            "project.save_as" => parse::<FileArgs>(args).and_then(|a| {
                let path = a.path.or_else(|| dialogs.save_path(self.path.as_deref()));
                self.save(path)
            }),
            _ => return None,
        };
        Some(result)
    }

    /// Copies in rows and columns, with the objects themselves in the corner. They are all selected then.
    fn repeat(&mut self, a: RepeatArgs) -> Result<Value, String> {
        let places = u64::from(a.columns) * u64::from(a.rows);
        if places == 0 || !(a.dx.is_finite() && a.dy.is_finite()) {
            return Err("bad arguments: the grid has no size".to_string());
        }
        if places * a.ids.len() as u64 > MOST_OBJECTS {
            return Err(format!("that would be more than {MOST_OBJECTS} objects"));
        }
        let ids = object_ids(a.ids);
        let originals = ids
            .iter()
            .map(|&id| self.document().object(id).cloned())
            .collect::<Option<Vec<Object>>>()
            .ok_or("bad arguments: there is no such object")?;
        let mut all = ids;
        let len = self.document().objects.len();
        let mut items = Vec::new();
        for (row, column) in (0..a.rows)
            .flat_map(|row| (0..a.columns).map(move |column| (row, column)))
            .skip(1)
        {
            let by = Affine::translate((a.dx * f64::from(column), a.dy * f64::from(row)));
            for object in &originals {
                let id = self.editor.new_object_id();
                all.push(id);
                let copy = Object {
                    id,
                    transform: by * object.transform,
                    ..object.clone()
                };
                items.push((len + items.len(), copy));
            }
        }
        if items.is_empty() {
            return self.apply(Command::Batch(Vec::new()), &all);
        }
        self.apply(Command::Insert(items), &all)
    }

    fn duplicate(&mut self, ids: Vec<u64>) -> Result<Value, String> {
        let mut copies = Vec::new();
        for id in object_ids(ids) {
            let object = self
                .document()
                .object(id)
                .ok_or_else(|| format!("there is no object {}", id.0))?
                .clone();
            copies.push(Object {
                id: self.editor.new_object_id(),
                ..object
            });
        }
        let len = self.document().objects.len();
        let created: Vec<ObjectId> = copies.iter().map(|o| o.id).collect();
        let items = copies
            .into_iter()
            .enumerate()
            .map(|(k, o)| (len + k, o))
            .collect();
        self.apply(Command::Insert(items), &created)
    }

    fn add_shape(&mut self, args: ShapeArgs) -> Result<Value, String> {
        self.layer(args.layer)?;
        let path = match args.shape {
            ShapeKind::Rectangle => geom::shapes::rectangle(args.width, args.height),
            ShapeKind::Ellipse => geom::shapes::ellipse(args.width, args.height),
            ShapeKind::Line => geom::shapes::line(args.width, args.height),
        };
        let id = self.editor.new_object_id();
        let object = Object {
            tabs: None,
            text: None,
            id,
            layer: LayerId(args.layer),
            paths: vec![path],
            image: None,
            transform: Affine::translate((args.x, args.y)),
        };
        let len = self.document().objects.len();
        self.apply(Command::Insert(vec![(len, object)]), &[id])
    }

    /// The drawing, with what was left out of it; or its size in its units, when the user has to say what they are.
    fn import_dxf(&mut self, args: ImportDxfArgs) -> Result<Value, String> {
        let drawing = match geom::dxf::import(&args.dxf, args.unit) {
            Ok(drawing) => drawing,
            Err(DxfError::NoUnit { width, height }) => {
                return Ok(json!({ "no_unit": [width, height] }));
            }
            Err(e) => return Err(e.to_string()),
        };
        let page = (drawing.width, drawing.height);
        let command = doc::import_curves(&mut self.editor, drawing.curves);
        let command = in_corner(command, Some(page), args.corner);
        let created = created_by(&command);
        let mut change = self.apply(command, &created)?;
        change["left_out"] = json!(drawing.left_out);
        Ok(change)
    }

    fn set_text(&mut self, args: SetTextArgs) -> Result<Value, String> {
        let text = Text::from(args.text);
        let made = fonts::outlines(&text)?;
        let (place, object) = match args.at {
            TextPlace::New { layer, x, y } => {
                self.layer(layer)?;
                let object = Object {
                    id: self.editor.new_object_id(),
                    layer: LayerId(layer),
                    paths: made.paths,
                    image: None,
                    transform: Affine::translate((x, y)),
                    tabs: None,
                    text: Some(text),
                };
                (self.document().objects.len(), object)
            }
            TextPlace::Changed { id } => {
                let objects = &self.document().objects;
                let place = objects
                    .iter()
                    .position(|object| object.id.0 == id && object.text.is_some())
                    .ok_or_else(|| format!("there is no text {id}"))?;
                let old = &objects[place];
                let object = Object {
                    paths: made.paths,
                    // The height is the one that the user sees, so the matrix does not make it larger again.
                    transform: old.transform * Affine::scale(1.0 / scale_of(old.transform)),
                    tabs: None,
                    text: Some(text),
                    ..old.clone()
                };
                (place, object)
            }
        };
        let id = object.id;
        let mut steps = vec![Command::Insert(vec![(place, object)])];
        if self.document().object(id).is_some() {
            steps.insert(0, Command::Remove(vec![id]));
        }
        self.apply(Command::Batch(steps), &[id])
    }

    fn open(&mut self, args: FileArgs, dialogs: &dyn Dialogs) -> Result<Value, String> {
        if !self.may_throw_away(args.discard, dialogs) {
            return Ok(json!({ CANCELLED: true }));
        }
        let Some(path) = args.path.or_else(|| dialogs.open_path()) else {
            return Ok(json!({ CANCELLED: true }));
        };
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let document = project::load(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(self.replace(document, Some(path)))
    }

    fn save(&mut self, path: Option<PathBuf>) -> Result<Value, String> {
        let Some(path) = path else {
            return Ok(json!({ CANCELLED: true }));
        };
        // Written next to it first and then renamed, so that a failure never leaves half a file.
        let partial = path.with_extension("rezik.partial");
        std::fs::write(&partial, project::save(self.document()))
            .and_then(|()| std::fs::rename(&partial, &path))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        self.path = Some(path);
        self.saved = self.editor.revision();
        Ok(self.change(Some(&self.document().clone()), &[]))
    }
}

/// The corner of the material that lies at the origin, where the head starts. A drawing lies on the
/// material, so beside the origin in the directions away from the corner.
#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Corner {
    pub right: bool,
    pub bottom: bool,
}

impl Corner {
    /// Moves what lies from (0, 0) to (`width`, `height`) with this corner of it to the origin.
    pub fn shift(self, width: f64, height: f64) -> Affine {
        Affine::translate((
            if self.right { -width } else { 0.0 },
            if self.bottom { -height } else { 0.0 },
        ))
    }
}

/// The `corner` of the arguments, the bottom left when they have none.
fn corner_of(args: &Value) -> Result<Corner, String> {
    match args.get("corner") {
        None => Ok(Corner {
            right: false,
            bottom: true,
        }),
        Some(corner) => {
            serde_json::from_value(corner.clone()).map_err(|e| format!("bad arguments: {e}"))
        }
    }
}

/// An import moved so that the corner of its page is at the origin. The page of an image is the
/// image (`page` None). The core keeps the drawing as SVG has it, with y down, and the screen and
/// the machine show it the same way.
fn in_corner(command: Command, page: Option<(f64, f64)>, corner: Corner) -> Command {
    match command {
        Command::Insert(items) => Command::Insert(
            items
                .into_iter()
                .map(|(at, mut object)| {
                    let image = object.image.as_ref();
                    let (width, height) = page
                        .or(image.map(|image| (image.width_mm, image.height_mm)))
                        .unwrap_or((0.0, 0.0));
                    object.transform = corner.shift(width, height) * object.transform;
                    (at, object)
                })
                .collect(),
        ),
        Command::Batch(commands) => Command::Batch(
            commands
                .into_iter()
                .map(|command| in_corner(command, page, corner))
                .collect(),
        ),
        other => other,
    }
}

/// The objects that a command inserts.
fn created_by(command: &Command) -> Vec<ObjectId> {
    match command {
        Command::Insert(items) => items.iter().map(|(_, o)| o.id).collect(),
        Command::Batch(commands) => commands.iter().flat_map(created_by).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    /// Answers as it is told and remembers what it was asked.
    #[derive(Default)]
    struct FakeDialogs {
        open: RefCell<Option<PathBuf>>,
        save: RefCell<Option<PathBuf>>,
        discard: Cell<bool>,
        asked: RefCell<Vec<&'static str>>,
    }

    impl Dialogs for FakeDialogs {
        fn open_path(&self) -> Option<PathBuf> {
            self.asked.borrow_mut().push("open");
            self.open.borrow().clone()
        }
        fn save_path(&self, _: Option<&Path>) -> Option<PathBuf> {
            self.asked.borrow_mut().push("save");
            self.save.borrow().clone()
        }
        fn print_path(&self) -> Option<PathBuf> {
            self.asked.borrow_mut().push("print");
            self.save.borrow().clone()
        }
        fn discard_changes(&self) -> bool {
            self.asked.borrow_mut().push("discard");
            self.discard.get()
        }
    }

    const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
        <g id="cut"><path d="M 0 0 H 10 V 10 H 0 Z"/></g><g id="mark"><path d="M 0 20 H 30"/></g></svg>"#;

    #[test]
    fn the_user_is_asked_before_the_session_is_locked() {
        struct Free<'a>(&'a Mutex<Session>);
        impl Free<'_> {
            fn path(&self) -> Option<PathBuf> {
                assert!(self.0.try_lock().is_ok(), "the window would wait");
                Some("a.rezik".into())
            }
        }
        impl Dialogs for Free<'_> {
            fn open_path(&self) -> Option<PathBuf> {
                self.path()
            }
            fn save_path(&self, _: Option<&Path>) -> Option<PathBuf> {
                self.path()
            }
            fn print_path(&self) -> Option<PathBuf> {
                self.path()
            }
            fn discard_changes(&self) -> bool {
                self.path().is_some()
            }
        }
        let session = Mutex::new(Session::default());
        let ask = |command| Answers::ask(command, &Value::Null, &session, &Free(&session));
        assert!(ask("project.open").open.is_some() && !ask("project.new").discard);
        assert!(ask("project.save").save.is_some() && ask("project.save_as").save.is_some());
        assert!(ask("doc.print_sheet").print.is_some() && ask("doc.undo").save.is_none());
        session.lock().unwrap().saved = u64::MAX;
        let open = ask("project.open");
        assert!(open.discard && open.open.is_some());
    }

    fn run(session: &mut Session, dialogs: &FakeDialogs, command: &str, args: Value) -> Value {
        session
            .handle(command, args, dialogs)
            .expect("a command of the editor")
            .unwrap_or_else(|e| panic!("{command}: {e}"))
    }

    fn imported() -> (Session, FakeDialogs) {
        let mut session = Session::default();
        let dialogs = FakeDialogs::default();
        run(
            &mut session,
            &dialogs,
            "doc.import_svg",
            json!({ "svg": SVG }),
        );
        (session, dialogs)
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rezik-session-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("project.rezik")
    }

    fn ids(value: &Value, key: &str) -> Vec<u64> {
        value[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap())
            .collect()
    }

    #[test]
    fn an_import_says_what_it_made_and_the_ui_gets_the_layers_and_objects() {
        let mut session = Session::default();
        let dialogs = FakeDialogs::default();

        let change = run(
            &mut session,
            &dialogs,
            "doc.import_svg",
            json!({ "svg": SVG }),
        );

        assert_eq!(change["reset"], false);
        assert_eq!(change["layers"].as_array().unwrap().len(), 2);
        assert_eq!(change["layers"][0]["name"], "cut");
        assert_eq!(change["layers"][0]["color"], "#1f77b4");
        assert_eq!(change["layers"][0]["cut"]["enabled"], false);
        assert_eq!(change["changed"].as_array().unwrap().len(), 2);
        assert_eq!(ids(&change, "created"), ids(&change, "order"));
        let square = &change["changed"][0];
        assert_eq!(square["paths"][0]["closed"], true);
        // The page is 100 mm high, and its bottom-left corner is put at the origin.
        assert_eq!(
            square["transform"],
            json!([1.0, 0.0, 0.0, 1.0, 0.0, -100.0])
        );
        assert!(change["dirty"].as_bool().unwrap());
        assert!(change["can_undo"].as_bool().unwrap());
    }

    #[test]
    fn an_import_lies_on_the_material_beside_the_corner_of_the_head() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="80mm" height="35mm" viewBox="0 0 80 35"><path d="M 0 0 H 80 V 35 H 0 Z"/></svg>"#;
        let place = |right: bool, bottom: bool| {
            let mut session = Session::default();
            let args = json!({ "svg": svg, "corner": { "right": right, "bottom": bottom } });
            run(
                &mut session,
                &FakeDialogs::default(),
                "doc.import_svg",
                args,
            );
            let b = doc::object_bounds(&session.document().objects[0]).unwrap();
            [b.x0, b.y0, b.x1, b.y1].map(|v| v.round() as i64)
        };
        assert_eq!(place(false, true), [0, -35, 80, 0]);
        assert_eq!(place(true, true), [-80, -35, 0, 0]);
        assert_eq!(place(true, false), [-80, 0, 0, 35]);
    }

    #[test]
    fn a_grid_of_copies_is_one_step_and_takes_the_tabs_with_it() {
        let (mut session, dialogs) = imported();
        let id = session.document().objects[0].id.0;
        let tabs = json!({ "items": [{ "id": id, "points": [[10.0, -90.0]] }] });
        run(&mut session, &dialogs, "doc.set_tabs", tabs);
        let count = session.document().objects.len();
        let grid = json!({ "ids": [id], "columns": 3, "rows": 2, "dx": 30.0, "dy": -20.0 });
        let change = run(&mut session, &dialogs, "doc.repeat", grid);
        assert_eq!(ids(&change, "created").len(), 6);
        let objects = &session.document().objects;
        assert_eq!(objects.len(), count + 5);
        let first = objects[0].transform.translation();
        let last = &objects[count + 4];
        assert_eq!(last.transform.translation() - first, (60.0, -20.0).into());
        assert_eq!(last.tabs, objects[0].tabs);
        run(&mut session, &dialogs, "doc.undo", Value::Null);
        assert_eq!(session.document().objects.len(), count);

        let huge =
            json!({ "ids": [id], "columns": 100_000, "rows": 100_000, "dx": 1.0, "dy": 1.0 });
        let answer = session.handle("doc.repeat", huge, &dialogs).unwrap();
        assert!(answer.unwrap_err().contains("20000"));
    }

    #[test]
    fn tabs_by_hand_are_points_of_the_drawing_and_go_with_their_object() {
        let (mut session, dialogs) = imported();
        let id = session.document().objects[0].id.0;
        let set = |points: Value| json!({ "items": [{ "id": id, "points": points }] });

        // The matrix of the square moves it by -100 in y.
        let change = run(
            &mut session,
            &dialogs,
            "doc.set_tabs",
            set(json!([[10.0, -90.0]])),
        );
        assert_eq!(ids(&change, "order").len(), 2);
        assert_eq!(change["changed"].as_array().unwrap().len(), 1);
        assert_eq!(change["changed"][0]["tabs"], json!([[10.0, 10.0]]));

        let change = run(&mut session, &dialogs, "doc.set_tabs", set(Value::Null));
        assert_eq!(change["laser_tabs"], json!([]));
        assert_eq!(change["changed"][0]["tabs"], Value::Null);
        let change = run(&mut session, &dialogs, "doc.undo", Value::Null);
        assert_eq!(change["changed"][0]["tabs"], json!([[10.0, 10.0]]));

        // The layer of the laser places its tabs with the change itself.
        let layer = session.document().objects[0].layer.0;
        let cut = json!({ "enabled": true, "power_percent": 80.0, "feed": 300.0, "passes": 1, "tabs": { "count": 3, "width": 0.5 }, "kerf": 0.15, "inside": true, "lead": 1.5, "air": true });
        run(&mut session, &dialogs, "doc.set_tabs", set(Value::Null));
        let change = run(
            &mut session,
            &dialogs,
            "doc.update_layer",
            json!({ "id": layer, "cut": cut }),
        );
        for field in ["tabs", "kerf", "inside", "lead", "air"] {
            assert_eq!(change["layers"][0]["cut"][field], cut[field]);
        }
        assert_eq!(change["laser_tabs"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn a_change_holds_only_the_objects_that_changed_and_those_that_went() {
        let (mut session, dialogs) = imported();
        let [square, line] = session
            .document()
            .objects
            .iter()
            .map(|o| o.id.0)
            .collect::<Vec<_>>()[..]
        else {
            panic!()
        };

        let moved = run(
            &mut session,
            &dialogs,
            "doc.transform",
            json!({ "ids": [square], "matrix": [1, 0, 0, 1, 5, 0] }),
        );
        assert_eq!(moved["changed"].as_array().unwrap().len(), 1);
        assert_eq!(moved["changed"][0]["id"], square);
        assert_eq!(
            moved["changed"][0]["bounds"][0].as_f64().unwrap().round(),
            5.0
        );

        let removed = run(
            &mut session,
            &dialogs,
            "doc.remove",
            json!({ "ids": [line] }),
        );
        assert_eq!(ids(&removed, "removed"), [line]);
        assert!(removed["changed"].as_array().unwrap().is_empty());
        assert_eq!(ids(&removed, "order"), [square]);
    }

    #[test]
    fn undo_and_redo_say_what_they_changed() {
        let (mut session, dialogs) = imported();
        let square = session.document().objects[0].id.0;
        run(
            &mut session,
            &dialogs,
            "doc.transform",
            json!({ "ids": [square], "matrix": [2, 0, 0, 2, 0, 0] }),
        );

        let undone = run(&mut session, &dialogs, "doc.undo", Value::Null);
        assert_eq!(
            undone["changed"][0]["transform"],
            json!([1.0, 0.0, 0.0, 1.0, 0.0, -100.0])
        );
        assert_eq!(undone["can_redo"], true);

        let redone = run(&mut session, &dialogs, "doc.redo", Value::Null);
        assert_eq!(
            redone["changed"][0]["transform"],
            json!([2.0, 0.0, 0.0, 2.0, 0.0, -200.0])
        );
    }

    #[test]
    fn layers_are_added_updated_moved_and_removed() {
        let (mut session, dialogs) = imported();
        let cut = session.document().layers[0].id.0;

        let added = run(
            &mut session,
            &dialogs,
            "doc.add_layer",
            json!({ "name": "engrave" }),
        );
        assert_eq!(added["layers"][2]["name"], "engrave");
        assert_eq!(added["layers"][2]["color"], "#2ca02c");

        let cut_on = json!({ "enabled": true, "power_percent": 80, "feed": 300, "passes": 2 });
        let updated = run(
            &mut session,
            &dialogs,
            "doc.update_layer",
            json!({ "id": cut, "name": "outline", "cut": cut_on }),
        );
        assert_eq!(updated["layers"][0]["name"], "outline");
        assert_eq!(updated["layers"][0]["cut"]["passes"], 2);
        assert_eq!(
            updated["layers"][0]["color"], "#1f77b4",
            "what is not given stays"
        );

        let moved = run(
            &mut session,
            &dialogs,
            "doc.move_layer",
            json!({ "id": cut, "to": 2 }),
        );
        assert_eq!(moved["layers"][2]["name"], "outline");

        let removed = run(
            &mut session,
            &dialogs,
            "doc.remove_layer",
            json!({ "id": cut }),
        );
        assert_eq!(removed["layers"].as_array().unwrap().len(), 2);
        assert_eq!(
            removed["removed"].as_array().unwrap().len(),
            1,
            "its object went with it"
        );
    }

    #[test]
    fn objects_are_moved_to_a_layer_duplicated_and_shapes_are_added() {
        let (mut session, dialogs) = imported();
        let square = session.document().objects[0].id.0;
        let mark = session.document().layers[1].id.0;

        let moved = run(
            &mut session,
            &dialogs,
            "doc.move_to_layer",
            json!({ "ids": [square], "layer": mark }),
        );
        assert_eq!(moved["changed"][0]["layer"], mark);

        let copied = run(
            &mut session,
            &dialogs,
            "doc.duplicate",
            json!({ "ids": [square] }),
        );
        let copy = ids(&copied, "created");
        assert_eq!(copy.len(), 1);
        assert_ne!(copy[0], square);

        let shape = json!({ "shape": "ellipse", "layer": mark, "x": 50, "y": 60, "width": 20, "height": 10 });
        let added = run(&mut session, &dialogs, "doc.add_shape", shape);
        let bounds = added["changed"][0]["bounds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect::<Vec<_>>();
        assert!(
            (bounds[0] - 50.0).abs() < 1e-3 && (bounds[3] - 70.0).abs() < 1e-3,
            "{bounds:?}"
        );
        assert_eq!(ids(&added, "created").len(), 1);

        let bad =
            json!({ "shape": "star", "layer": mark, "x": 0, "y": 0, "width": 1, "height": 1 });
        assert!(
            session
                .handle("doc.add_shape", bad, &dialogs)
                .unwrap()
                .unwrap_err()
                .contains("bad arguments")
        );
    }

    #[test]
    fn align_distribute_and_pick_work_through_the_commands() {
        let (mut session, dialogs) = imported();
        let all: Vec<u64> = session.document().objects.iter().map(|o| o.id.0).collect();

        let aligned = run(
            &mut session,
            &dialogs,
            "doc.align",
            json!({ "ids": all, "how": "right" }),
        );
        assert_eq!(
            aligned["changed"].as_array().unwrap().len(),
            1,
            "only the square moves to the right edge of the line"
        );
        assert!(
            session
                .handle(
                    "doc.distribute",
                    json!({ "ids": all, "axis": "vertical" }),
                    &dialogs
                )
                .unwrap()
                .is_ok()
        );

        let line = all[1];
        assert_eq!(
            run(
                &mut session,
                &dialogs,
                "doc.pick",
                json!({ "x": 15, "y": -79.9, "tolerance": 0.5 })
            ),
            json!(line)
        );
        assert_eq!(
            run(
                &mut session,
                &dialogs,
                "doc.pick",
                json!({ "x": 90, "y": -10, "tolerance": 0.5 })
            ),
            Value::Null
        );
        let inside = run(
            &mut session,
            &dialogs,
            "doc.pick_inside",
            json!({ "x0": -1, "y0": -85, "x1": 31, "y1": -75 }),
        );
        assert_eq!(inside, json!([line]));
    }

    #[test]
    fn aligning_what_is_aligned_already_is_not_a_step_of_undo() {
        let (mut session, dialogs) = imported();
        let all: Vec<u64> = session.document().objects.iter().map(|o| o.id.0).collect();
        run(
            &mut session,
            &dialogs,
            "doc.align",
            json!({ "ids": all, "how": "left" }),
        );
        let revision = session.revision();

        // Both start at x = 0 already: nothing moves, so there is nothing to undo either.
        let again = run(
            &mut session,
            &dialogs,
            "doc.align",
            json!({ "ids": all, "how": "left" }),
        );

        assert_eq!(session.revision(), revision);
        assert!(again["changed"].as_array().unwrap().is_empty());
        assert!(session.editor.undo(), "the import is still the last step");
        assert!(session.document().objects.is_empty());
    }

    #[test]
    fn a_command_that_cannot_be_done_is_an_error_and_changes_nothing() {
        let (mut session, dialogs) = imported();
        let before = session.document().clone();
        let revision = session.revision();

        for (command, args) in [
            ("doc.remove", json!({ "ids": [999] })),
            (
                "doc.transform",
                json!({ "ids": [999], "matrix": [1, 0, 0, 1, 0, 0] }),
            ),
            ("doc.update_layer", json!({ "id": 999 })),
            (
                "doc.update_layer",
                json!({ "id": before.layers[0].id.0, "color": "red" }),
            ),
            ("doc.import_svg", json!({ "svg": "not svg" })),
            ("doc.transform", json!({ "ids": "all" })),
        ] {
            assert!(
                session.handle(command, args, &dialogs).unwrap().is_err(),
                "{command}"
            );
        }
        assert_eq!(session.document(), &before);
        assert_eq!(session.revision(), revision);
        assert!(
            session
                .handle("nothing.here", Value::Null, &dialogs)
                .is_none()
        );
    }

    #[test]
    fn a_project_is_saved_and_opened_again_and_is_then_not_dirty() {
        let (mut session, dialogs) = imported();
        let path = temp("save");

        let saved = run(
            &mut session,
            &dialogs,
            "project.save_as",
            json!({ "path": path }),
        );
        assert_eq!(saved["dirty"], false);
        assert_eq!(saved["path"], json!(path));
        assert!(
            dialogs.asked.borrow().is_empty(),
            "with a path nothing is asked"
        );
        let document = session.document().clone();

        let mut other = Session::default();
        let opened = run(
            &mut other,
            &dialogs,
            "project.open",
            json!({ "path": path }),
        );

        assert_eq!(opened["reset"], true);
        assert_eq!(opened["dirty"], false);
        assert_eq!(other.document(), &document);
        assert!(
            !path.with_extension("rezik.partial").exists(),
            "nothing is left beside it"
        );
    }

    #[test]
    fn save_asks_where_only_the_first_time() {
        let (mut session, dialogs) = imported();
        let path = temp("ask");
        *dialogs.save.borrow_mut() = Some(path.clone());

        run(&mut session, &dialogs, "project.save", Value::Null);
        let square = session.document().objects[0].id.0;
        run(
            &mut session,
            &dialogs,
            "doc.transform",
            json!({ "ids": [square], "matrix": [1, 0, 0, 1, 1, 1] }),
        );
        run(&mut session, &dialogs, "project.save", Value::Null);

        assert_eq!(*dialogs.asked.borrow(), ["save"]);
        assert_eq!(
            project::load(&std::fs::read_to_string(&path).unwrap()).unwrap(),
            *session.document()
        );
    }

    #[test]
    fn work_that_is_not_saved_is_not_thrown_away_unless_the_user_says_so() {
        let (mut session, dialogs) = imported();
        let document = session.document().clone();
        dialogs.discard.set(false);

        assert_eq!(
            run(&mut session, &dialogs, "project.new", Value::Null),
            json!({ "cancelled": true })
        );
        assert_eq!(
            run(&mut session, &dialogs, "project.open", Value::Null),
            json!({ "cancelled": true })
        );
        assert_eq!(session.document(), &document);
        assert_eq!(
            *dialogs.asked.borrow(),
            ["discard", "discard"],
            "the file dialog is not even opened"
        );

        dialogs.discard.set(true);
        let fresh = run(&mut session, &dialogs, "project.new", Value::Null);
        assert_eq!(fresh["reset"], true);
        assert!(session.document().objects.is_empty());
    }

    #[test]
    fn a_clean_project_is_left_without_a_question_and_discard_skips_it() {
        let mut session = Session::default();
        let dialogs = FakeDialogs::default();
        run(&mut session, &dialogs, "project.new", Value::Null);
        assert!(dialogs.asked.borrow().is_empty());

        run(
            &mut session,
            &dialogs,
            "doc.import_svg",
            json!({ "svg": SVG }),
        );
        run(
            &mut session,
            &dialogs,
            "project.new",
            json!({ "discard": true }),
        );
        assert!(dialogs.asked.borrow().is_empty());
    }

    #[test]
    fn a_cancelled_dialog_changes_nothing() {
        let (mut session, dialogs) = imported();
        dialogs.discard.set(true);

        assert_eq!(
            run(&mut session, &dialogs, "project.save", Value::Null),
            json!({ "cancelled": true })
        );
        assert_eq!(
            run(&mut session, &dialogs, "project.open", Value::Null),
            json!({ "cancelled": true })
        );
        assert!(session.is_dirty());
    }

    #[test]
    fn a_damaged_project_is_an_error_and_the_open_one_stays() {
        let (mut session, dialogs) = imported();
        let path = temp("damaged");
        std::fs::write(&path, "{ not a project").unwrap();
        let document = session.document().clone();

        let error = session
            .handle(
                "project.open",
                json!({ "path": path, "discard": true }),
                &dialogs,
            )
            .unwrap()
            .unwrap_err();

        assert!(error.contains("not a project"), "{error}");
        assert_eq!(session.document(), &document);
    }

    #[test]
    fn the_revision_keeps_growing_when_another_project_is_opened() {
        let (mut session, dialogs) = imported();
        let before = session.revision();

        let fresh = run(
            &mut session,
            &dialogs,
            "project.new",
            json!({ "discard": true }),
        );

        assert!(fresh["revision"].as_u64().unwrap() > before);
    }

    #[test]
    fn the_plan_for_a_mill_is_made_of_its_own_layers_with_the_tools_that_are_given() {
        let (mut session, dialogs) = imported();
        let layer = session.document().layers[0].id.0;
        // The tools as the settings of the machine have them, with their names and speeds.
        let job = json!({ "mill": { "safe_z": 5.0, "mirrored": true, "tools": [{
            "number": 2, "name": "Flat", "shape": "flat", "diameter": 3.175, "angle": 0.0,
            "feed": 600.0, "plunge": 200.0, "rpm": 10000, "pass_depth": 1.0
        }] } });
        let nothing = toolpath::from_bytes(&session.plan(&job).unwrap()).unwrap();
        assert!(nothing.ops.is_empty());

        let mill = json!({ "enabled": true, "operation": "pocket", "tool": 2, "depth": 1.5, "through": false, "own": true, "dogbones": true, "climb": true, "ramp": 3.0, "finish": 0.2,
                           "cutting": { "feed": 300.0, "plunge": 90.0, "rpm": 8000, "pass_depth": 0.5 },
                           "tabs": { "count": 0, "width": 4.0, "height": 1.0 } });
        let view = run(
            &mut session,
            &dialogs,
            "doc.update_layer",
            json!({ "id": layer, "mill": mill }),
        );

        // The view gives back what was sent, and the layer is off for the laser as before.
        assert_eq!(view["layers"][0]["mill"], mill);
        assert_eq!(view["layers"][0]["cut"]["enabled"], false);
        let toolpath = toolpath::from_bytes(&session.plan(&job).unwrap()).unwrap();
        assert_eq!(toolpath.ops[0], toolpath::Op::Tool(2));
        assert_eq!(toolpath.ops[1], toolpath::Op::Spindle(Some(8000)));
        // The preview: cuts at the depth of the layer, a time, and no layer that cuts nothing.
        let preview = mill_preview(session.document(), &job).unwrap();
        let deepest = preview["cuts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|cut| cut["depth"].as_f64().unwrap())
            .fold(0.0, f64::max);
        assert_eq!(deepest, 1.5);
        assert!(preview["seconds"].as_f64().unwrap() > 0.0);
        assert_eq!(preview["idle"], json!([]));
        // The tool to put in before the job starts.
        assert_eq!(preview["first_tool"], 2);
        // A tool wider than the shapes cuts no pocket in them, and the layer is named.
        let mut wide = job.clone();
        wide["mill"]["tools"][0]["diameter"] = json!(1000.0);
        let name = session.document().layers[0].name.clone();
        assert_eq!(
            mill_preview(session.document(), &wide).unwrap()["idle"],
            json!([name])
        );
        // A tool that the mill does not have is refused, and so is a job for two machines.
        let other = json!({ "mill": { "safe_z": 5.0, "mirrored": true, "tools": [] } });
        assert!(session.plan(&other).unwrap_err().contains("tool 2"));
        let both = json!({ "mill": { "safe_z": 5.0, "mirrored": true, "tools": [] },
                           "plotter": { "knife_offset": 0.0, "overcut": 0.0 } });
        assert!(session.plan(&both).is_err());
    }

    #[test]
    fn a_job_around_a_print_is_laid_on_the_sheet_and_the_sheet_is_saved_for_the_printer() {
        let (mut session, dialogs) = (Session::default(), FakeDialogs::default());
        run(
            &mut session,
            &dialogs,
            "doc.add_layer",
            json!({ "name": "cut" }),
        );
        let layer = session.document().layers[0].id.0;
        let shape = json!({ "shape": "rectangle", "layer": layer, "x": 0.0, "y": 0.0, "width": 20.0, "height": 10.0 });
        run(&mut session, &dialogs, "doc.add_shape", shape);
        run(
            &mut session,
            &dialogs,
            "doc.update_layer",
            json!({ "id": layer, "plot": { "enabled": true, "tool": "pen", "passes": 1, "fill": null } }),
        );
        let marks = json!([[-10.0, -10.0], [30.0, -10.0], [-10.0, 20.0], [30.0, 20.0]]);
        // As it was drawn, 1 mm from the origin.
        let found = json!([[1.0, 1.0], [41.0, 1.0], [1.0, 31.0], [41.0, 31.0]]);
        let args = |found: &Value| json!({ "plotter": { "knife_offset": 0.0, "overcut": 0.0, "sheet": { "marks": marks, "found": found } } });
        let laid = toolpath::from_bytes(&session.plan(&args(&found)).unwrap()).unwrap();
        let origin = toolpath::Point {
            x: -11.0,
            y: -11.0,
            z: 0.0,
        };
        assert_eq!(laid.ops[0], toolpath::Op::Origin(origin));
        assert_eq!(laid.ops.len(), 6);
        let missed = json!([[1.0, 1.0], [41.0, 1.0], [1.0, 31.0], [1.0, 1.0]]);
        assert!(
            session
                .plan(&args(&missed))
                .unwrap_err()
                .contains("find them again")
        );

        let print = json!({ "marks": marks, "first": 2 });
        assert_eq!(
            run(&mut session, &dialogs, "doc.print_sheet", print.clone()),
            json!({ CANCELLED: true })
        );
        let path = std::env::temp_dir().join(format!("rezik-print-{}.svg", std::process::id()));
        *dialogs.save.borrow_mut() = Some(path.clone());
        run(&mut session, &dialogs, "doc.print_sheet", print);
        let svg = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(svg.contains("id=\"marks\""), "{svg}");
    }

    #[test]
    fn the_plan_for_a_plotter_is_made_of_its_own_layers_with_the_blade_that_is_given() {
        let (mut session, dialogs) = imported();
        let layer = session.document().layers[0].id.0;
        let blade = json!({ "plotter": { "knife_offset": 0.25, "overcut": 0.5 } });
        // No layer is on for the plotter yet.
        let nothing = toolpath::from_bytes(&session.plan(&blade).unwrap()).unwrap();
        assert!(nothing.ops.is_empty());

        let view = run(
            &mut session,
            &dialogs,
            "doc.update_layer",
            json!({ "id": layer, "plot": { "enabled": true, "tool": "knife", "passes": 1, "fill": null } }),
        );

        // The view shows it, and the laser settings of the layer are as they were.
        assert_eq!(view["layers"][0]["plot"]["enabled"], true);
        assert_eq!(view["layers"][0]["plot"]["tool"], "knife");
        assert_eq!(view["layers"][0]["cut"]["enabled"], false);
        let knife = cam::knife::Knife {
            offset: 0.25,
            overcut: 0.5,
        };
        let plotter = |frame, panels| cam::Plotter {
            knife,
            frame,
            panels,
        };
        assert_eq!(
            toolpath::from_bytes(&session.plan(&blade).unwrap()).unwrap(),
            cam::plan_plot(session.document(), &plotter(None, None)).unwrap()
        );
        // Without a plotter it is the job of the laser, which has nothing switched on.
        let laser = toolpath::from_bytes(&session.plan(&Value::Null).unwrap()).unwrap();
        assert!(laser.ops.is_empty());
        // A blade that cannot be is refused.
        let bad = json!({ "plotter": { "knife_offset": -1.0, "overcut": 0.0 } });
        assert!(session.plan(&bad).is_err());
        // With a frame the job is that of the core with the same frame, and longer.
        let framed = json!({ "plotter": { "knife_offset": 0.25, "overcut": 0.5, "frame": { "margin": 5.0, "divide": true } } });
        let frame = cam::frame::Frame {
            margin: 5.0,
            divide: true,
        };
        let with_frame = toolpath::from_bytes(&session.plan(&framed).unwrap()).unwrap();
        assert_eq!(
            with_frame,
            cam::plan_plot(session.document(), &plotter(Some(frame), None)).unwrap()
        );
        assert!(
            with_frame.ops.len()
                > cam::plan_plot(session.document(), &plotter(None, None))
                    .unwrap()
                    .ops
                    .len()
        );
        // Panels go to the core as they are given, and a length that cannot be is refused.
        let panelled = json!({ "plotter": { "knife_offset": 0.25, "overcut": 0.5, "panels": { "length": 300.0, "along": "y", "from_end": true } } });
        let panels = cam::Panels {
            length: 300.0,
            along: cam::Axis::Y,
            from_end: true,
        };
        assert_eq!(
            toolpath::from_bytes(&session.plan(&panelled).unwrap()).unwrap(),
            cam::plan_plot(session.document(), &plotter(None, Some(panels))).unwrap()
        );
        let bad = json!({ "plotter": { "knife_offset": 0.25, "overcut": 0.5, "panels": { "length": 0.0, "along": "x", "from_end": false } } });
        assert!(session.plan(&bad).is_err());
        let bad = json!({ "plotter": { "knife_offset": 0.25, "overcut": 0.5, "frame": { "margin": -1.0, "divide": false } } });
        assert!(session.plan(&bad).is_err());
    }

    #[test]
    fn a_job_may_be_only_of_some_objects_and_start_at_another_place() {
        let mut session = Session::default();
        let dialogs = FakeDialogs::default();
        run(
            &mut session,
            &dialogs,
            "doc.add_layer",
            json!({ "name": "a" }),
        );
        let layer = session.document().layers[0].id.0;
        for x in [20.0, 50.0] {
            run(
                &mut session,
                &dialogs,
                "doc.add_shape",
                json!({ "shape": "rectangle", "layer": layer, "x": x, "y": -40.0, "width": 10.0, "height": 10.0 }),
            );
        }
        let mut document = session.document().clone();
        let mill = json!({ "safe_z": 5.0, "mirrored": true, "tools": [{
            "number": 1, "name": "Flat", "shape": "flat", "diameter": 2.0, "angle": 0.0,
            "feed": 600.0, "plunge": 200.0, "rpm": 10000, "pass_depth": 1.0
        }] });
        document.layers[0].cut.enabled = true;
        document.layers[0].cut.feed = 600.0;
        document.layers[0].cut.power_percent = 50.0;
        document.layers[0].plot.enabled = true;
        document.layers[0].mill.enabled = true;
        document.layers[0].mill.tool = 1;
        document.layers[0].mill.depth = 1.0;
        let second = document.objects[1].id.0;
        // An image goes with the job as the curves do: the matrix of every object is moved.
        let there = moved(&document, Some([50.0, -30.0])).unwrap();
        assert_eq!(
            there.objects[1].transform,
            Affine::translate((-50.0, 30.0)) * document.objects[1].transform
        );
        assert!(moved(&document, Some([f64::NAN, 0.0])).is_err());

        let session = Session::of(document);
        let bounds = |args: &Value| {
            let path = toolpath::from_bytes(&session.plan(args).unwrap()).unwrap();
            let ends = path.ops.iter().filter_map(|op| match op {
                toolpath::Op::Feed { to, .. } => Some([to.x, to.y]),
                _ => None,
            });
            ends.fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, [x, y]| {
                [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]
            })
            .map(|v| v.round())
        };
        for machine in [
            json!({}),
            json!({ "plotter": { "knife_offset": 0.0, "overcut": 0.0 } }),
            json!({ "mill": mill }),
        ] {
            let with = |more: Value| {
                let mut args = machine.clone();
                args.as_object_mut()
                    .unwrap()
                    .extend(more.as_object().unwrap().clone());
                bounds(&args)
            };
            // The tool of the mill goes around the shape.
            let r = if machine.get("mill").is_some() {
                1.0
            } else {
                0.0
            };
            assert_eq!(
                with(json!({})),
                [20.0 - r, -40.0 - r, 60.0 + r, -30.0 + r],
                "{machine}"
            );
            assert_eq!(
                with(json!({ "only": [second] })),
                [50.0 - r, -40.0 - r, 60.0 + r, -30.0 + r],
                "{machine}"
            );
            assert_eq!(
                with(json!({ "only": [second], "at": [50.0, -30.0] })),
                [-r, -10.0 - r, 10.0 + r, r],
                "{machine}"
            );
        }

        // The preview of the mill stays in the place of the drawing, and a layer without a chosen object is no mistake.
        let preview = |only: Value| {
            mill_preview(
                session.document(),
                &json!({ "mill": mill, "only": only, "at": [50.0, -30.0] }),
            )
            .unwrap()
        };
        assert_eq!(preview(json!([]))["idle"], json!([]));
        assert_eq!(preview(json!([]))["cuts"], json!([]));
        let some = preview(json!([second]));
        let xs = some["cuts"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|cut| cut["points"].as_array().unwrap());
        assert!(xs.map(|p| p[0].as_f64().unwrap()).all(|x| x > 48.0));
    }

    #[test]
    fn a_chosen_part_is_cut_by_a_knife_where_it_was_in_the_whole_job() {
        let mut session = Session::default();
        let dialogs = FakeDialogs::default();
        run(
            &mut session,
            &dialogs,
            "doc.add_layer",
            json!({ "name": "a" }),
        );
        let layer = session.document().layers[0].id.0;
        // The first one touches the corner, so the holder of the knife reaches past it.
        for x in [0.0, 30.0] {
            let shape = json!({ "shape": "rectangle", "layer": layer, "x": x, "y": -10.0 - x, "width": 10.0, "height": 10.0 });
            run(&mut session, &dialogs, "doc.add_shape", shape);
        }
        let mut document = session.document().clone();
        document.layers[0].plot.enabled = true;
        let second = document.objects[1].id.0;
        let session = Session::of(document);
        let profile = |right, bottom| post::Profile {
            invert_x: right,
            invert_y: bottom,
            ..post::Profile::default()
        };
        // The places that the machine cuts at, in units of the plotter.
        let cuts = |args: &Value, profile: &post::Profile| {
            let toolpath = toolpath::from_bytes(&session.plan(args).unwrap()).unwrap();
            post::hpgl(&toolpath, profile)
                .unwrap()
                .into_iter()
                .filter(|line| line.starts_with("PD"))
                .collect::<Vec<_>>()
        };
        for (right, bottom) in [(false, true), (true, true), (true, false), (false, false)] {
            let args = json!({ "plotter": { "knife_offset": 0.25, "overcut": 0.5 } });
            let whole = cuts(&args, &profile(right, bottom));
            let args = json!({ "only": [second], "plotter": { "knife_offset": 0.25, "overcut": 0.5,
                "as_whole": { "right": right, "bottom": bottom } } });
            let part = cuts(&args, &profile(right, bottom));
            // But for the first turn of the blade, which another cut has turned before.
            let same = part.iter().filter(|line| whole.contains(line)).count();
            assert!(
                !part.is_empty() && same + 1 >= part.len(),
                "{right} {bottom}: {same} of {}",
                part.len()
            );
        }
    }

    #[test]
    fn the_plan_is_the_toolpath_of_the_document() {
        let (mut session, dialogs) = imported();
        let cut = session.document().layers[0].id.0;
        let on = json!({ "enabled": true, "power_percent": 50, "feed": 600, "passes": 1 });
        run(
            &mut session,
            &dialogs,
            "doc.update_layer",
            json!({ "id": cut, "cut": on }),
        );

        let bytes = session.plan(&Value::Null).unwrap();

        assert_eq!(
            toolpath::from_bytes(&bytes).unwrap(),
            cam::plan_document(session.document()).unwrap()
        );
        assert!(!toolpath::from_bytes(&bytes).unwrap().ops.is_empty());
    }
    const PNG: &[u8] = include_bytes!("../../../crates/doc/tests/images/grey-4x2.png");

    #[test]
    fn an_image_is_imported_on_a_layer_that_engraves_and_its_pixels_are_asked_for_apart() {
        let mut session = Session::default();
        let dialogs = FakeDialogs::default();

        let change = run(
            &mut session,
            &dialogs,
            "doc.import_image",
            json!({ "data": doc::base64::encode(PNG) }),
        );

        assert_eq!(change["layers"][0]["name"], "image");
        assert_eq!(
            change["layers"][0]["cut"]["kind"],
            json!({ "type": "engrave", "lines_per_mm": 10.0, "shading": "dither", "overscan": 2.5 })
        );
        let object = &change["changed"][0];
        assert_eq!(
            object["image"],
            json!({ "width": 4, "height": 2, "width_mm": 0.4, "height_mm": 0.2 }),
            "the pixels are not part of every answer"
        );
        // On the origin with its bottom-left corner.
        assert_eq!(object["bounds"], json!([0.0, -0.2, 0.4, 0.0]));
        assert_eq!(object["paths"], json!([]));
        let id = object["id"].as_u64().unwrap();
        assert_eq!(ids(&change, "created"), [id]);

        assert_eq!(
            session.image_pixels(&json!({ "id": id })).unwrap(),
            [0, 85, 170, 255, 255, 170, 85, 0]
        );
        assert!(session.image_pixels(&json!({ "id": 999 })).is_err());
        assert!(session.image_pixels(&json!({})).is_err());
        // An object of curves has no image.
        run(
            &mut session,
            &dialogs,
            "doc.import_svg",
            json!({ "svg": SVG }),
        );
        let curve = session.document().objects[1].id.0;
        assert!(session.image_pixels(&json!({ "id": curve })).is_err());
        assert_eq!(
            object_view(&session.document().objects[1])["image"],
            Value::Null
        );
    }

    #[test]
    fn what_is_not_an_image_is_refused_and_changes_nothing() {
        let mut session = Session::default();
        let dialogs = FakeDialogs::default();

        for bad in [
            json!({ "data": "not base64!" }),
            json!({ "data": "Zm9v" }),
            json!({}),
        ] {
            assert!(
                session
                    .handle("doc.import_image", bad, &dialogs)
                    .unwrap()
                    .is_err()
            );
        }
        assert!(session.document().objects.is_empty());
        assert!(!session.editor.can_undo());
    }

    #[test]
    fn the_kind_of_a_layer_is_set_with_its_settings_and_stays_when_it_is_not_given() {
        let (mut session, dialogs) = imported();
        let id = session.document().layers[0].id.0;
        let cut = |kind: Value| {
            let mut cut =
                json!({ "enabled": true, "power_percent": 30, "feed": 2000, "passes": 1 });
            if !kind.is_null() {
                cut["kind"] = kind;
            }
            json!({ "id": id, "cut": cut })
        };
        assert_eq!(
            session.change(None, &[])["layers"][0]["cut"]["kind"],
            json!({ "type": "cut" })
        );

        let fill = json!({ "type": "fill", "gap": 0.2, "angle": 45.0, "rings": true });
        let filled = run(
            &mut session,
            &dialogs,
            "doc.update_layer",
            cut(fill.clone()),
        );
        assert_eq!(filled["layers"][0]["cut"]["kind"], fill);
        assert_eq!(
            session.document().layers[0].cut.kind,
            doc::Kind::Fill(doc::Fill {
                gap: 0.2,
                angle: 45.0,
                rings: true,
            })
        );

        // The power changes, the kind is not given: it stays.
        let kept = run(&mut session, &dialogs, "doc.update_layer", cut(Value::Null));
        assert_eq!(kept["layers"][0]["cut"]["kind"], fill);

        let engrave =
            json!({ "type": "engrave", "lines_per_mm": 8.0, "shading": "grey", "overscan": 1.0 });
        let engraved = run(
            &mut session,
            &dialogs,
            "doc.update_layer",
            cut(engrave.clone()),
        );
        assert_eq!(engraved["layers"][0]["cut"]["kind"], engrave);

        let back = run(
            &mut session,
            &dialogs,
            "doc.update_layer",
            cut(json!({ "type": "cut" })),
        );
        assert_eq!(back["layers"][0]["cut"]["kind"], json!({ "type": "cut" }));

        for bad in [
            json!({ "type": "burn" }),
            json!({ "type": "fill" }),
            json!({ "type": "engrave", "lines_per_mm": 8.0, "shading": "sepia", "overscan": 1.0 }),
        ] {
            assert!(
                session
                    .handle("doc.update_layer", cut(bad), &dialogs)
                    .unwrap()
                    .is_err()
            );
        }
    }

    #[test]
    fn a_material_and_the_values_that_it_gives_are_one_step_of_undo() {
        let (mut session, dialogs) = imported();
        let layer = session.document().layers[0].id.0;
        let stock = |name: &str| {
            json!({ "cut": { "material": name, "thickness": 4.0 },
                    "plot": { "material": null, "thickness": 0.0 },
                    "mill": { "material": null, "thickness": 6.0 } })
        };
        let values = |feed: f64| json!([{ "id": layer, "cut": { "enabled": true, "power_percent": 80.0, "feed": feed, "passes": 1, "own": false } }]);
        let before = session.document().clone();

        let args = json!({ "stock": stock("Plywood"), "layers": values(300.0) });
        let view = run(&mut session, &dialogs, "doc.set_stock", args);

        assert_eq!(view["stock"], stock("Plywood"));
        assert_eq!(view["layers"][0]["cut"]["feed"], 300.0);
        assert_eq!(view["layers"][0]["cut"]["own"], false);
        run(&mut session, &dialogs, "doc.undo", Value::Null);
        assert_eq!(session.document(), &before);

        // What belongs to the last command goes away with it.
        run(
            &mut session,
            &dialogs,
            "doc.add_layer",
            json!({ "name": "new" }),
        );
        let args = json!({ "layers": values(500.0), "amend": true });
        run(&mut session, &dialogs, "doc.set_stock", args);
        assert_eq!(session.document().layers[0].cut.feed, 500.0);
        run(&mut session, &dialogs, "doc.undo", Value::Null);
        assert_eq!(session.document(), &before);
    }

    #[test]
    fn a_text_is_made_and_changed_in_its_place() {
        const FONT: &str = "Noto Sans";
        let (mut session, dialogs) = imported();
        let layer = session.document().layers[0].id.0;
        let text = |content: &str, font: &str, height: f64| json!({ "content": content, "font": font, "height": height, "spacing": 0.0, "line_spacing": 100.0, "align": "left" });
        let new = |text: Value| json!({ "text": text, "layer": layer, "x": 20.0, "y": 50.0 });
        let height = |object: &Value| {
            object["bounds"][3].as_f64().unwrap() - object["bounds"][1].as_f64().unwrap()
        };
        let before = session.document().clone();

        let made = run(
            &mut session,
            &dialogs,
            "doc.set_text",
            new(text("H", FONT, 10.0)),
        );
        let id = made["created"][0].as_u64().unwrap();
        let object = &made["changed"][0];
        assert!((height(object) - 10.0).abs() < 1e-3);
        assert!(
            (object["bounds"][3].as_f64().unwrap() - 50.0).abs() < 1e-3,
            "it stands on its place"
        );
        assert_eq!(object["text"]["content"], "H");

        // Made twice as high by its corner, it is 20 mm high, and stays so when the letters change.
        let twice = json!({ "ids": [id], "matrix": [2.0, 0.0, 0.0, 2.0, 0.0, 0.0] });
        let larger = run(&mut session, &dialogs, "doc.transform", twice);
        assert_eq!(larger["changed"][0]["text"]["height"], 20.0);
        let scaled = session.document().clone();
        let changed = json!({ "id": id, "text": text("HO", FONT, 20.0) });
        let view = run(&mut session, &dialogs, "doc.set_text", changed.clone());
        assert_eq!(view["changed"].as_array().unwrap().len(), 1);
        assert_eq!(view["changed"][0]["text"]["height"], 20.0);
        assert_eq!(view["order"], larger["order"]);
        let h = json!({ "id": id, "text": text("H", FONT, 20.0) });
        let view = run(&mut session, &dialogs, "doc.set_text", h);
        assert!((height(&view["changed"][0]) - 20.0).abs() < 1e-3);
        run(&mut session, &dialogs, "doc.undo", Value::Null);
        run(&mut session, &dialogs, "doc.undo", Value::Null);
        assert_eq!(session.document(), &scaled);

        // A project from a computer with another font: its curves are there, it only cannot be changed.
        let mut elsewhere = session.document().clone();
        let place = elsewhere.objects.iter().position(|o| o.id.0 == id).unwrap();
        elsewhere.objects[place].text.as_mut().unwrap().font = "Nowhere".to_string();
        let opened = project::load(&project::save(&elsewhere)).unwrap();
        assert_eq!(opened, elsewhere);
        session.replace(opened, None);
        let refused = json!({ "id": id, "text": text("HO", "Nowhere", 20.0) });
        let answer = session.handle("doc.set_text", refused, &dialogs).unwrap();
        assert_eq!(
            answer.unwrap_err(),
            "the font Nowhere is not on this computer"
        );
        assert_eq!(session.document(), &elsewhere);
        run(&mut session, &dialogs, "doc.set_text", changed);

        for bad in [
            new(text(" ", FONT, 10.0)),
            new(text("H", FONT, 0.0)),
            json!({ "text": text("H", FONT, 10.0), "layer": 999, "x": 0.0, "y": 0.0 }),
            json!({ "text": text("H", FONT, 10.0), "id": before.objects[0].id.0 }),
        ] {
            assert!(
                session
                    .handle("doc.set_text", bad, &dialogs)
                    .unwrap()
                    .is_err()
            );
        }
    }

    #[test]
    fn a_dxf_is_imported_and_a_missing_unit_asked_for() {
        let dxf = |unit: u32| {
            format!(
                "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n{unit}\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\ncut\n10\n5\n20\n5\n11\n15\n21\n9\n0\nTEXT\n1\nHi\n0\nENDSEC\n0\nEOF\n"
            )
        };
        let mut session = Session::default();
        let dialogs = FakeDialogs::default();
        let corner = json!({ "right": false, "bottom": true });

        let args = json!({ "dxf": dxf(4), "corner": corner });
        let view = run(&mut session, &dialogs, "doc.import_dxf", args);
        assert_eq!(view["left_out"], json!([["TEXT", 1]]));
        assert_eq!(view["layers"][0]["name"], "cut");
        assert_eq!(view["created"].as_array().unwrap().len(), 1);
        // Its corner is where the head starts, as of an SVG.
        assert_eq!(view["changed"][0]["bounds"], json!([0.0, -4.0, 10.0, 0.0]));
        run(&mut session, &dialogs, "doc.undo", Value::Null);
        assert!(session.document().layers.is_empty());

        let before = session.revision();
        let args = json!({ "dxf": dxf(0), "corner": corner });
        let asked = run(&mut session, &dialogs, "doc.import_dxf", args);
        assert_eq!(asked, json!({ "no_unit": [10.0, 4.0] }));
        assert_eq!(session.revision(), before);
        let args = json!({ "dxf": dxf(0), "unit": 25.4, "corner": corner });
        let view = run(&mut session, &dialogs, "doc.import_dxf", args);
        assert_eq!(view["changed"][0]["bounds"][2], 254.0);

        let args = json!({ "dxf": "nonsense", "corner": corner });
        let answer = session.handle("doc.import_dxf", args, &dialogs).unwrap();
        assert_eq!(answer.unwrap_err(), "this is not a DXF drawing");
    }
}
