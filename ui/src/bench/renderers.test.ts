import { beforeEach, describe, expect, it } from "vitest";
import { renderers } from "./renderers";
import { makeScene } from "./scene";

/** A canvas context that only counts what it is asked to do. */
class FakeContext {
  strokes = 0;
  moveTos = 0;
  lineTos = 0;
  strokeStyle = "";
  lineWidth = 1;
  setTransform() {}
  clearRect() {}
  beginPath() {}
  moveTo() {
    this.moveTos++;
  }
  lineTo() {
    this.lineTos++;
  }
  stroke() {
    this.strokes++;
  }
}

/** Path2D is not there in node. */
class FakePath2D {
  static moveTos = 0;
  static lineTos = 0;
  moveTo() {
    FakePath2D.moveTos++;
  }
  lineTo() {
    FakePath2D.lineTos++;
  }
}

const scene = makeScene({ paths: 10_000, points: 20, layers: 5, seed: 1 });
const view = { scale: 1, x: 0, y: 0 };
const size = { width: 1000, height: 700, dpr: 1 };

function draw(name: string) {
  const renderer = renderers.find((r) => r.name === name)!;
  const context = new FakeContext();
  renderer.prepare(scene);
  FakePath2D.moveTos = 0;
  FakePath2D.lineTos = 0;
  renderer.draw(context as unknown as CanvasRenderingContext2D, scene, view, size);
  return context;
}

beforeEach(() => {
  (globalThis as { Path2D?: unknown }).Path2D = FakePath2D;
  FakePath2D.moveTos = 0;
  FakePath2D.lineTos = 0;
});

describe("renderers", () => {
  it("naive strokes every path on its own", () => {
    const context = draw("naive");

    expect(context.strokes).toBe(10_000);
    expect(context.moveTos).toBe(10_000);
    expect(context.lineTos).toBe(10_000 * 19);
  });

  it("batched strokes once per layer and still draws every path", () => {
    const context = draw("batched");

    expect(context.strokes).toBe(5);
    expect(context.moveTos).toBe(10_000);
    expect(context.lineTos).toBe(10_000 * 19);
  });

  it("path2d builds its paths once and only strokes them in the frame", () => {
    const renderer = renderers.find((r) => r.name === "path2d")!;
    const context = new FakeContext();
    renderer.prepare(scene);

    expect(FakePath2D.moveTos).toBe(10_000);
    expect(FakePath2D.lineTos).toBe(10_000 * 19);

    renderer.draw(context as unknown as CanvasRenderingContext2D, scene, view, size);

    expect(context.strokes).toBe(5);
    expect(context.moveTos).toBe(0);
    expect(context.lineTos).toBe(0);
  });

  it("keeps the line one pixel wide at every scale", () => {
    const renderer = renderers.find((r) => r.name === "batched")!;
    const context = new FakeContext();
    renderer.prepare(scene);

    renderer.draw(context as unknown as CanvasRenderingContext2D, scene, { scale: 4, x: 0, y: 0 }, size);

    expect(context.lineWidth).toBeCloseTo(1 / 4);
  });
});
