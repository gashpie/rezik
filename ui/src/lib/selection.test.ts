import { describe, expect, it } from "vitest";
import { apply, type Box } from "./matrix";
import { handleAt, handlePoints, resize, rotate } from "./selection";

const box: Box = [10, 20, 30, 40];
const view = { scale: 2, x: 0, y: 0 };
const close = (a: number[], b: number[]) => a.every((v, i) => Math.abs(v - b[i]) < 1e-9);

describe("handles", () => {
  it("are at the corners, the middles of the edges and above the top, in px of the screen", () => {
    const points = Object.fromEntries(handlePoints(box, view).map((h) => [h.handle, [h.x, h.y]]));

    expect(points.nw).toEqual([20, 40]);
    expect(points.se).toEqual([60, 80]);
    expect(points.e).toEqual([60, 60]);
    expect(points.rotate).toEqual([40, 40 - 24]);
  });

  it("are found under the pointer within a few px, and nothing is found away from them", () => {
    expect(handleAt(box, view, 62, 79)).toBe("se");
    expect(handleAt(box, view, 40, 17)).toBe("rotate");
    expect(handleAt(box, view, 40, 60)).toBe(null);
  });
});

describe("resize", () => {
  it("keeps the opposite corner where it is and brings the corner to the pointer", () => {
    const m = resize(box, "se", [50, 60], false);

    expect(apply(m, [10, 20])).toEqual([10, 20]);
    expect(close(apply(m, [30, 40]), [50, 60])).toBe(true);
  });

  it("changes only one direction at an edge, and both alike when the ratio is kept", () => {
    const edge = resize(box, "e", [50, 99], false);
    expect(close(apply(edge, [30, 40]), [50, 40])).toBe(true);

    const kept = resize(box, "se", [50, 45], true);
    // Twice as wide wins over a quarter higher, so it is twice as high too.
    expect(close(apply(kept, [30, 40]), [50, 60])).toBe(true);
  });

  it("mirrors when the pointer goes past the opposite side, and never flattens to nothing", () => {
    const mirrored = resize(box, "e", [0, 30], false);
    expect(close(apply(mirrored, [30, 30]), [0, 30])).toBe(true);
    expect(apply(mirrored, [10, 30])).toEqual([10, 30]);

    const flat = resize(box, "e", [10, 30], false);
    expect(Math.abs(flat[0])).toBeGreaterThan(0);
  });
});

describe("rotate", () => {
  it("turns about the centre by the angle that the pointer went round it", () => {
    // From right of the centre (20, 30) to below it: a quarter turn.
    const m = rotate(box, [40, 30], [20, 50], false);

    expect(close(apply(m, [20, 30]), [20, 30])).toBe(true);
    expect(close(apply(m, [30, 30]), [20, 40])).toBe(true);
  });

  it("snaps to steps of 15 degrees when asked", () => {
    // About 20 degrees becomes 15.
    const angle = (20 * Math.PI) / 180;
    const m = rotate(box, [40, 30], [20 + 20 * Math.cos(angle), 30 + 20 * Math.sin(angle)], true);

    expect(Math.atan2(m[1], m[0]) * (180 / Math.PI)).toBeCloseTo(15);
  });
});
