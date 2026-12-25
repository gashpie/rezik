import { describe, expect, it } from "vitest";
import type { ObjectView } from "./document";
import { expected, firstMark, inOrder, marksOf, misfit, originOf, type Place } from "./print";

const objects = [{ bounds: [0, 0, 80, 40] }, { bounds: null }, { bounds: [20, 10, 100, 60] }] as ObjectView[];
const marks = marksOf(objects, 10)!;

describe("the marks of a printed sheet", () => {
  it("are the corners around everything that is drawn", () => {
    expect(marks).toEqual([[-10, -10], [110, -10], [-10, 70], [110, 70]]);
    expect(marksOf([], 10)).toBeNull();
    expect(marksOf(objects, 4)).toBeNull();
    expect(marksOf(objects, NaN)).toBeNull();
  });

  it("are looked for where a turned sheet has them, from every corner", () => {
    const [sin, cos] = [Math.sin(0.03), Math.cos(0.03)];
    for (const corner of [{ right: false, bottom: false }, { right: true, bottom: false }, { right: false, bottom: true }, { right: true, bottom: true }]) {
      const first = firstMark(corner);
      const sheet = (k: number): Place => {
        const [x, y] = [marks[k]![0] - marks[first]![0], marks[k]![1] - marks[first]![1]];
        return [x * cos - y * sin + 3, x * sin + y * cos + 4];
      };
      const found: Place[] = [];
      expect(expected(marks, first, found)).toEqual([0, 0]);
      for (const n of [0, 1, 2, 3]) {
        const [x, y] = expected(marks, first, found);
        const [sx, sy] = sheet(first ^ n);
        // The second is off by how much the sheet is turned, the others are not.
        expect(Math.hypot(x - sx, y - sy)).toBeLessThan([6, 4, 1e-9, 1e-9][n]!);
        found.push([sx, sy]);
      }
      expect(misfit(found)).toBeCloseTo(0, 9);
      expect(inOrder(first, found)).toEqual([0, 1, 2, 3].map(sheet));
      // The origin is 3 and 4 mm before the first mark, but for the turn around the middle.
      const [ox, oy] = originOf(marks, first, found);
      expect(Math.hypot(ox - marks[first]![0] + 3, oy - marks[first]![1] + 4)).toBeLessThan(3);
    }
  });

  it("do not fit when one was missed", () => {
    expect(misfit([[0, 0], [100, 0], [0, 50], [100, 54]])).toBe(1);
  });
});
