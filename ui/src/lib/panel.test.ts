import { describe, expect, it } from "vitest";
import { apply, rotateAbout, type Box } from "./matrix";
import { angleOf, frameOf, reframe, turnTo } from "./panel";

const box: Box = [10, 20, 30, 60];
const close = (a: number[], b: number[]) => a.every((v, i) => Math.abs(v - b[i]) < 1e-9);

describe("the frame of a selection", () => {
  it("is its place and size in mm", () => {
    expect(frameOf(box)).toEqual({ x: 10, y: 20, width: 20, height: 40 });
  });

  it("moves to a new place", () => {
    const m = reframe(box, { x: 0, y: 5 }, false)!;

    expect(apply(m, [10, 20])).toEqual([0, 5]);
    expect(apply(m, [30, 60])).toEqual([20, 45]);
  });

  it("takes a new size from its top-left corner, and keeps the ratio when asked", () => {
    const wider = reframe(box, { width: 40 }, false)!;
    expect(close(apply(wider, [30, 60]), [50, 60])).toBe(true);
    expect(apply(wider, [10, 20])).toEqual([10, 20]);

    const both = reframe(box, { width: 40 }, true)!;
    expect(close(apply(both, [30, 60]), [50, 100])).toBe(true);
  });

  it("refuses a size of zero or below and a value that is not a number", () => {
    expect(reframe(box, { width: 0 }, false)).toBe(null);
    expect(reframe(box, { height: -5 }, false)).toBe(null);
    expect(reframe(box, { x: NaN }, false)).toBe(null);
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
