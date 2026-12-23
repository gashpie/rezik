import { expect, it } from "vitest";
import type { DocumentState, LayerView, Mill } from "./document";
import { DEFAULT_NESTING, invalidNesting, keptNesting, leastGap, materialBox } from "./nest";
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

it("a plotter lays out as short as possible at first, and the others on the smallest area", () => {
  expect(keptNesting("hpgl-plotter").goal).toBe("length");
  expect(keptNesting("grbl-laser").goal).toBe("area");
});

it("the material lies with its corner where the head starts", () => {
  const sheet = nesting({ width: 200, length: 500 });
  const left = { right: false, bottom: true };
  expect(materialBox(sheet, "x", left, [0, 0])).toEqual([0, -200, 500, 0]);
  expect(materialBox(sheet, "y", left, [0, 0])).toEqual([0, -500, 200, 0]);
  expect(materialBox(sheet, "y", { right: true, bottom: true }, [80, 0])).toEqual([-120, -500, 80, 0]);
  expect(materialBox(sheet, "y", { right: true, bottom: false }, [0, 0])).toEqual([-200, 0, 0, 500]);
  expect(materialBox(nesting(), "x", left, [0, 0])[2]).toBeGreaterThan(10_000);
});
