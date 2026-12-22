// The document as the core shows it to the UI. The core holds the document and answers every
// command with what changed; the UI keeps the latest state of it only to draw it.

/** How the pixels of an image become power. */
export type Shading = "grey" | "threshold" | "dither";

/** What a layer does with its objects: it cuts along its curves, fills its closed shapes with lines, or engraves its images. */
export type Kind =
  | { type: "cut" }
  | { type: "fill"; /** Between two lines, in mm. */ gap: number; /** In degrees. */ angle: number }
  | { type: "engrave"; lines_per_mm: number; shading: Shading; /** In mm. */ overscan: number };

export interface Cut {
  enabled: boolean;
  /** 0 to 100, of the full power of the machine. */
  power_percent: number;
  /** In mm/min. */
  feed: number;
  passes: number;
  /** A cut when it is not given. */
  kind?: Kind;
}

/** What a plotter does with a layer, beside what the laser does with it. */
export interface Plot {
  enabled: boolean;
  /** A drag knife, whose way is compensated for its blade, or a pen. */
  tool: "knife" | "pen";
  passes: number;
  /** The lines that a pen fills the closed shapes with, or null. */
  fill: { /** Between two lines, in mm. */ gap: number; /** In degrees. */ angle: number } | null;
}

/** What a mill does with a layer: the operation, the number of its tool, the depth below the top of the material. */
/** Of a mill: the feeds in mm/min, the speed of the spindle, and the depth of a pass in mm. */
export interface Cutting {
  feed: number;
  plunge: number;
  rpm: number;
  pass_depth: number;
}

export interface Mill {
  enabled: boolean;
  operation: "outside" | "inside" | "on" | "pocket" | "drill" | "engrave";
  tool: number;
  /** How this layer is cut, or null for the values that the tool has in the settings. */
  cutting: Cutting | null;
  /** In mm. */
  depth: number;
  /** Bridges that hold a part cut out along its outline; `height` in mm above the bottom of the cut. */
  tabs: { count: number; width: number; height: number };
}

export interface LayerView {
  id: number;
  name: string;
  /** `#rrggbb`. */
  color: string;
  cut: Cut;
  plot: Plot;
  mill: Mill;
}

export interface PathView {
  /** In the coordinates of the object, before its matrix. */
  points: [number, number][];
  closed: boolean;
}

export interface ObjectView {
  id: number;
  layer: number;
  /** `[a, b, c, d, e, f]`: a point (x, y) goes to (a x + c y + e, b x + d y + f), as in SVG. */
  transform: [number, number, number, number, number, number];
  /** `[x0, y0, x1, y1]` after the matrix, in mm, or null for an object with no curve. */
  bounds: [number, number, number, number] | null;
  paths: PathView[];
  /** The size of an image, from (0, 0) before the matrix. The pixels are asked for apart (`doc.image`). */
  image?: ImageView | null;
}

export interface ImageView {
  /** In pixels. */
  width: number;
  height: number;
  width_mm: number;
  height_mm: number;
}

/** The answer of the core to a command of the editor. */
export interface Change {
  /** Everything is new: a new or opened project. */
  reset: boolean;
  revision: number;
  dirty: boolean;
  path: string | null;
  can_undo: boolean;
  can_redo: boolean;
  layers: LayerView[];
  /** The ids of all the objects, in their order. */
  order: number[];
  changed: ObjectView[];
  removed: number[];
  /** The objects that the command made. */
  created: number[];
}

/** The answer when the user cancelled a dialog: nothing changed. */
export interface Cancelled {
  cancelled: true;
}

export interface DocumentState {
  revision: number;
  dirty: boolean;
  path: string | null;
  canUndo: boolean;
  canRedo: boolean;
  layers: LayerView[];
  objects: Map<number, ObjectView>;
  order: number[];
}

export function isCancelled(answer: Change | Cancelled): answer is Cancelled {
  return "cancelled" in answer && answer.cancelled === true;
}

/** The state after a change. The state that was given stays as it was. */
export function applyChange(state: DocumentState | null, change: Change): DocumentState {
  const objects = change.reset || state === null ? new Map<number, ObjectView>() : new Map(state.objects);
  for (const id of change.removed) objects.delete(id);
  for (const object of change.changed) objects.set(object.id, object);
  return {
    revision: change.revision,
    dirty: change.dirty,
    path: change.path,
    canUndo: change.can_undo,
    canRedo: change.can_redo,
    layers: change.layers,
    objects,
    order: change.order,
  };
}

/** The objects in their order, which is the order of drawing and, within a layer, of cutting. */
export function objectsInOrder(state: DocumentState): ObjectView[] {
  return state.order.map((id) => state.objects.get(id)).filter((object) => object !== undefined);
}
