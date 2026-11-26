import { describe, expect, it } from "vitest";
import type { Box } from "./matrix";
import { snapMove, snapPoint, snapResize, type Grid } from "./snap";

const moving: Box = [0, 0, 10, 10];
const other: Box = [30, 50, 40, 60];
const off = { size: 10, snap: false };
const on = { size: 10, snap: true };

describe("snapMove", () => {
  it("brings an edge or the centre onto the edge or centre of another object within the tolerance", () => {
    // The left edge would be at 29.6, the other's left edge is at 30.
    const snapped = snapMove(moving, 29.6, 3, [other], off, 1);

    expect(snapped.dx).toBeCloseTo(30);
    expect(snapped.dy).toBe(3);
    expect(snapped.guides.x).toEqual([30]);
    expect(snapped.guides.y).toEqual([]);
  });

  it("brings the centre to a centre too", () => {
    // Centre x would be 34.8, the other's centre is 35.
    expect(snapMove(moving, 29.8 + 0, 0, [[30, 0, 40, 5]], off, 0.5).dx).toBeCloseTo(30);
    // Only the centre lines up: 15.4 against the centre 15 of a box that is 30 high.
    expect(snapMove(moving, 0, 10.4, [[30, 0, 40, 30]], off, 0.5).guides.y).toEqual([15]);
  });

  it("leaves the move alone when nothing is near", () => {
    expect(snapMove(moving, 12.3, 4.5, [other], off, 1)).toEqual({ dx: 12.3, dy: 4.5, guides: { x: [], y: [] } });
  });

  it("snaps to the grid when it is on, and an object nearer than the grid wins", () => {
    expect(snapMove(moving, 12.3, 4.5, [], on, 3).dx).toBeCloseTo(10);
    // In y the centre is nearest to the grid: 9.5 goes to 10.
    expect(snapMove(moving, 12.3, 4.5, [], on, 3).dy).toBeCloseTo(5);
    expect(snapMove(moving, 29.2, 0, [other], on, 2).dx).toBeCloseTo(30);
  });
});

describe("snapPoint", () => {
  it("brings a point onto the grid and onto the edges of objects", () => {
    expect(snapPoint([12.3, 18.9], [], on, 3)).toEqual([10, 20]);
    expect(snapPoint([29.7, 60.8], [other], off, 1)).toEqual([30, 60]);
    expect(snapPoint([29.7, 61.2], [other], off, 1)).toEqual([30, 61.2]);
    expect(snapPoint([12.3, 18.9], [], off, 3)).toEqual([12.3, 18.9]);
  });
});

describe("snapResize", () => {
  const other: Box = [100, 100, 140, 120];
  const grid: Grid = { size: 10, snap: true };

  it("brings a dragged corner onto the edges and centres of other objects, and shows the lines", () => {
    // 1 mm from the left edge (100) and 0.5 mm from the centre line (110) of the other object.
    const snapped = snapResize("se", [99, 110.5], [other], null, 2);

    expect(snapped.to).toEqual([100, 110]);
    expect(snapped.guides).toEqual({ x: [100], y: [110] });
  });

  it("brings it onto the grid when no object is near, and leaves it when nothing is", () => {
    expect(snapResize("se", [31, 58.5], [other], grid, 2).to).toEqual([30, 60]);
    expect(snapResize("se", [31, 58.5], [other], grid, 2).guides).toEqual({ x: [], y: [] });
    expect(snapResize("se", [34, 55], [other], grid, 2).to).toEqual([34, 55]);
    expect(snapResize("se", [31, 58.5], [other], null, 2).to).toEqual([31, 58.5]);
  });

  it("snaps an edge only in the direction that the edge moves", () => {
    // The handle of the right edge moves in x; y is where the pointer happens to be.
    expect(snapResize("e", [99, 119], [other], grid, 2)).toEqual({ to: [100, 119], guides: { x: [100], y: [] } });
    expect(snapResize("w", [99, 119], [other], grid, 2).to).toEqual([100, 119]);
    expect(snapResize("n", [99, 119], [other], grid, 2)).toEqual({ to: [99, 120], guides: { x: [], y: [120] } });
    expect(snapResize("s", [99, 119], [other], grid, 2).to).toEqual([99, 120]);
    expect(snapResize("nw", [99, 119], [other], grid, 2).to).toEqual([100, 120]);
  });
});
