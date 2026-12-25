import { describe, expect, it } from "vitest";
import { GRID_FORM, gridTest, kerfOf, valuesOfSquare } from "./material-test";
import { keptRow, valuesFor } from "./materials";

describe("the test of a material", () => {
  const birch = { name: "Birch", note: "", rows: [{ operation: "cut", thickness: 3, power_percent: 50, feed: 100, passes: 2, kerf: 0.2 }] };

  it("puts the values of a square into the material, and keeps the kerf", () => {
    const test = gridTest("cut", { ...GRID_FORM, passes: "2" });
    const [next] = keptRow([birch], "Birch", "cut", valuesOfSquare(test, 80, 900, 0.2), "grbl-laser", 3);
    expect(next.rows).toEqual([{ operation: "cut", thickness: 3, power_percent: 80, feed: 900, passes: 2, kerf: 0.2 }]);
  });

  it("gives a fill and an engraving their lines", () => {
    const fill = valuesOfSquare(gridTest("fill", { ...GRID_FORM, gap: "0,2" }), 40, 2000);
    const [next] = keptRow([birch], "Birch", "fill", fill, "grbl-laser", 3);
    expect(valuesFor(next, "grbl-laser", "fill", 10)).toEqual({ power_percent: 40, feed: 2000, passes: 1, gap: 0.2 });
    expect(valuesOfSquare(gridTest("engrave", GRID_FORM), 40, 2000)).toEqual({ power_percent: 40, feed: 2000, passes: 1, lines_per_mm: 10 });
  });

  it("tells the kerf from the side of the square", () => {
    expect(kerfOf(30, 29.85)).toBe(0.15);
    expect(kerfOf(30, 30)).toBe(0);
    expect(kerfOf(30, 30.1)).toBeNull();
    expect(kerfOf(30, 20)).toBeNull();
    expect(kerfOf(30, NaN)).toBeNull();
  });
});
