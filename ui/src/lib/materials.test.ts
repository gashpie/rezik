import { expect, it } from "vitest";
import type { LayerView, Mill } from "./document";
import { invalidMillFields } from "./layers";
import {
  follow, fromMaterialForm, invalidMaterial, kept, nearestThickness, newRow, thicknessesOf, toMaterialForm, valuesFor, withValues,
} from "./materials";
import type { Material, Tool } from "./protocol";

const tools: Tool[] = [{ number: 2, name: "Flat", shape: "flat", diameter: 3, angle: 0, feed: 600, plunge: 200, rpm: 10000, pass_depth: 1 }];
const own = { feed: 300, plunge: 90, rpm: 8000, pass_depth: 0.5 };
const layer = (patch: Partial<LayerView> = {}): LayerView => ({
  id: 1, name: "outline", color: "#000000",
  cut: { enabled: true, power_percent: 80, feed: 300, passes: 2, kind: { type: "fill", gap: 0.2, angle: 45 } },
  plot: { enabled: false, tool: "pen", passes: 1, fill: null },
  mill: { enabled: true, operation: "pocket", tool: 2, cutting: null, depth: 1.5, tabs: { count: 2, width: 4, height: 1 } },
  ...patch,
});
const board: Material = {
  name: "Board", note: "",
  rows: [
    { operation: "cut", thickness: 3, power_percent: 80, feed: 300, passes: 2 },
    { operation: "cut", thickness: 6, power_percent: 100, feed: 200, passes: 3 },
    { operation: "fill", power_percent: 25, feed: 3000, passes: 1, gap: 0.2 },
    { operation: "engrave", power_percent: 30, feed: "fast", passes: 1, lines_per_mm: 8 },
  ],
};

it("a cut has values for its thickness, and a row without one is for all the others", () => {
  const power = (material: Material, key: string, thickness: number) => valuesFor(material, "grbl-laser", key, thickness)?.power_percent;
  expect([power(board, "cut", 3), power(board, "cut", 6), power(board, "cut", 4), power(board, "fill", 4)]).toEqual([80, 100, undefined, 25]);
  const any = { ...board, rows: [...board.rows, { operation: "cut", power_percent: 50, feed: 1, passes: 1 }] };
  expect([power(any, "cut", 3), power(any, "cut", 4)]).toEqual([80, 50]);
  expect(thicknessesOf(board, "grbl-laser")).toEqual([3, 6]);
  expect(nearestThickness(board, "grbl-laser", "cut", 5)).toBe(6);
  expect(nearestThickness(board, "grbl-laser", "fill", 5)).toBeUndefined();
});

it("values that cannot be used are as if they were not there", () => {
  expect(valuesFor(board, "grbl-laser", "engrave", 3)).toBeNull();
  const wrong = (row: object) => valuesFor({ ...board, rows: [{ operation: "cut", power_percent: 80, feed: 300, passes: 1, ...row }] }, "grbl-laser", "cut", 3);
  expect(wrong({})).not.toBeNull();
  for (const row of [{ power_percent: 101 }, { feed: 0 }, { passes: 1.5 }, { passes: undefined }]) expect(wrong(row), JSON.stringify(row)).toBeNull();
});

it("the width of the beam belongs to a cut, and a material from before it has 0", () => {
  const cut = layer({ cut: { enabled: true, power_percent: 80, feed: 300, passes: 2, inside: true } });
  const stock = { material: "Board", thickness: 3 };
  expect(follow([cut], "grbl-laser", stock, board)).toEqual([]);
  const wide = { ...board, rows: [{ ...board.rows[0], kerf: 0.2 }] };
  expect(follow([cut], "grbl-laser", stock, wide)[0].cut).toMatchObject({ kerf: 0.2, inside: true });
  expect(valuesFor({ ...board, rows: [{ ...board.rows[0], kerf: -0.1 }] }, "grbl-laser", "cut", 3)).toBeNull();
  expect(valuesFor(wide, "grbl-laser", "cut", 3)?.kerf).toBe(0.2);
});

it("a layer takes the values and keeps what is its own business", () => {
  const taken = withValues(layer(), "grbl-laser", { power_percent: 25, feed: 3000, passes: 1, gap: 0.3 }, false);
  expect(taken.cut).toEqual({ enabled: true, power_percent: 25, feed: 3000, passes: 1, kind: { type: "fill", gap: 0.3, angle: 45 }, own: false });
  expect(withValues(layer(), "grbl-mill", own, true).mill).toEqual({ ...layer().mill, cutting: own, own: true });
  // None are the cautious ones of a new layer, and those of the tool for a mill.
  expect(withValues(layer(), "grbl-laser", null, false).cut).toMatchObject({ power_percent: 10, passes: 1 });
  expect(withValues(layer({ mill: { ...layer().mill, cutting: own } }), "grbl-mill", null, false).mill.cutting).toBeNull();
});

it("only the layers that follow the material change with it, and the depth of a cut through it always", () => {
  const wood: Material = { name: "Wood", note: "", rows: [{ tool: 2, ...own }] };
  const stock = { material: "Wood", thickness: 6 };
  const mill = (patch: Partial<Mill>) => layer({ mill: { ...layer().mill, ...patch } });
  const patches = follow([mill({}), mill({ own: true, through: true }), mill({ cutting: own, own: false }), mill({ tool: 7, cutting: own })], "grbl-mill", stock, wood);
  expect(patches.map((patch) => patch.mill)).toEqual([
    { ...layer().mill, cutting: own, own: false },
    { ...layer().mill, own: true, through: true, depth: 6 },
    // The material has nothing for this tool.
    { ...layer().mill, tool: 7, cutting: null, own: false },
  ]);
});

it("saved values take the place of the row for the same, and only of that", () => {
  const cut = layer({ cut: { enabled: true, power_percent: 85, feed: 250, passes: 2, kerf: 0.15 } });
  const [next] = kept([board], "Board", cut, "grbl-laser", 3);
  expect(next.rows).toHaveLength(4);
  expect(valuesFor(next, "grbl-laser", "cut", 3)).toEqual({ power_percent: 85, feed: 250, passes: 2, kerf: 0.15 });
  expect(valuesFor(next, "grbl-laser", "cut", 6)?.power_percent).toBe(100);
});

it("the editor gives back the material that it was given, and refuses what is there twice or is no value", () => {
  const good = { ...board, rows: board.rows.slice(0, 3) };
  const form = toMaterialForm(good, "grbl-laser");
  expect(fromMaterialForm(form, "grbl-laser")).toEqual({ ...good, rows: good.rows.map((row) => (row.operation === "cut" ? { ...row, kerf: 0 } : row)) });
  expect(invalidMaterial(form, [form], "grbl-laser")).toEqual([]);

  form.rows[1].thickness = "3,0";
  form.rows[2].values.gap = "x";
  const bad = invalidMaterial(form, [form, { ...form }], "grbl-laser");
  expect(bad).toEqual(["name", "0-key", "1-key", "2-gap"]);

  const wood: Material = { name: "Wood", note: "", thicknesses: [4, 6.5], rows: [{ tool: 2, ...own }] };
  const mill = toMaterialForm(wood, "grbl-mill");
  expect(fromMaterialForm(mill, "grbl-mill")).toEqual(wood);
  expect(invalidMaterial({ ...mill, thicknesses: "4; -1" }, [mill], "grbl-mill")).toContain("thicknesses");
});

it("a new row is for what has none yet", () => {
  const { rows } = toMaterialForm(board, "grbl-laser");
  expect(newRow(rows.slice(0, 2), "grbl-laser", [])).toMatchObject({ key: "fill", values: { gap: "0.1" } });
  expect(newRow(rows, "grbl-laser", [])).toMatchObject({ key: "cut", thickness: "" });
  expect(newRow([], "grbl-mill", tools)).toMatchObject({ key: "2", values: { feed: "600", rpm: "10000" } });
});

it("own cutting values of a layer are checked", () => {
  const mill: Mill = { ...layer().mill, cutting: { feed: 0, plunge: 90, rpm: 1.5, pass_depth: NaN } };
  expect(invalidMillFields(mill, tools)).toEqual(["feed", "pass_depth", "rpm"]);
  expect(invalidMillFields({ ...mill, cutting: own }, tools)).toEqual([]);
});
