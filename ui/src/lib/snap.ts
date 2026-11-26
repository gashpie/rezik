// Snapping a moving selection or a point to the grid and to the edges and centres of other objects.
import type { Box } from "./matrix";

export interface Grid {
  /** The step of the grid in mm. */
  size: number;
  snap: boolean;
}

/** The lines of a box that others snap to: its two edges and its centre. */
function lines(lo: number, hi: number): number[] {
  return [lo, (lo + hi) / 2, hi];
}

/** The smallest correction that brings one of `own` onto one of the lines, within the tolerance. */
function nearest(own: number[], targets: number[], grid: Grid | null, tolerance: number): { shift: number; line: number | null } {
  let best: { shift: number; line: number | null } = { shift: 0, line: null };
  let distance = Infinity;
  for (const value of own) {
    for (const line of targets) {
      const d = Math.abs(line - value);
      if (d <= tolerance && d < distance) {
        distance = d;
        best = { shift: line - value, line };
      }
    }
  }
  if (grid?.snap && distance === Infinity) {
    for (const value of own) {
      const line = Math.round(value / grid.size) * grid.size;
      const d = Math.abs(line - value);
      if (d <= tolerance && d < distance) {
        distance = d;
        best = { shift: line - value, line: null };
      }
    }
  }
  return best;
}

/**
 * The move (dx, dy) of the box, changed so that an edge or the centre lands on an edge or centre
 * of another object, or else on the grid if it is on. `guides` are the lines of objects that it
 * snapped to, for the screen. A line of an object wins over the grid.
 */
export function snapMove(box: Box, dx: number, dy: number, others: Box[], grid: Grid | null, tolerance: number) {
  const x = nearest(lines(box[0] + dx, box[2] + dx), others.flatMap((o) => lines(o[0], o[2])), grid, tolerance);
  const y = nearest(lines(box[1] + dy, box[3] + dy), others.flatMap((o) => lines(o[1], o[3])), grid, tolerance);
  return {
    dx: dx + x.shift,
    dy: dy + y.shift,
    guides: { x: x.line === null ? [] : [x.line], y: y.line === null ? [] : [y.line] },
  };
}

/** A point, for drawing a shape, snapped like a move. */
export function snapPoint(point: [number, number], others: Box[], grid: Grid | null, tolerance: number): [number, number] {
  const x = nearest([point[0]], others.flatMap((o) => lines(o[0], o[2])), grid, tolerance);
  const y = nearest([point[1]], others.flatMap((o) => lines(o[1], o[3])), grid, tolerance);
  return [point[0] + x.shift, point[1] + y.shift];
}

/**
 * The point that a handle of the frame is dragged to, snapped like a point, but only in the
 * directions in which the handle moves the frame: an edge in one, a corner in both.
 */
export function snapResize(handle: string, to: [number, number], others: Box[], grid: Grid | null, tolerance: number) {
  const none = { shift: 0, line: null };
  const horizontal = handle.includes("e") || handle.includes("w");
  const vertical = handle.startsWith("n") || handle.startsWith("s");
  const x = horizontal ? nearest([to[0]], others.flatMap((o) => lines(o[0], o[2])), grid, tolerance) : none;
  const y = vertical ? nearest([to[1]], others.flatMap((o) => lines(o[1], o[3])), grid, tolerance) : none;
  return {
    to: [to[0] + x.shift, to[1] + y.shift] as [number, number],
    guides: { x: x.line === null ? [] : [x.line], y: y.line === null ? [] : [y.line] },
  };
}
