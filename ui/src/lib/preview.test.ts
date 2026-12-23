import { describe, expect, it } from "vitest";
import type { ObjectView } from "./document";
import { drawingBounds, fit, pan, zoomAt, headStart } from "./preview";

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
