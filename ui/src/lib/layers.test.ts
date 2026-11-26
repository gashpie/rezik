import { describe, expect, it } from "vitest";
import { applyChange, type Cut, type LayerView, type ObjectView } from "./document";
import { cutIsPossible, invalidFields } from "./layers";

const cut = (patch: Partial<Cut> = {}): Cut => ({ enabled: true, power_percent: 10, feed: 600, passes: 1, ...patch });

describe("invalidFields", () => {
  it("accepts the limits of power, a positive feed and a whole number of passes", () => {
    expect(invalidFields(cut({ power_percent: 0 }))).toEqual([]);
    expect(invalidFields(cut({ power_percent: 100, feed: 0.1, passes: 5 }))).toEqual([]);
  });

  it("names every field that is out of range or not a number", () => {
    expect(invalidFields(cut({ power_percent: 100.5 }))).toEqual(["power_percent"]);
    expect(invalidFields(cut({ power_percent: -1 }))).toEqual(["power_percent"]);
    expect(invalidFields(cut({ feed: 0 }))).toEqual(["feed"]);
    expect(invalidFields(cut({ passes: 0 }))).toEqual(["passes"]);
    expect(invalidFields(cut({ passes: 1.5 }))).toEqual(["passes"]);
    expect(invalidFields(cut({ power_percent: NaN, feed: Infinity, passes: NaN }))).toEqual(["power_percent", "feed", "passes"]);
  });
});

function state(layers: LayerView[], objects: { layer: number }[]) {
  const views: ObjectView[] = objects.map((o, k) => ({
    id: 100 + k,
    layer: o.layer,
    transform: [1, 0, 0, 1, 0, 0],
    bounds: [0, 0, 1, 1],
    paths: [],
  }));
  return applyChange(null, {
    reset: true, revision: 1, dirty: false, path: null, can_undo: false, can_redo: false,
    layers, order: views.map((v) => v.id), changed: views, removed: [], created: [],
  });
}

const layer = (id: number, c: Cut): LayerView => ({ id, name: `l${id}`, color: "#000000", cut: c });

describe("cutIsPossible", () => {
  it("needs a layer that is switched on and has something on it, and every such layer valid", () => {
    expect(cutIsPossible(null)).toBe(false);
    expect(cutIsPossible(state([layer(1, cut({ enabled: false }))], [{ layer: 1 }]))).toBe(false);
    expect(cutIsPossible(state([layer(1, cut())], [{ layer: 1 }]))).toBe(true);
    expect(cutIsPossible(state([layer(1, cut())], []))).toBe(false);
    expect(cutIsPossible(state([layer(1, cut()), layer(2, cut({ passes: 0 }))], [{ layer: 1 }, { layer: 2 }]))).toBe(false);
  });

  it("does not mind a layer that is off or empty, even with nonsense in it", () => {
    const off = layer(2, cut({ enabled: false, passes: 0 }));
    const empty = layer(3, cut({ feed: -1 }));

    expect(cutIsPossible(state([layer(1, cut()), off, empty], [{ layer: 1 }, { layer: 2 }]))).toBe(true);
  });
});
