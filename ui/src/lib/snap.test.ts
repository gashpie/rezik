import { describe, expect, it } from "vitest";
import type { Box } from "./matrix";
import { snapMove, snapPoint } from "./snap";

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
