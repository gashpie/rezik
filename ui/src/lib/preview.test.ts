import { describe, expect, it } from "vitest";
import type { ObjectView } from "./document";
import { drawingBounds, fit, headAt, headStart, pan, zoomAt } from "./preview";
import type { Snapshot } from "./protocol";
import { DEFAULT_MACHINE } from "./settings";

const identity: ObjectView["transform"] = [1, 0, 0, 1, 0, 0];
const squareObject: ObjectView = {
  id: 10,
  layer: 1,
  transform: identity,
  bounds: [5, 5, 15, 15],
  paths: [{ points: [[5, 5], [15, 5], [15, 15], [5, 15]], closed: true }],
};
const lineObject: ObjectView = {
  id: 11,
  layer: 2,
  transform: identity,
  bounds: [20, 2, 30, 4],
  paths: [{ points: [[20, 2], [30, 4]], closed: false }],
};

describe("drawingBounds", () => {
  it("covers every object after its matrix and the origin, where the head is, so that the mark is in the picture", () => {
    expect(drawingBounds([squareObject])).toEqual({ minX: 0, minY: 0, maxX: 15, maxY: 15 });
    expect(drawingBounds([squareObject, lineObject])).toEqual({ minX: 0, minY: 0, maxX: 30, maxY: 15 });
  });

  it("is only the origin for a drawing with no object, and skips an object with no curve", () => {
    expect(drawingBounds([])).toEqual({ minX: 0, minY: 0, maxX: 0, maxY: 0 });
    expect(drawingBounds([{ ...lineObject, bounds: null }])).toEqual({ minX: 0, minY: 0, maxX: 0, maxY: 0 });
  });
});


describe("fit", () => {
  it("puts the whole drawing in the window with a margin and centres it", () => {
    const view = fit({ minX: 0, minY: 0, maxX: 20, maxY: 10 }, { width: 240, height: 120 }, 10);

    // 220 px for 20 mm would be 11 px/mm, but the height has 100 px for 10 mm: 10 px/mm.
    expect(view.scale).toBeCloseTo(10);
    expect(view.x).toBeCloseTo((240 - 200) / 2);
    expect(view.y).toBeCloseTo((120 - 100) / 2);
  });

  it("copes with a drawing of no size", () => {
    const view = fit({ minX: 0, minY: 0, maxX: 0, maxY: 0 }, { width: 100, height: 100 }, 10);

    expect(Number.isFinite(view.scale) && view.scale > 0).toBe(true);
  });
});

describe("zoomAt and pan", () => {
  it("keeps the point under the cursor where it is", () => {
    const view = { scale: 2, x: 30, y: 40 };
    const world = { x: (100 - view.x) / view.scale, y: (80 - view.y) / view.scale };

    const zoomed = zoomAt(view, 1.5, 100, 80);

    expect(zoomed.scale).toBeCloseTo(3);
    expect(world.x * zoomed.scale + zoomed.x).toBeCloseTo(100);
    expect(world.y * zoomed.scale + zoomed.y).toBeCloseTo(80);
  });

  it("does not zoom without limit", () => {
    expect(zoomAt({ scale: 1, x: 0, y: 0 }, 1e9, 0, 0).scale).toBeLessThanOrEqual(1000);
    expect(zoomAt({ scale: 1, x: 0, y: 0 }, 1e-9, 0, 0).scale).toBeGreaterThanOrEqual(0.01);
  });

  it("moves the view by the drag", () => {
    expect(pan({ scale: 2, x: 5, y: 6 }, 10, -4)).toEqual({ scale: 2, x: 15, y: 2 });
  });
});





it("a plotter starts at the edge of a job that reaches past its corner, the others at the origin", () => {
  const right = { right: true, bottom: true };
  // An import lies to the right of the origin, a layout for this corner to the left of it.
  expect(headStart({ minX: 0, minY: -50, maxX: 80, maxY: 0 }, right, true)).toEqual([80, 0]);
  expect(headStart({ minX: -200, minY: -50, maxX: 0, maxY: 0 }, right, true)).toEqual([0, 0]);
  expect(headStart({ minX: 0, minY: -50, maxX: 80, maxY: 0 }, { right: false, bottom: true }, false)).toEqual([0, 0]);
});

describe("the head on the drawing", () => {
  const snapshot = (patch: Partial<Snapshot>, settings: Partial<Snapshot["settings"]> = {}): Snapshot => ({
    connection: { type: "Connected", port: "fake", version: null }, job: { type: "None" }, origin_set: true, z_set: false, alarm: null, feed_percent: 100, power_percent: 100, time: null, broken: null, laid: null,
    homing_allowed: false, ...DEFAULT_MACHINE, status: { state: "Run", position: [50, 60, 0], work_position: [10, -20, 0], probe: false },
    ...patch, settings: { ...DEFAULT_MACHINE.settings, ...settings },
  });

  it("is where the machine says from the origin, turned back from its axes", () => {
    expect(headAt(snapshot({}), [0, 0])).toEqual([10, -20]);
    // y of the drawing goes down and y of the machine up, and the machine goes twice as far in x.
    expect(headAt(snapshot({}, { invert_y: true, scale_x: 2 }), [0, 0])).toEqual([5, 20]);
    // x of the machine is y of the drawing, the other way round.
    expect(headAt(snapshot({}, { swap_xy: true, invert_x: true }), [0, 0])).toEqual([-20, -10]);
  });

  it("is not known without an origin or a connection", () => {
    expect(headAt(snapshot({ origin_set: false }), [0, 0])).toBeNull();
    expect(headAt(snapshot({ connection: { type: "Disconnected" } }), [0, 0])).toBeNull();
  });

  it("of a plotter counts from the corner where it starts", () => {
    const abilities = { jog: false, origin: false, unlock: false, z: false, feed: false, power: false };
    expect(headAt(snapshot({ abilities, origin_set: false }, { invert_x: true }), [100, 0])).toEqual([50, 60]);
  });
});
