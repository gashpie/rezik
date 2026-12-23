import { expect, it } from "vitest";
import type { LayerView, Mill } from "./document";
import { invalidMillFields } from "./layers";
import { changeBy, materialOf, valuesOf } from "./materials";
import type { Tool } from "./protocol";

const tools: Tool[] = [{ number: 2, name: "Flat", shape: "flat", diameter: 3, angle: 0, feed: 600, plunge: 200, rpm: 10000, pass_depth: 1 }];
const own = { feed: 300, plunge: 90, rpm: 8000, pass_depth: 0.5 };
const layer = (patch: Partial<LayerView> = {}): LayerView => ({
  id: 1, name: "outline", color: "#000000",
  cut: { enabled: true, power_percent: 80, feed: 300, passes: 2, kind: { type: "fill", gap: 0.2, angle: 45 } },
  plot: { enabled: false, tool: "pen", passes: 1, fill: null },
  mill: { enabled: true, operation: "pocket", tool: 2, cutting: null, depth: 1.5, tabs: { count: 2, width: 4, height: 1 } },
  ...patch,
});
const blank = layer({
  cut: { enabled: false, power_percent: 10, feed: 600, passes: 1 },
  plot: { enabled: true, tool: "knife", passes: 3, fill: { gap: 1, angle: 0 } },
  mill: { ...layer().mill, enabled: false, operation: "drill", tool: 7, depth: 9 },
});

it("the values of a layer come back into another one, which stays on or off", () => {
  const laser = valuesOf(layer(), "grbl-laser", [])!;
  expect(laser).toEqual({ power_percent: 80, feed: 300, passes: 2, kind: { type: "fill", gap: 0.2, angle: 45 } });
  expect(changeBy(laser, blank, "grbl-laser")).toEqual({ cut: { ...layer().cut, enabled: false } });

  const plotter = valuesOf(layer(), "hpgl-plotter", [])!;
  // The file of the server cannot hold a null.
  expect(plotter).toEqual({ tool: "pen", passes: 1 });
  expect(changeBy(plotter, blank, "hpgl-plotter")).toEqual({ plot: { enabled: true, tool: "pen", passes: 1, fill: null } });
});

it("for a mill the tool and how it cuts are kept, and the depth and the operation stay with the layer", () => {
  const byTool = valuesOf(layer(), "grbl-mill", tools)!;
  expect(byTool).toEqual({ tool: 2, feed: 600, plunge: 200, rpm: 10000, pass_depth: 1 });
  const byLayer = valuesOf(layer({ mill: { ...layer().mill, cutting: own } }), "grbl-mill", tools)!;
  expect(byLayer).toEqual({ tool: 2, ...own });
  expect(changeBy(byLayer, blank, "grbl-mill")).toEqual({ mill: { ...blank.mill, tool: 2, cutting: own } });
});

it("a layer that cannot be used gives no material", () => {
  expect(valuesOf(layer({ cut: { ...layer().cut, feed: NaN } }), "grbl-laser", [])).toBeNull();
  expect(valuesOf(layer(), "grbl-mill", [])).toBeNull();
});

it("values that are not those of such a layer change nothing", () => {
  const laser = { power_percent: 80, feed: 300, passes: 1 };
  expect(changeBy(laser, blank, "grbl-laser")).toMatchObject({ cut: { kind: { type: "cut" } } });
  for (const wrong of [{}, { ...laser, power_percent: 101 }, { ...laser, feed: "fast" }, { ...laser, kind: { type: "melt" } }]) {
    expect(changeBy(wrong, blank, "grbl-laser"), JSON.stringify(wrong)).toBeNull();
  }
  expect(changeBy({ tool: "brush", passes: 1 }, blank, "hpgl-plotter")).toBeNull();
  expect(changeBy({ tool: 1, feed: 1, plunge: 1, rpm: 0.5, pass_depth: 1 }, blank, "grbl-mill")).toBeNull();
});

it("own cutting values of a layer are checked", () => {
  const mill: Mill = { ...layer().mill, cutting: { feed: 0, plunge: 90, rpm: 1.5, pass_depth: NaN } };
  expect(invalidMillFields(mill, tools)).toEqual(["feed", "pass_depth", "rpm"]);
  expect(invalidMillFields({ ...mill, cutting: own }, tools)).toEqual([]);
});

it("knows the material that a layer is set for, whatever the order of its values", () => {
  const { kind, ...rest } = valuesOf(layer(), "grbl-laser", [])!;
  const materials = [{ name: "a", note: "", values: { ...rest, passes: 9, kind } }, { name: "b", note: "", values: { kind: { angle: 45, gap: 0.2, type: "fill" }, ...rest } }];
  expect(materialOf(layer(), "grbl-laser", [], materials)).toBe(1);
  expect(materialOf(blank, "grbl-laser", [], materials)).toBe(-1);
});
