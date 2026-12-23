// The library of materials of the machine that is worked with: what of a layer is kept under a name,
// and how it comes back into a layer. The server keeps the values without reading them, and its file
// may be edited by hand, so they are checked here.
import type { Cut, Cutting, Kind, LayerView, Mill, Plot } from "./document";
import { defaultKind, invalidCuttingFields, invalidFields, invalidPlotFields, kindOf } from "./layers";
import type { Kind as MachineKind, Material, Tool } from "./protocol";

type Values = Material["values"];

/** The values of a layer that belong to a material, or null while they cannot be used. */
export function valuesOf(layer: LayerView, machine: MachineKind, tools: Tool[]): Values | null {
  if (machine === "hpgl-plotter") {
    const { tool, passes, fill } = layer.plot;
    if (invalidPlotFields(layer.plot).length > 0) return null;
    // The file of the server has no word for nothing: a fill that is not there is left out.
    return { tool, passes, ...(fill === null ? {} : { fill }) };
  }
  if (machine === "grbl-mill") {
    const cutting = layer.mill.cutting ?? cuttingOf(layer.mill.tool, tools);
    if (cutting === null || invalidCuttingFields(cutting).length > 0) return null;
    return { tool: layer.mill.tool, ...cutting };
  }
  const { power_percent, feed, passes } = layer.cut;
  return invalidFields(layer.cut).length > 0 ? null : { power_percent, feed, passes, kind: kindOf(layer.cut) };
}

/** How a tool cuts by the settings of the mill. */
export function cuttingOf(number: number, tools: Tool[]): Cutting | null {
  const tool = tools.find((t) => t.number === number);
  return tool === undefined ? null : { feed: tool.feed, plunge: tool.plunge, rpm: tool.rpm, pass_depth: tool.pass_depth };
}

/** The change of a layer that a material makes, or null when its values are not those of such a layer. What else the layer has stays. */
export function changeBy(values: Values, layer: LayerView, machine: MachineKind): { cut: Cut } | { plot: Plot } | { mill: Mill } | null {
  const v = values as Record<string, never>;
  if (machine === "hpgl-plotter") {
    const plot: Plot = { enabled: layer.plot.enabled, tool: v.tool, passes: v.passes, fill: v.fill ?? null };
    return ["knife", "pen"].includes(plot.tool) && invalidPlotFields(plot).length === 0 ? { plot } : null;
  }
  if (machine === "grbl-mill") {
    const cutting: Cutting = { feed: v.feed, plunge: v.plunge, rpm: v.rpm, pass_depth: v.pass_depth };
    return Number.isInteger(v.tool) && invalidCuttingFields(cutting).length === 0
      ? { mill: { ...layer.mill, tool: v.tool, cutting } }
      : null;
  }
  const type = (v.kind as Kind | undefined)?.type ?? "cut";
  if (!["cut", "fill", "engrave"].includes(type)) return null;
  const kind = { ...defaultKind(type), ...(v.kind as object | undefined) } as Kind;
  const cut: Cut = { enabled: layer.cut.enabled, power_percent: v.power_percent, feed: v.feed, passes: v.passes, kind };
  return invalidFields(cut).length === 0 ? { cut } : null;
}

const same = (a: unknown, b: unknown): boolean =>
  typeof a === "object" && typeof b === "object" && a !== null && b !== null
    ? Object.keys({ ...a, ...b }).every((key) => same((a as Values)[key], (b as Values)[key]))
    : a === b;

/** The place of the material whose values the layer has, or -1. */
export function materialOf(layer: LayerView, machine: MachineKind, tools: Tool[], materials: Material[]): number {
  const values = valuesOf(layer, machine, tools);
  return values === null ? -1 : materials.findIndex((material) => same(material.values, values));
}
