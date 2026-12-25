// Whether the settings of the layers make a job that can be cut.
import type { Cut, Cutting, DocumentState, Kind, LayerView, Mill, ObjectView, Plot } from "./document";
import type { Kind as MachineKind, Tool } from "./protocol";

export type Field =
  | "power_percent" | "feed" | "passes" | "gap" | "angle" | "lines_per_mm" | "overscan"
  | "plunge" | "rpm" | "pass_depth" | "tool" | "depth" | "tabs_count" | "tabs_width" | "tabs_height" | "kerf" | "lead" | "ramp" | "finish";

export const KINDS: [Kind["type"], string][] = [["cut", "Cut along the curves"], ["fill", "Fill the shapes"], ["engrave", "Engrave the images"]];
export const PLOT_TOOLS: [Plot["tool"], string][] = [["knife", "Knife"], ["pen", "Pen"]];
export const OPERATIONS: [Mill["operation"], string][] = [
  ["outside", "Cut out (outside)"], ["inside", "Cut a hole (inside)"], ["on", "Along the line"], ["pocket", "Pocket"], ["drill", "Drill"], ["engrave", "Engrave"], ["vcarve", "Carve with a V bit"],
];

/** Whether the layer is on for this kind of machine. */
export const enabledFor = (layer: LayerView, machine: MachineKind) =>
  (machine === "grbl-mill" ? layer.mill : machine === "hpgl-plotter" ? layer.plot : layer.cut).enabled;

/** One line about what the machine does with a layer. */
export function summaryOf(layer: LayerView, machine: MachineKind, t: (text: string) => string, locale: string): string {
  if (!enabledFor(layer, machine)) return t("Is not cut");
  const label = <K>(labels: [K, string][], key: K) => t(labels.find(([k]) => k === key)?.[1] ?? "");
  const number = (value: number) => value.toLocaleString(locale, { useGrouping: false });
  if (machine === "grbl-mill") return `${label(OPERATIONS, layer.mill.operation)}, ${number(layer.mill.depth)} mm`;
  if (machine === "hpgl-plotter") return `${label(PLOT_TOOLS, layer.plot.tool)}, ${t("Passes").toLowerCase()}: ${number(layer.plot.passes)}`;
  return `${label(KINDS, kindOf(layer.cut).type)}, ${number(layer.cut.power_percent)} %, ${number(layer.cut.feed)} mm/min`;
}

/** The kind of a layer with the settings that a new one starts with. */
export function defaultKind(type: Kind["type"]): Kind {
  if (type === "fill") return { type, gap: 0.1, angle: 0 };
  if (type === "engrave") return { type, lines_per_mm: 10, shading: "dither", overscan: 2.5 };
  return { type };
}

export function kindOf(cut: Cut): Kind {
  return cut.kind ?? { type: "cut" };
}

/**
 * The fields that are not usable: power outside 0 to 100, feed that is not positive, passes that are
 * not a whole number of at least 1; a gap or lines per mm that are not above zero, an angle that is
 * not a number, an overscan below zero; of a cut, tabs that are not a whole number or have no width, and a beam or a lead-in shorter than 0.
 */
export function invalidFields(cut: Cut): Field[] {
  const bad: Field[] = [];
  if (!(Number.isFinite(cut.power_percent) && cut.power_percent >= 0 && cut.power_percent <= 100)) {
    bad.push("power_percent");
  }
  if (!(Number.isFinite(cut.feed) && cut.feed > 0)) bad.push("feed");
  if (!(Number.isInteger(cut.passes) && cut.passes >= 1)) bad.push("passes");
  const kind = kindOf(cut);
  if (kind.type === "cut") bad.push(...(["kerf", "lead"] as const).filter((name) => !(Number.isFinite(cut[name] ?? 0) && (cut[name] ?? 0) >= 0)));
  if (kind.type === "cut" && cut.tabs !== undefined) {
    if (!(Number.isInteger(cut.tabs.count) && cut.tabs.count >= 0)) bad.push("tabs_count");
    if (!(Number.isFinite(cut.tabs.width) && cut.tabs.width > 0)) bad.push("tabs_width");
  }
  if (kind.type === "fill") {
    if (!(Number.isFinite(kind.gap) && kind.gap > 0)) bad.push("gap");
    if (!Number.isFinite(kind.angle)) bad.push("angle");
  }
  if (kind.type === "engrave") {
    if (!(Number.isFinite(kind.lines_per_mm) && kind.lines_per_mm > 0)) bad.push("lines_per_mm");
    if (!(Number.isFinite(kind.overscan) && kind.overscan >= 0)) bad.push("overscan");
  }
  return bad;
}

/** The fill of a pen that a layer starts with: wider apart than the lines of a laser. */
export const PEN_FILL = { gap: 1, angle: 45 };

/** The fields of the plotter that are not usable: passes below 1, a gap that is not above zero, an angle that is no number. */
export function invalidPlotFields(plot: Plot): Field[] {
  const bad: Field[] = [];
  if (!(Number.isInteger(plot.passes) && plot.passes >= 1)) bad.push("passes");
  if (plot.fill !== null) {
    if (!(Number.isFinite(plot.fill.gap) && plot.fill.gap > 0)) bad.push("gap");
    if (!Number.isFinite(plot.fill.angle)) bad.push("angle");
  }
  return bad;
}

/** The cutting values of a mill that are not above zero, or a speed of the spindle that is no whole number. */
export function invalidCuttingFields(cutting: Cutting): Field[] {
  const bad: Field[] = (["feed", "plunge", "pass_depth"] as const).filter((field) => !(Number.isFinite(cutting[field]) && cutting[field] > 0));
  if (!(Number.isInteger(cutting.rpm) && cutting.rpm > 0)) bad.push("rpm");
  return bad;
}

/** The operations of a mill that leave a wall on one side of the tool: they have a direction, and corners to clear. */
export const WITH_WALLS: Mill["operation"][] = ["outside", "inside", "pocket"];

/** The operations of a mill that go along a closed outline and can leave tabs. */
export const WITH_TABS: Mill["operation"][] = ["outside", "inside", "on"];

/**
 * The fields of the mill that are not usable: a tool that the machine does not have, a depth that
 * is not above zero, cutting values of its own that are not usable, tabs that are not a whole number of 0 or more, or that are not above zero in
 * width and height (also with a number of 0, because a shape can have tabs by hand).
 */
export function invalidMillFields(mill: Mill, tools: Tool[]): Field[] {
  const bad: Field[] = [];
  const chosen = tools.find((tool) => tool.number === mill.tool);
  if (chosen === undefined || (mill.operation === "vcarve" && chosen.shape !== "v")) bad.push("tool");
  if (!(Number.isFinite(mill.depth) && mill.depth > 0)) bad.push("depth");
  if (mill.cutting !== null) bad.push(...invalidCuttingFields(mill.cutting));
  const { ramp = 0, finish = 0 } = mill;
  if (!(ramp >= 0 && ramp <= 45)) bad.push("ramp");
  // More than half of the tool would leave a strip that no pass takes.
  if (!(finish >= 0 && finish <= (chosen?.diameter ?? 0) / 2)) bad.push("finish");
  if (WITH_TABS.includes(mill.operation)) {
    const { count, width, height } = mill.tabs;
    if (!(Number.isInteger(count) && count >= 0)) bad.push("tabs_count");
    if (!(Number.isFinite(width) && width > 0)) bad.push("tabs_width");
    if (!(Number.isFinite(height) && height > 0)) bad.push("tabs_height");
  }
  return bad;
}

/**
 * What the core says of a job of the mill: its cuts by depth in mm, its time in s, the layers that
 * cut nothing, and the tool that the job starts with (null when it cuts nothing).
 */
export interface MillPreview {
  cuts: { depth: number; points: [number, number][] }[];
  seconds: number;
  idle: string[];
  /** Those with a ramp where the tool goes straight down somewhere, because there is no room for it. */
  straight: string[];
  first_tool: number | null;
  /** Where the layers place tabs on their own, for the objects that have none by hand. */
  tabs: { object: number; at: [number, number] }[];
}

/** A line that the beam of a laser burns, and its width in mm. */
export interface Burned {
  kerf: number;
  points: [number, number][];
}

/** The beam of a laser goes elsewhere than the lines of the drawing on a layer that is cut, so it is worth showing. */
export const beamShows = (state: DocumentState) => state.layers.some(({ cut }) => cut.enabled && kindOf(cut).type === "cut" && ((cut.kerf ?? 0) > 0 || (cut.lead ?? 0) > 0));

/** A warning about a job of the mill: a text for the user, and the layers that it is about. */
export interface Warning {
  text: string;
  layers: string[];
}

/** What may be wrong with a job of the mill that the core makes anyway. */
export function millWarnings(state: DocumentState, thickness: number, preview: MillPreview): Warning[] {
  const warnings: Warning[] = [];
  const deep = state.layers.filter((layer) => layer.mill.enabled && layer.mill.depth > thickness).map((layer) => layer.name);
  if (deep.length > 0) warnings.push({ text: "Deeper than the material, into the board under it", layers: deep });
  const loose = state.layers.filter(({ id, mill }) => {
    // What is loose in a hole is waste, and its wall stays in the sheet.
    const around = mill.enabled && mill.operation === "outside";
    const held = mill.tabs.count > 0 || [...state.objects.values()].some((object) => object.layer === id && (object.tabs?.length ?? 0) > 0);
    return around && (mill.finish ?? 0) > 0 && mill.depth >= thickness && !held;
  });
  if (loose.length > 0) warnings.push({ text: "The finishing pass goes around parts that are loose by then: add tabs", layers: loose.map((layer) => layer.name) });
  if (preview.idle.length > 0) {
    warnings.push({ text: "Cut nothing: the tool is too wide for the shapes, or there are no curves", layers: preview.idle });
  }
  if (preview.straight.length > 0) {
    warnings.push({ text: "The tool goes straight down somewhere: there is no room for the ramp", layers: preview.straight });
  }
  return warnings;
}

/** The colour of a cut at `depth` mm in a material `thickness` mm thick: faint near the top, strong at the bottom, red below it. */
export function depthColor(depth: number, thickness: number, dark = false): string {
  if (depth > thickness) return dark ? "#ff6b5e" : "#d62728";
  const share = thickness > 0 ? depth / thickness : 1;
  return `hsl(210 80% ${Math.round(dark ? 40 + 45 * share : 75 - 55 * share)}%)`;
}

/**
 * The objects that a job of this machine does: those on the layers that are on for it, images for an engraving and curves
 * for everything else.
 */
export function workedObjects(state: DocumentState, machine: MachineKind): ObjectView[] {
  const layers = new Map(state.layers.filter((layer) => enabledFor(layer, machine)).map((layer) => [layer.id, layer]));
  return [...state.objects.values()].filter((object) => {
    const layer = layers.get(object.layer);
    return layer !== undefined && Boolean(object.image) === (machine === "grbl-laser" && kindOf(layer.cut).type === "engrave");
  });
}

/**
 * Something would be done (a layer that is on and has objects of its kind: images for an
 * engraving, curves for a cut or a fill), and every layer that would do something is valid. A
 * plotter and a mill do the layers that are on for them, and only curves; a mill needs the tool of
 * a layer among its `tools`.
 */
export function cutIsPossible(state: DocumentState | null, machine: MachineKind = "grbl-laser", tools: Tool[] = []): boolean {
  if (state === null) return false;
  const used = new Set(workedObjects(state, machine).map((object) => object.layer));
  const working = state.layers.filter((layer) => used.has(layer.id));
  const invalid = (layer: LayerView) =>
    machine === "grbl-mill" ? invalidMillFields(layer.mill, tools) : machine === "grbl-laser" ? invalidFields(layer.cut) : invalidPlotFields(layer.plot);
  return working.length > 0 && working.every((layer) => invalid(layer).length === 0);
}
