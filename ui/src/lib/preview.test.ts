import { describe, expect, it } from "vitest";
import type { LayerView, ObjectView } from "./document";
import { buildPaths, draw, drawingBounds, fit, pan, place, zoomAt } from "./preview";

const layer = (id: number, enabled: boolean, color = "#1f77b4"): LayerView => ({
  id,
  name: `l${id}`,
  color,
  cut: { enabled, power_percent: 10, feed: 600, passes: 1 },
});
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

describe("place", () => {
  it("applies the matrix as SVG does", () => {
    // Turned by a quarter, then 10 to the right.
    expect(place([0, 1, -1, 0, 10, 0], [2, 3])).toEqual([7, 2]);
    expect(place(identity, [2, 3])).toEqual([2, 3]);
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

/** Records what is done to it. */
class FakePath {
  calls: string[] = [];
  moveTo(x: number, y: number) {
    this.calls.push(`M${x},${y}`);
  }
  lineTo(x: number, y: number) {
    this.calls.push(`L${x},${y}`);
  }
  closePath() {
    this.calls.push("Z");
  }
}

describe("buildPaths", () => {
  it("makes one path for every layer, with a closed path closed and an open one not", () => {
    const paths = buildPaths([layer(1, true), layer(2, false)], [squareObject, lineObject], () => new FakePath()) as FakePath[];

    expect(paths).toHaveLength(2);
    expect(paths[0].calls).toEqual(["M5,5", "L15,5", "L15,15", "L5,15", "Z"]);
    expect(paths[1].calls).toEqual(["M20,2", "L30,4"]);
  });

  it("places every object by its matrix and puts the objects of a layer in the same path", () => {
    const moved: ObjectView = { ...squareObject, id: 12, transform: [2, 0, 0, 2, 100, 0] };

    const [path] = buildPaths([layer(1, true)], [squareObject, moved], () => new FakePath()) as FakePath[];

    expect(path.calls.filter((c) => c.startsWith("M"))).toEqual(["M5,5", "M110,10"]);
  });

  it("leaves a layer with nothing on it empty", () => {
    const [empty] = buildPaths([layer(3, true)], [squareObject], () => new FakePath()) as FakePath[];

    expect(empty.calls).toEqual([]);
  });
});

class FakeContext {
  calls: string[] = [];
  strokeStyle = "";
  lineWidth = 0;
  setTransform(...args: number[]) {
    this.calls.push(`transform ${args.join(",")}`);
  }
  clearRect() {
    this.calls.push("clear");
  }
  stroke(path?: unknown) {
    this.calls.push(path === undefined ? `stroke ${this.strokeStyle}` : `stroke ${this.strokeStyle} path`);
  }
  beginPath() {}
  moveTo() {}
  lineTo() {}
}

describe("draw", () => {
  it("strokes a layer that is switched on in its colour and one that is off in grey", () => {
    const ctx = new FakeContext();
    const layers = [layer(1, true, "#d62728"), layer(2, false)];
    const paths = buildPaths(layers, [squareObject, lineObject], () => new FakePath());

    draw(ctx as never, layers, paths as never, { scale: 2, x: 3, y: 4 }, { width: 100, height: 50, dpr: 1 });

    const strokes = ctx.calls.filter((c) => c.startsWith("stroke") && c.endsWith("path"));
    expect(strokes).toEqual(["stroke #d62728 path", "stroke #b0b0b0 path"]);
    expect(ctx.calls.slice(0, 2)).toEqual(["transform 1,0,0,1,0,0", "clear"]);
    expect(ctx.calls).toContain("transform 2,0,0,2,3,4");
  });

  it("scales the transform by the density of the pixels of the screen", () => {
    const ctx = new FakeContext();

    draw(ctx as never, [], [] as never, { scale: 2, x: 3, y: 4 }, { width: 100, height: 50, dpr: 2 });

    expect(ctx.calls).toContain("transform 4,0,0,4,6,8");
  });
});
