import { describe, expect, it } from "vitest";
import { apply, rotateAbout, type Box } from "./matrix";
import { angleOf, frameOf, reframe, turnTo } from "./panel";

const LEFT = { right: false, bottom: true };
const box: Box = [10, 20, 30, 60];
const close = (a: number[], b: number[]) => a.every((v, i) => Math.abs(v - b[i]) < 1e-9);

describe("the frame of a selection", () => {
  it("is the place of its bottom-left corner, with y up, and its size in mm", () => {
    // The document has y down: the bottom edge of the box is y 60, which is 60 below the origin.
    expect(frameOf(box, LEFT)).toEqual({ x: 10, y: -60, width: 20, height: 40 });
    expect(frameOf([0, -50, 100, 0], LEFT).y).toBe(0);
  });

  it("moves to a new place", () => {
    const m = reframe(box, { x: 0, y: 5 }, false, LEFT)!;

    // The bottom-left corner goes 5 mm above the origin, which is y -5 of the document.
    expect(apply(m, [10, 60])).toEqual([0, -5]);
    expect(apply(m, [30, 20])).toEqual([20, -45]);
  });

  it("takes a new size from its bottom-left corner, and keeps the ratio when asked", () => {
    const wider = reframe(box, { width: 40 }, false, LEFT)!;
    expect(close(apply(wider, [30, 20]), [50, 20])).toBe(true);
    expect(apply(wider, [10, 60])).toEqual([10, 60]);

    const both = reframe(box, { width: 40 }, true, LEFT)!;
    expect(close(apply(both, [30, 20]), [50, -20])).toBe(true);
    expect(close(apply(both, [10, 60]), [10, 60])).toBe(true);
  });

  it("counts to the left from a head at the bottom right", () => {
    const right = { right: true, bottom: true };
    expect(frameOf([-100, -50, -20, -5], right)).toEqual({ x: 20, y: 5, width: 80, height: 45 });

    // At 0, 0 the right edge is at the origin, so the box lies on the material.
    const m = reframe(box, { x: 0, y: 0 }, false, right)!;
    expect(apply(m, [30, 60])).toEqual([0, 0]);
    expect(apply(m, [10, 20])).toEqual([-20, -40]);
    const wider = reframe(box, { width: 40 }, false, right)!;
    expect(close(apply(wider, [10, 60]), [-10, 60])).toBe(true);
    expect(close(apply(wider, [30, 60]), [30, 60])).toBe(true);
  });

  it("refuses a size of zero or below and a value that is not a number", () => {
    expect(reframe(box, { width: 0 }, false, LEFT)).toBe(null);
    expect(reframe(box, { height: -5 }, false, LEFT)).toBe(null);
    expect(reframe(box, { x: NaN }, false, LEFT)).toBe(null);
  });
});

describe("the angle", () => {
  it("is the turn of the matrix in degrees", () => {
    expect(angleOf(rotateAbout(Math.PI / 6, 0, 0))).toBeCloseTo(30);
    expect(angleOf([1, 0, 0, 1, 5, 5])).toBe(0);
  });

  it("is set by a turn about the centre of the frame", () => {
    const m = turnTo(box, 30, 120);

    expect(close(apply(m, [20, 40]), [20, 40])).toBe(true);
    expect(angleOf(m)).toBeCloseTo(90);
  });
});
