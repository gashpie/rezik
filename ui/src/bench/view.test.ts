import { describe, expect, it } from "vitest";
import { makeScene } from "./scene";
import { type Phase, scriptedView } from "./view";

const scene = makeScene({ paths: 1, points: 2, layers: 1, seed: 1 });
const viewport = { width: 1000, height: 700 };
const phases: Phase[] = ["pan", "zoom", "panzoom"];

/** The point of the scene in the middle of the viewport. */
function center(view: { scale: number; x: number; y: number }) {
  return {
    x: (viewport.width / 2 - view.x) / view.scale,
    y: (viewport.height / 2 - view.y) / view.scale,
  };
}

describe("scriptedView", () => {
  it("is the same at the same time", () => {
    for (const phase of phases) {
      expect(scriptedView(phase, 1.7, scene, viewport)).toEqual(
        scriptedView(phase, 1.7, scene, viewport),
      );
    }
  });

  it("keeps the scale between 0.5 and 4 and the centre inside the scene", () => {
    for (const phase of phases) {
      for (let t = 0; t <= 10; t += 0.05) {
        const view = scriptedView(phase, t, scene, viewport);
        const c = center(view);

        expect(view.scale).toBeGreaterThanOrEqual(0.5 - 1e-9);
        expect(view.scale).toBeLessThanOrEqual(4 + 1e-9);
        expect(c.x).toBeGreaterThanOrEqual(0);
        expect(c.x).toBeLessThanOrEqual(scene.width);
        expect(c.y).toBeGreaterThanOrEqual(0);
        expect(c.y).toBeLessThanOrEqual(scene.height);
      }
    }
  });

  it("pans without zooming, zooms without panning, and does both together", () => {
    const at = (phase: Phase, t: number) => scriptedView(phase, t, scene, viewport);

    expect(at("pan", 0).scale).toBe(at("pan", 1.3).scale);
    expect(center(at("zoom", 0)).x).toBeCloseTo(center(at("zoom", 1.3)).x, 6);
    expect(center(at("zoom", 0)).y).toBeCloseTo(center(at("zoom", 1.3)).y, 6);
    expect(at("panzoom", 1.3).scale).not.toBe(at("panzoom", 0).scale);
    expect(center(at("panzoom", 1.3))).not.toEqual(center(at("panzoom", 0)));
  });
});
