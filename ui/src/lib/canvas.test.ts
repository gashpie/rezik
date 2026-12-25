import { describe, expect, it } from "vitest";
import { baseCache, buildScene, drawObjects, gridStep, rulerTicks } from "./canvas";
import { applyChange, type ObjectView } from "./document";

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

const object = (id: number, layer: number, x: number): ObjectView => ({
  id,
  layer,
  transform: [1, 0, 0, 1, x, 0],
  bounds: [x, 0, x + 1, 1],
  paths: [{ points: [[0, 0], [1, 0]], closed: false }],
});

const state = applyChange(null, {
  reset: true, revision: 1, dirty: false, path: null, can_undo: false, can_redo: false,
  layers: [
    { id: 1, name: "a", color: "#111111", cut: { enabled: true, power_percent: 10, feed: 600, passes: 1 } },
    { id: 2, name: "b", color: "#222222", cut: { enabled: false, power_percent: 10, feed: 600, passes: 1 } },
  ],
  order: [10, 11, 12],
  changed: [object(10, 1, 0), object(11, 1, 5), object(12, 2, 9)],
  removed: [],
  created: [],
});

describe("buildScene", () => {
  it("draws what is not selected grey when only the selected objects are cut", () => {
    const all = buildScene(state, [11], () => new FakePath());
    const only = buildScene(state, [11], () => new FakePath(), "grbl-laser", false, true);
    expect(all.baseColors).toEqual(all.colors);
    expect(only.colors).toEqual(all.colors);
    expect(new Set(only.baseColors)).toEqual(new Set(["#b0b0b0"]));
  });

  it("keeps the selected objects apart from the others, layer by layer", () => {
    const scene = buildScene(state, [11], () => new FakePath());

    const moves = (paths: unknown[]) => (paths as FakePath[]).map((p) => p.calls.filter((c) => c.startsWith("M")));
    expect(moves(scene.base)).toEqual([["M0,0"], ["M9,0"]]);
    expect(moves(scene.selected)).toEqual([["M5,0"], []]);
    expect(scene.colors).toEqual(["#111111", "#b0b0b0"]);
  });

  it("has every object in the base when nothing is selected", () => {
    const scene = buildScene(state, [], () => new FakePath());

    expect((scene.base[0] as FakePath).calls.filter((c) => c.startsWith("M"))).toHaveLength(2);
    expect(scene.selected.every((p) => (p as FakePath).calls.length === 0)).toBe(true);
  });
});

describe("gridStep", () => {
  it("is the step of the grid when its lines are far enough apart, and a multiple of it when they are not", () => {
    expect(gridStep(10, 2)).toBe(10); // 20 px
    expect(gridStep(10, 0.5)).toBe(20); // 5 px would be too dense, 10 px is enough
    expect(gridStep(10, 0.05)).toBe(200);
  });
});

describe("rulerTicks", () => {
  it("are at round numbers of mm, at least 50 px apart, in px of the screen", () => {
    // 2 px per mm, the origin at 100 px, 400 px of ruler: 25 mm steps are 50 px.
    const ticks = rulerTicks(2, 100, 400);

    expect(ticks.map((t) => t.mm)).toEqual([-50, -25, 0, 25, 50, 75, 100, 125, 150]);
    expect(ticks[2]).toEqual({ mm: 0, px: 100 });
    expect(ticks.every((t, i) => i === 0 || t.px - ticks[i - 1].px >= 50)).toBe(true);
  });

  it("takes larger steps when zoomed out", () => {
    const ticks = rulerTicks(0.1, 0, 300);

    expect(ticks[1].mm - ticks[0].mm).toBe(500);
  });
});

describe("drawObjects", () => {
  it("strokes the others as they are and the selected ones with the matrix of the gesture, grey when off", () => {
    const calls: string[] = [];
    const ctx = {
      strokeStyle: "",
      lineWidth: 0,
      stroke(path?: unknown) {
        calls.push(`stroke ${this.strokeStyle} ${(path as FakePath).calls.length}`);
      },
      save: () => calls.push("save"),
      restore: () => calls.push("restore"),
      transform: (...m: number[]) => calls.push(`transform ${m.join(",")}`),
    };
    const scene = buildScene(state, [11], () => new FakePath());

    drawObjects(ctx, scene, [1, 0, 0, 1, 5, 0], 2);

    expect(calls).toEqual([
      "stroke #111111 2",
      "stroke #b0b0b0 2",
      "save",
      "transform 1,0,0,1,5,0",
      "stroke #111111 2",
      "stroke #b0b0b0 0",
      "restore",
    ]);
  });
});

describe("an image", () => {
  const picture: ObjectView = {
    id: 20,
    layer: 1,
    transform: [2, 0, 0, 2, 10, 0],
    bounds: [10, 0, 14, 2],
    paths: [],
    image: { width: 20, height: 10, width_mm: 2, height_mm: 1 },
  };
  const withImage = applyChange(state, {
    reset: false, revision: 2, dirty: true, path: null, can_undo: true, can_redo: false,
    layers: state.layers, order: [20, 10, 11, 12], changed: [picture], removed: [], created: [20],
  });

  it("is in the scene with its frame, which is drawn like a curve of its layer", () => {
    const scene = buildScene(withImage, [], () => new FakePath());

    expect(scene.images).toEqual([{ id: 20, transform: picture.transform, width_mm: 2, height_mm: 1, selected: false }]);
    // The corners of 2 by 1 mm, twice as large and 10 mm to the right.
    expect((scene.base[0] as FakePath).calls.slice(0, 5)).toEqual(["M10,0", "L14,0", "L14,2", "L10,2", "Z"]);
    expect(buildScene(withImage, [20], () => new FakePath()).images[0].selected).toBe(true);
  });

  it("is drawn under the curves, a selected one with the matrix of the gesture, and one not loaded yet is left out", () => {
    const calls: string[] = [];
    const ctx = {
      strokeStyle: "",
      lineWidth: 0,
      imageSmoothingEnabled: true,
      stroke: () => calls.push("stroke"),
      save: () => calls.push("save"),
      restore: () => calls.push("restore"),
      transform: (...m: number[]) => calls.push(`transform ${m.join(",")}`),
      drawImage: (image: unknown, ...at: number[]) => calls.push(`image ${String(image)} ${at.join(",")}`),
    };
    const live = [1, 0, 0, 1, 5, 0] as [number, number, number, number, number, number];

    drawObjects(ctx, buildScene(withImage, [], () => new FakePath()), live, 2, new Map([[20, "bitmap" as unknown as CanvasImageSource]]));
    expect(calls.slice(0, 5)).toEqual(["save", "transform 2,0,0,2,10,0", "image bitmap 0,0,2,1", "restore", "stroke"]);

    calls.length = 0;
    drawObjects(ctx, buildScene(withImage, [20], () => new FakePath()), live, 2, new Map([[20, "bitmap" as unknown as CanvasImageSource]]));
    expect(calls.slice(0, 5)).toEqual(["save", "transform 1,0,0,1,5,0", "transform 2,0,0,2,10,0", "image bitmap 0,0,2,1", "restore"]);

    calls.length = 0;
    drawObjects(ctx, buildScene(withImage, [], () => new FakePath()), live, 2, new Map());
    expect(calls.some((c) => c.startsWith("image"))).toBe(false);
  });
});

describe("baseCache", () => {
  it("strokes the others once and again only when the scene or the view changes", () => {
    let strokes = 0;
    const blits: unknown[] = [];
    const inner = { setTransform: () => {} };
    const surface = { width: 0, height: 0, getContext: () => inner };
    let m = { a: 2, d: 2, e: 0, f: 0 };
    const ctx = {
      canvas: { width: 300, height: 200 },
      getTransform: () => m,
      setTransform: () => {},
      save: () => {},
      restore: () => {},
      drawImage: (image: unknown) => blits.push(image),
    } as unknown as CanvasRenderingContext2D;
    const base = baseCache(() => surface);
    const scene = buildScene(state, [11], () => new FakePath());
    const stroke = () => strokes++;

    base(ctx, scene)(stroke);
    base(ctx, scene)(stroke);
    expect(strokes).toBe(1);
    expect([surface.width, surface.height]).toEqual([300, 200]);
    expect(blits).toEqual([surface, surface]);

    m = { a: 2, d: 2, e: 5, f: 0 };
    base(ctx, scene)(stroke);
    expect(strokes).toBe(2);

    base(ctx, buildScene(state, [], () => new FakePath()))(stroke);
    expect(strokes).toBe(3);
  });
});

it("a layer has its colour on the machine that it is on for, and is grey on the others", () => {
  const plot = { enabled: true, tool: "knife", passes: 1, fill: null } as const;
  const both = { ...state, layers: state.layers.map((layer) => ({ ...layer, plot })) };
  const path = () => new FakePath();
  expect(buildScene(both, [], path).colors).toEqual(["#111111", "#b0b0b0"]);
  expect(buildScene(both, [], path, "hpgl-plotter").colors).toEqual(["#111111", "#222222"]);
});
