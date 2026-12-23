import { describe, expect, it } from "vitest";
import type { DocumentState, LayerView, Mill, ObjectView } from "./document";
import { allTabs, canHaveTabs, onOutline, tabAt } from "./tabs";

const square = (id: number, layer: number, x: number, tabs: [number, number][] | null = null): ObjectView => ({
  id, layer, transform: [1, 0, 0, 1, x, 0], bounds: [x, 0, x + 10, 10], paths: [{ points: [[0, 0], [10, 0], [10, 10], [0, 10]], closed: true }], tabs,
});
const layer = (id: number, mill: Partial<Mill>) => ({ id, mill: { enabled: true, operation: "outside", ...mill } }) as LayerView;
const state = (layers: LayerView[], objects: ObjectView[]) =>
  ({ layers, objects: new Map(objects.map((o) => [o.id, o])), order: objects.map((o) => o.id) }) as unknown as DocumentState;

describe("the tabs on the drawing", () => {
  it("are for closed shapes on layers that the mill cuts along an outline", () => {
    const line: ObjectView = { ...square(5, 1, 0), paths: [{ points: [[0, 0], [10, 0]], closed: false }] };
    const drawn = state(
      [layer(1, {}), layer(2, { operation: "pocket" }), layer(3, { enabled: false })],
      [square(1, 1, 0), square(2, 2, 0), square(3, 3, 0), line],
    );
    expect(canHaveTabs(drawn, "grbl-mill").map((o) => o.id)).toEqual([1]);
  });

  it("are for closed shapes on layers that the laser cuts, and never for a plotter", () => {
    const cut = (id: number, patch: object) => ({ ...layer(id, {}), cut: { enabled: true, ...patch } }) as LayerView;
    const drawn = state(
      [cut(1, {}), cut(2, { kind: { type: "fill", gap: 1, angle: 0 } }), cut(3, { enabled: false })],
      [square(1, 1, 0), square(2, 2, 0), square(3, 3, 0)],
    );
    expect(canHaveTabs(drawn, "grbl-laser").map((o) => o.id)).toEqual([1]);
    expect(canHaveTabs(drawn, "hpgl-plotter")).toEqual([]);
  });

  it("are those by hand, moved with their object, and the automatic ones of the others", () => {
    const drawn = state([layer(1, {})], [square(1, 1, 100, [[5, 0]]), square(2, 1, 200), square(3, 1, 300, [])]);
    const automatic = [1, 2, 3].map((object) => ({ object, at: [7, 7] as [number, number] }));
    expect(allTabs(drawn, "grbl-mill", automatic)).toEqual([{ object: 1, at: [105, 0] }, { object: 2, at: [7, 7] }]);
  });

  it("are found near the mouse, the nearest first", () => {
    const tabs = [{ object: 1, at: [0, 0] as [number, number] }, { object: 1, at: [3, 0] as [number, number] }];
    expect(tabAt(tabs, [2, 0], 5)).toBe(tabs[1]);
    expect(tabAt(tabs, [20, 0], 5)).toBeNull();
  });

  it("go on the nearest outline, over the last side too", () => {
    const objects = [square(1, 1, 0), square(2, 1, 100)];
    expect(onOutline(objects, [104, -1], 2)).toEqual({ object: 2, at: [104, 0] });
    expect(onOutline(objects, [1, 6], 2)).toEqual({ object: 1, at: [0, 6] });
    expect(onOutline(objects, [50, 5], 2)).toBeNull();
    expect(onOutline(objects, [50, 5])).toEqual({ object: 1, at: [10, 5] });
  });
});
