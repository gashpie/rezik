import { describe, expect, it } from "vitest";
import { applyChange, isCancelled, objectsInOrder, type Change, type ObjectView } from "./document";

const object = (id: number, layer = 1, x = 0): ObjectView => ({
  id,
  layer,
  transform: [1, 0, 0, 1, x, 0],
  bounds: [x, 0, x + 10, 10],
  paths: [{ points: [[0, 0], [10, 0], [10, 10]], closed: true }],
});

const change = (patch: Partial<Change>): Change => ({
  reset: false,
  revision: 1,
  dirty: true,
  path: null,
  can_undo: true,
  can_redo: false,
  layers: [{ id: 1, name: "cut", color: "#1f77b4", cut: { enabled: false, power_percent: 10, feed: 600, passes: 1 } }],
  order: [],
  changed: [],
  removed: [],
  created: [],
  ...patch,
});

describe("applyChange", () => {
  it("takes everything from a reset", () => {
    const state = applyChange(null, change({ reset: true, order: [2, 3], changed: [object(2), object(3)] }));

    expect(objectsInOrder(state).map((o) => o.id)).toEqual([2, 3]);
    expect(state.layers[0].name).toBe("cut");
    expect(state.revision).toBe(1);
  });

  it("replaces the objects that changed, drops the removed ones and keeps the rest", () => {
    const start = applyChange(null, change({ reset: true, order: [2, 3, 4], changed: [object(2), object(3), object(4)] }));

    const next = applyChange(start, change({ revision: 2, order: [4, 2], changed: [object(2, 1, 50)], removed: [3] }));

    expect(objectsInOrder(next).map((o) => o.id)).toEqual([4, 2]);
    expect(next.objects.get(2)!.transform[4]).toBe(50);
    expect(next.objects.get(4)).toBe(start.objects.get(4));
    expect(next.revision).toBe(2);
  });

  it("forgets everything that was there when a reset comes", () => {
    const start = applyChange(null, change({ reset: true, order: [2], changed: [object(2)] }));

    const fresh = applyChange(start, change({ reset: true, order: [], layers: [] }));

    expect(fresh.objects.size).toBe(0);
    expect(fresh.layers).toEqual([]);
  });

  it("does not change the state it was given", () => {
    const start = applyChange(null, change({ reset: true, order: [2], changed: [object(2)] }));

    applyChange(start, change({ order: [], removed: [2] }));

    expect(start.objects.has(2)).toBe(true);
  });

  it("takes the flags of the history and of saving", () => {
    const state = applyChange(null, change({ reset: true, dirty: false, path: "/tmp/a.vojeto", can_undo: false, can_redo: true }));

    expect([state.dirty, state.path, state.canUndo, state.canRedo]).toEqual([false, "/tmp/a.vojeto", false, true]);
  });
});

describe("isCancelled", () => {
  it("tells a cancelled dialog from a change", () => {
    expect(isCancelled({ cancelled: true })).toBe(true);
    expect(isCancelled(change({}))).toBe(false);
  });
});
