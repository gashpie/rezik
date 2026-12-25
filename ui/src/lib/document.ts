// The document as the core shows it to the UI. The core holds the document and answers every
// command with what changed; the UI keeps the latest state of it only to draw it.

import type { TextView } from "./text";

/** How the pixels of an image become power. */
export type Shading = "grey" | "threshold" | "dither";

/** What a layer does with its objects: it cuts along its curves, fills its closed shapes with lines, or engraves its images. */
export type Kind =
  | { type: "cut" }
  | { type: "fill"; /** Between two lines, in mm. */ gap: number; /** In degrees. */ angle: number; /** Rings along the outline instead of parallel lines; the angle does nothing then. */ rings?: boolean }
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
  /** Places where the laser is dark on closed shapes of a layer that cuts; the width in mm. */
  tabs?: { count: number; width: number };
  /** The width of the cut in mm, half of which the beam keeps from the closed shapes; 0 when it is not given. */
  kerf?: number;
  /** The shapes are holes, so the beam goes inside them. */
  inside?: boolean;
  /** How far beside a closed shape the cut begins, in mm; 0 is on its line. */
  lead?: number;
  /** The air blows while the layer is done. */
  air?: boolean;
  /** The values were set by hand: a choice of a material leaves them. */
  own?: boolean;
}

/** What a plotter does with a layer, beside what the laser does with it. */
export interface Plot {
  enabled: boolean;
  /** A drag knife, whose way is compensated for its blade, or a pen. */
  tool: "knife" | "pen";
  passes: number;
  /** The lines that a pen fills the closed shapes with, or null. */
  fill: { /** Between two lines, in mm. */ gap: number; /** In degrees. */ angle: number } | null;
  own?: boolean;
}

/** Of a mill: the feeds in mm/min, the speed of the spindle, and the depth of a pass in mm. */
export interface Cutting {
  feed: number;
  plunge: number;
  rpm: number;
  pass_depth: number;
}

/** What a mill does with a layer: the operation, the number of its tool, the depth below the top of the material. */
export interface Mill {
  enabled: boolean;
  operation: "outside" | "inside" | "on" | "pocket" | "drill" | "engrave" | "vcarve";
  tool: number;
  /** How this layer is cut, or null for the values that the tool has in the settings. */
  cutting: Cutting | null;
  /** In mm. */
  depth: number;
  /** The depth is the thickness of the material, and follows it. */
  through?: boolean;
  /** Bridges that hold a part cut out along its outline; `height` in mm above the bottom of the cut. */
  tabs: { count: number; width: number; height: number };
  /** The inside corners are cleared too, a little into the material. */
  dogbones?: boolean;
  /** Climb milling instead of conventional. */
  climb?: boolean;
  /** How steeply the tool goes down along its way, in degrees; 0 is straight down. */
  ramp?: number;
  /** What a last pass at the full depth takes from the walls, in mm; 0 is no such pass. */
  finish?: number;
  own?: boolean;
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

/** What a layer has for one kind of machine. */
export type Part = "cut" | "plot" | "mill";

/** Changes of a layer; what is left out stays. */
export type LayerPatch = { id: number } & Partial<Omit<LayerView, "id">>;

/** The material that lies on a machine: its name in the library, or null, and its thickness in mm. */
export interface Stock {
  material: string | null;
  thickness: number;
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
  /** The tabs placed by hand, on its curves before the matrix, or null for those that its layer places. */
  tabs?: [number, number][] | null;
  /** What its curves were made of, if it is a text. */
  text?: TextView | null;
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
  stock: Record<Part, Stock>;
  /** Where the layers of the laser place tabs on their own. Those of the mill come with its preview. */
  laser_tabs?: { object: number; at: [number, number] }[];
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
  stock: Record<Part, Stock>;
  laserTabs: { object: number; at: [number, number] }[];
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
    stock: change.stock,
    laserTabs: change.laser_tabs ?? [],
    objects,
    order: change.order,
  };
}

/** The objects in their order, which is the order of drawing and, within a layer, of cutting. */
export function objectsInOrder(state: DocumentState): ObjectView[] {
  return state.order.map((id) => state.objects.get(id)).filter((object) => object !== undefined);
}
