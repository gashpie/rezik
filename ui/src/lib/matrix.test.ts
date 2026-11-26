import { describe, expect, it } from "vitest";
import { IDENTITY, apply, boundsAfter, invert, multiply, rotateAbout, scaleAbout, translate } from "./matrix";

const close = (a: number[], b: number[]) => a.every((v, i) => Math.abs(v - b[i]) < 1e-9);

describe("matrices", () => {
  it("apply as SVG does, and the first of a product comes last", () => {
    expect(apply(translate(5, 7), [1, 2])).toEqual([6, 9]);
    // Scale by 2, then move by 10: (1, 1) goes to (12, 12).
    expect(apply(multiply(translate(10, 10), scaleAbout(2, 2, 0, 0)), [1, 1])).toEqual([12, 12]);
    expect(multiply(IDENTITY, translate(1, 2))).toEqual(translate(1, 2));
  });

  it("scale and turn about a point that stays where it is", () => {
    expect(apply(scaleAbout(3, -1, 10, 20), [10, 20])).toEqual([10, 20]);
    expect(close(apply(scaleAbout(3, -1, 10, 20), [11, 21]), [13, 19])).toBe(true);
    expect(close(apply(rotateAbout(Math.PI / 2, 10, 10), [10, 10]), [10, 10])).toBe(true);
    // A quarter turn with y pointing down, as in the drawing: (11, 10) goes to (10, 11).
    expect(close(apply(rotateAbout(Math.PI / 2, 10, 10), [11, 10]), [10, 11])).toBe(true);
  });

  it("an inverse undoes the matrix, and a matrix that flattens has none", () => {
    const m = multiply(rotateAbout(0.7, 3, 4), scaleAbout(2, 0.5, 1, 1));
    expect(close(apply(multiply(invert(m)!, m), [5, 6]), [5, 6])).toBe(true);
    expect(invert([1, 0, 0, 0, 0, 0])).toBe(null);
  });

  it("gives the bounds of a rectangle after a matrix", () => {
    expect(boundsAfter([0, 0, 10, 10], rotateAbout(Math.PI / 4, 0, 0)).map((v) => Math.round(v * 1000) / 1000)).toEqual([
      -7.071, 0, 7.071, 14.142,
    ]);
    expect(boundsAfter([0, 0, 10, 5], scaleAbout(-1, 1, 0, 0))).toEqual([-10, 0, 0, 5]);
  });
});
