// The library of materials of the machine that is worked with, and how the layers get their values from it: a material
// has a row of values for every operation (of a laser also for a thickness) or for every tool of a mill. The server
// keeps the rows without reading them, and its file may be edited by hand, so they are checked here.
import type { Cutting, DocumentState, Kind, LayerPatch, LayerView, Part, Stock } from "./document";
import { KINDS, kindOf, PLOT_TOOLS } from "./layers";
import type { Kind as MachineKind, Material, Tool } from "./protocol";
import { number } from "./settings";

export type Field = "power_percent" | "feed" | "passes" | "gap" | "lines_per_mm" | "kerf" | "plunge" | "rpm" | "pass_depth";
export type Values = Partial<Record<Field, number>>;
type Row = Material["rows"][number];

/** The values that a machine takes from a material, with their names for the user. */
export const FIELDS: Record<MachineKind, [Field, string][]> = {
  "grbl-laser": [["power_percent", "Power %"], ["feed", "Speed mm/min"], ["passes", "Passes"], ["kerf", "Kerf mm"], ["gap", "Gap mm"], ["lines_per_mm", "Lines per mm"]],
  "hpgl-plotter": [["passes", "Passes"]],
  "grbl-mill": [["feed", "Feed mm/min"], ["plunge", "Plunge mm/min"], ["rpm", "Spindle (S)"], ["pass_depth", "Pass mm"]],
};

/** What a new layer has: too little for most materials, and never too much. A mill has the values of its tool instead. */
const CAUTIOUS: Values = { power_percent: 10, feed: 600, passes: 1, gap: 0.1, lines_per_mm: 10, kerf: 0 };

/** Under what name a layer and the document keep what is for this kind of machine. */
export const partOf = (machine: MachineKind): Part => (machine === "grbl-mill" ? "mill" : machine === "hpgl-plotter" ? "plot" : "cut");

/** What a row of a material is for: an operation, or the number of a tool of a mill. */
export function keyOf(layer: LayerView, machine: MachineKind): string {
  if (machine === "grbl-mill") return String(layer.mill.tool);
  return machine === "hpgl-plotter" ? layer.plot.tool : kindOf(layer.cut).type;
}

/** All that a row can be for, with the names for the user. */
export function keysOf(machine: MachineKind, tools: { number: number | string; name: string }[]): [string, string][] {
  if (machine === "grbl-mill") return tools.map((tool) => [String(tool.number), `${tool.number}: ${tool.name}`]);
  return machine === "hpgl-plotter" ? PLOT_TOOLS : KINDS;
}

/** The values are for one thickness only: a laser fills and engraves at the top. */
export const byThickness = (machine: MachineKind, key: string) => machine === "grbl-laser" && key === "cut";

/** The values that only one operation has. */
const ONLY: Partial<Record<Field, string>> = { gap: "fill", lines_per_mm: "engrave", kerf: "cut" };

/** The values that a row of this key has. */
export const fieldsOf = (machine: MachineKind, key: string) =>
  FIELDS[machine].map(([field]) => field).filter((field) => (ONLY[field] ?? key) === key);

/** What a row says for a field. A row from before the kerf cuts along the curves. */
const said = (row: Row, field: Field) => row[field] ?? (field === "kerf" ? 0 : undefined);

function usable(field: Field, value: unknown): value is number {
  if (typeof value !== "number" || !Number.isFinite(value)) return false;
  if (field === "power_percent") return value >= 0 && value <= 100;
  if (field === "kerf") return value >= 0;
  return value > 0 && (Number.isInteger(value) || (field !== "passes" && field !== "rpm"));
}

const keyOfRow = (row: Row, machine: MachineKind) => String(machine === "grbl-mill" ? row.tool : (row.operation ?? "cut"));

/** What a material has for a key and a thickness, or null. A cut without a thickness is for all that have none of their own. */
export function valuesFor(material: Material, machine: MachineKind, key: string, thickness: number): Values | null {
  const rows = material.rows.filter((row) => keyOfRow(row, machine) === key);
  const row = byThickness(machine, key)
    ? (rows.find((row) => row.thickness === thickness) ?? rows.find((row) => row.thickness === undefined))
    : rows[0];
  if (row === undefined) return null;
  const fields = fieldsOf(machine, key);
  return fields.every((field) => usable(field, said(row, field))) ? Object.fromEntries(fields.map((field) => [field, said(row, field)])) : null;
}

/** The thicknesses that the material has something for, from the thinnest. */
export function thicknessesOf(material: Material, machine: MachineKind): number[] {
  const all = machine === "grbl-laser" ? material.rows.filter((row) => keyOfRow(row, machine) === "cut").map((row) => row.thickness) : (material.thicknesses ?? []);
  return [...new Set(all.filter((value): value is number => typeof value === "number" && value > 0))].sort((a, b) => a - b);
}

/** The thickness with values that is nearest to one that has none, or undefined. */
export function nearestThickness(material: Material, machine: MachineKind, key: string, thickness: number): number | undefined {
  if (!byThickness(machine, key)) return undefined;
  return thicknessesOf(material, machine)
    .filter((other) => valuesFor(material, machine, key, other) !== null)
    .sort((a, b) => Math.abs(a - thickness) - Math.abs(b - thickness))[0];
}

/** The values that a layer has now. A layer of a mill that is cut as its tool is has none. */
export function valuesOf(layer: LayerView, machine: MachineKind): Values | null {
  if (machine === "grbl-mill") return layer.mill.cutting === null ? null : { ...layer.mill.cutting };
  if (machine === "hpgl-plotter") return { passes: layer.plot.passes };
  const { power_percent, feed, passes } = layer.cut;
  const kind = kindOf(layer.cut);
  return {
    power_percent, feed, passes,
    ...(kind.type === "cut" ? { kerf: layer.cut.kerf ?? 0 } : {}), ...(kind.type === "fill" ? { gap: kind.gap } : {}), ...(kind.type === "engrave" ? { lines_per_mm: kind.lines_per_mm } : {}),
  };
}

export const valid = (values: Values | null) => values !== null && Object.entries(values).every(([field, value]) => usable(field as Field, value));

/** The layer with other values; null are the cautious ones of a new layer. What else the layer has stays. */
export function withValues(layer: LayerView, machine: MachineKind, values: Values | null, own: boolean): LayerView {
  if (machine === "grbl-mill") return { ...layer, mill: { ...layer.mill, cutting: values as Cutting | null, own } };
  const { passes, power_percent, feed, gap, lines_per_mm, kerf } = { ...CAUTIOUS, ...values } as Required<Values>;
  if (machine === "hpgl-plotter") return { ...layer, plot: { ...layer.plot, passes, own } };
  const kind = kindOf(layer.cut);
  const lines: Kind = kind.type === "fill" ? { ...kind, gap } : kind.type === "engrave" ? { ...kind, lines_per_mm } : kind;
  return { ...layer, cut: { ...layer.cut, power_percent, feed, passes, kind: lines, ...(kind.type === "cut" ? { kerf } : {}), own } };
}

export const patchOf = (layer: LayerView, machine: MachineKind): LayerPatch => ({ id: layer.id, [partOf(machine)]: layer[partOf(machine)] });

/** How a tool cuts by the settings of the mill. */
export function cuttingOf(number: number, tools: Tool[]): Cutting | null {
  const tool = tools.find((t) => t.number === number);
  return tool === undefined ? null : { feed: tool.feed, plunge: tool.plunge, rpm: tool.rpm, pass_depth: tool.pass_depth };
}

/**
 * Where the values of a layer come from: there is no material (`free`), they are its own (`own`), they are those of the
 * material (`material`), they were, but the material has others now (`changed`), or the material has none for it (`missing`).
 */
export type Source = "free" | "own" | "material" | "changed" | "missing";

export function sourceOf(layer: LayerView, machine: MachineKind, stock: Stock, material: Material | undefined): Source {
  if (material === undefined) return "free";
  if (layer[partOf(machine)].own) return "own";
  const wanted = valuesFor(material, machine, keyOf(layer, machine), stock.thickness);
  if (wanted === null) return "missing";
  const has = valuesOf(layer, machine);
  return has !== null && Object.entries(wanted).every(([field, value]) => has[field as Field] === value) ? "material" : "changed";
}

/** The layer as the material wants it. */
export const filled = (layer: LayerView, machine: MachineKind, stock: Stock, material: Material) =>
  withValues(layer, machine, valuesFor(material, machine, keyOf(layer, machine), stock.thickness), false);

/** What has to change in the layers for a material and a thickness: the values, but not of a layer with its own, and the depth of a cut through the material. */
export function follow(layers: LayerView[], machine: MachineKind, stock: Stock, material: Material | undefined): LayerPatch[] {
  return layers.flatMap((layer) => {
    const source = sourceOf(layer, machine, stock, material);
    let next = layer;
    if (material !== undefined && (source === "changed" || source === "missing")) next = filled(layer, machine, stock, material);
    if (machine === "grbl-mill" && layer.mill.through) next = { ...next, mill: { ...next.mill, depth: stock.thickness } };
    const part = partOf(machine);
    return JSON.stringify(next[part]) === JSON.stringify(layer[part]) ? [] : [patchOf(next, machine)];
  });
}

/** The material that is chosen for the machine, if the machine has it. */
export const chosenMaterial = (state: DocumentState | null, machine: MachineKind, materials: Material[]) =>
  materials.find((material) => material.name === state?.stock[partOf(machine)].material);

/** The library with the values of a layer as the row for it. */
export function kept(materials: Material[], name: string, layer: LayerView, machine: MachineKind, thickness: number): Material[] {
  return keptRow(materials, name, keyOf(layer, machine), valuesOf(layer, machine) ?? {}, machine, thickness);
}

/** The library with these values as the row for a key. */
export function keptRow(materials: Material[], name: string, key: string, values: Values, machine: MachineKind, thickness: number): Material[] {
  const cut = byThickness(machine, key);
  const row: Row = { ...(machine === "grbl-mill" ? { tool: Number(key) } : { operation: key }), ...(cut ? { thickness } : {}), ...values };
  const other = (old: Row) => keyOfRow(old, machine) !== key || (cut && old.thickness !== thickness);
  return materials.map((material) => (material.name === name ? { ...material, rows: [...material.rows.filter(other), row] } : material));
}

/** A row of the editor: numbers are typed as text. */
export interface RowForm {
  key: string;
  thickness: string;
  values: Partial<Record<Field, string>>;
}

export interface MaterialForm {
  /** The name before the changes, or null of a new one. */
  was: string | null;
  name: string;
  note: string;
  thicknesses: string;
  rows: RowForm[];
}

const text = (value: unknown) => (value === undefined ? "" : String(value));

export function toMaterialForm(material: Material, machine: MachineKind): MaterialForm {
  const rows = material.rows.map((row) => ({
    key: keyOfRow(row, machine), thickness: text(row.thickness),
    values: Object.fromEntries(FIELDS[machine].map(([field]) => [field, text(said(row, field))])),
  }));
  return { was: material.name, name: material.name, note: material.note, thicknesses: (material.thicknesses ?? []).join("; "), rows };
}

const listed = (thicknesses: string) => thicknesses.split(";").filter((part) => part.trim() !== "").map(number);

export function fromMaterialForm(form: MaterialForm, machine: MachineKind): Material {
  const rows = form.rows.map(({ key, thickness, values }): Row => ({
    ...(machine === "grbl-mill" ? { tool: Number(key) } : { operation: key }),
    ...(byThickness(machine, key) && thickness.trim() !== "" ? { thickness: number(thickness) } : {}),
    ...Object.fromEntries(fieldsOf(machine, key).map((field) => [field, number(values[field] ?? "")])),
  }));
  return { name: form.name.trim(), note: form.note.trim(), rows, ...(machine === "grbl-mill" ? { thicknesses: listed(form.thicknesses) } : {}) };
}

/** What cannot be saved: `name`, `thicknesses`, and of a row by its place `0-key` (there twice), `0-thickness` and its values, such as `0-feed`. */
export function invalidMaterial(form: MaterialForm, all: MaterialForm[], machine: MachineKind): string[] {
  const bad: string[] = [];
  if (form.name.trim() === "" || all.filter((other) => other.name.trim() === form.name.trim()).length > 1) bad.push("name");
  if (listed(form.thicknesses).some((value) => !(value > 0))) bad.push("thicknesses");
  const same = ({ key, thickness }: RowForm) => (byThickness(machine, key) ? `${key} ${thickness.trim() === "" ? "" : number(thickness)}` : key);
  form.rows.forEach((row, index) => {
    if (form.rows.filter((other) => same(other) === same(row)).length > 1) bad.push(`${index}-key`);
    if (byThickness(machine, row.key) && row.thickness.trim() !== "" && !(number(row.thickness) > 0)) bad.push(`${index}-thickness`);
    bad.push(...fieldsOf(machine, row.key).filter((field) => !usable(field, number(row.values[field] ?? ""))).map((field) => `${index}-${field}`));
  });
  return bad;
}

/** A new row for what has none yet, or like the last one. */
export function newRow(rows: RowForm[], machine: MachineKind, tools: Tool[]): RowForm {
  const key = keysOf(machine, tools).map(([key]) => key).find((key) => !rows.some((row) => row.key === key));
  const last = rows.at(-1);
  if (key === undefined && last !== undefined) return { ...last, key: machine === "grbl-laser" ? "cut" : last.key, thickness: "", values: { ...last.values } };
  const values = machine === "grbl-mill" ? { ...cuttingOf(Number(key), tools) } : CAUTIOUS;
  return { key: key ?? "", thickness: "", values: Object.fromEntries(Object.entries(values).map(([field, value]) => [field, String(value)])) };
}

/** A name that no material has yet. */
export function freeName(name: string, all: { name: string }[]): string {
  let free = name;
  for (let n = 2; all.some((other) => other.name === free); n++) free = `${name} ${n}`;
  return free;
}
