import { expect, it } from "vitest";
import type { DocumentState, LayerView, Mill } from "./document";
import { DEFAULT_NESTING, invalidNesting, leastGap, materialBox } from "./nest";
import type { Tool } from "./protocol";

const nesting = (patch = {}) => ({ ...DEFAULT_NESTING, ...patch });

it("says which fields cannot be used", () => {
  expect(invalidNesting(nesting())).toEqual([]);
  expect(invalidNesting(nesting({ width: NaN }))).toEqual(["width"]);
  expect(invalidNesting(nesting({ length: 0 }))).toEqual(["length", "edge"]);
  // The free edge leaves nothing of the material.
  expect(invalidNesting(nesting({ edge: 150 }))).toEqual(["edge"]);
  expect(invalidNesting(nesting({ length: 10 }))).toEqual(["edge"]);
  expect(invalidNesting(nesting({ gap: -1, pieces: 1.5, seconds: 0 }))).toEqual(["gap", "pieces", "seconds"]);
  expect(invalidNesting(nesting({ gap: 2 }), 3)).toEqual(["gap"]);
  expect(invalidNesting(nesting({ gap: 3 }), 3)).toEqual([]);
});

it("the gap for a mill is at least its widest tool that cuts around parts", () => {
  const tool = (number: number, diameter: number) => ({ number, diameter }) as Tool;
  const layer = (mill: Partial<Mill>) => ({ mill: { enabled: true, operation: "outside", tool: 1, ...mill } }) as LayerView;
  const state = (...layers: LayerView[]) => ({ layers }) as DocumentState;
  const tools = [tool(1, 3.175), tool(2, 6), tool(3, 20)];

  const layers = state(layer({}), layer({ tool: 2, operation: "on" }), layer({ tool: 3, operation: "pocket" }), layer({ tool: 3, enabled: false }));
  expect(leastGap(layers, "grbl-mill", tools)).toBe(6);
  expect(leastGap(layers, "grbl-laser", tools)).toBe(0);
  expect(leastGap(state(layer({ tool: 9 })), "grbl-mill", tools)).toBe(0);
  expect(leastGap(null, "grbl-mill", tools)).toBe(0);
});

it("the material lies to the right of the origin and above it", () => {
  expect(materialBox(nesting({ width: 200, length: 500 }), "x")).toEqual([0, -200, 500, 0]);
  expect(materialBox(nesting({ width: 200, length: 500 }), "y")).toEqual([0, -500, 200, 0]);
  expect(materialBox(nesting(), "x")[2]).toBeGreaterThan(10_000);
});
