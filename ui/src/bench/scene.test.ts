import { describe, expect, it } from "vitest";
import { makeScene } from "./scene";

const options = { paths: 10_000, points: 20, layers: 5, seed: 1 };

describe("makeScene", () => {
  it("makes the same scene from the same seed", () => {
    const a = makeScene(options);
    const b = makeScene(options);

    expect(a.paths[0]).toEqual(b.paths[0]);
    expect(a.paths[9_999]).toEqual(b.paths[9_999]);
    expect(a.layer).toEqual(b.layer);
  });

  it("makes another scene from another seed", () => {
    const a = makeScene(options);
    const b = makeScene({ ...options, seed: 2 });

    expect(a.paths[0]).not.toEqual(b.paths[0]);
  });

  it("makes the requested number of paths with the requested number of points", () => {
    const scene = makeScene(options);

    expect(scene.paths).toHaveLength(10_000);
    expect(scene.layer).toHaveLength(10_000);
    expect(scene.paths.every((path) => path.length === 40)).toBe(true);
  });

  it("keeps every point inside the scene and uses every layer", () => {
    const scene = makeScene(options);

    // A plain loop: 400,000 `expect` calls would be slow.
    let outside = 0;
    for (const path of scene.paths) {
      for (let i = 0; i < path.length; i += 2) {
        if (path[i] < 0 || path[i] > scene.width) outside++;
        if (path[i + 1] < 0 || path[i + 1] > scene.height) outside++;
      }
    }

    expect(outside).toBe(0);
    expect(new Set(scene.layer)).toEqual(new Set([0, 1, 2, 3, 4]));
  });
});
