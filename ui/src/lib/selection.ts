// The frame of a selection on the screen, its handles, and the matrix that a gesture on them makes.
import { rotateAbout, scaleAbout, type Box, type Matrix } from "./matrix";
import type { View } from "./preview";

export type Handle = "nw" | "n" | "ne" | "e" | "se" | "s" | "sw" | "w" | "rotate";

/** How far above the frame the handle that turns it is, in px. */
export const ROTATE_OFFSET_PX = 24;

/** The smallest factor of a resize, so that an object never becomes flat. */
const SMALLEST = 1e-3;

const screen = (view: View, x: number, y: number): [number, number] => [x * view.scale + view.x, y * view.scale + view.y];

/** Where every handle is, in px of the screen. */
export function handlePoints(box: Box, view: View): { handle: Handle; x: number; y: number }[] {
  const [x0, y0, x1, y1] = box;
  const cx = (x0 + x1) / 2;
  const cy = (y0 + y1) / 2;
  const at: [Handle, number, number][] = [
    ["nw", x0, y0], ["n", cx, y0], ["ne", x1, y0], ["e", x1, cy],
    ["se", x1, y1], ["s", cx, y1], ["sw", x0, y1], ["w", x0, cy],
  ];
  const points = at.map(([handle, x, y]) => {
    const [px, py] = screen(view, x, y);
    return { handle, x: px, y: py };
  });
  const [tx, ty] = screen(view, cx, y0);
  points.push({ handle: "rotate", x: tx, y: ty - ROTATE_OFFSET_PX });
  return points;
}

/** The handle under the pointer (px of the screen), or null. */
export function handleAt(box: Box, view: View, px: number, py: number, radius = 6): Handle | null {
  const hit = handlePoints(box, view).find((h) => Math.abs(h.x - px) <= radius && Math.abs(h.y - py) <= radius);
  return hit?.handle ?? null;
}

/** The point of the box that a handle drags, and the one that stays. */
function ends(box: Box, handle: Handle): { moving: [number, number]; anchor: [number, number] } {
  const [x0, y0, x1, y1] = box;
  const cx = (x0 + x1) / 2;
  const cy = (y0 + y1) / 2;
  const x = handle.includes("w") ? [x0, x1] : handle.includes("e") ? [x1, x0] : [cx, cx];
  const y = handle.startsWith("n") ? [y0, y1] : handle.startsWith("s") ? [y1, y0] : [cy, cy];
  return { moving: [x[0], y[0]], anchor: [x[1], y[1]] };
}

function factor(to: number, moving: number, anchor: number): number {
  const s = (to - anchor) / (moving - anchor);
  return Math.abs(s) < SMALLEST ? Math.sign(s || 1) * SMALLEST : s;
}

/**
 * The matrix that brings the handle to the point `to` (mm) and keeps the opposite side where it
 * is. An edge changes one direction; `keepRatio` changes both alike, by the larger change. Going
 * past the opposite side mirrors.
 */
export function resize(box: Box, handle: Handle, to: [number, number], keepRatio: boolean): Matrix {
  const { moving, anchor } = ends(box, handle);
  const horizontal = handle.includes("e") || handle.includes("w");
  const vertical = handle.startsWith("n") || handle.startsWith("s");
  let sx = horizontal ? factor(to[0], moving[0], anchor[0]) : 1;
  let sy = vertical ? factor(to[1], moving[1], anchor[1]) : 1;
  if (keepRatio) {
    const larger = horizontal && vertical ? Math.max(Math.abs(sx), Math.abs(sy)) : horizontal ? Math.abs(sx) : Math.abs(sy);
    sx = Math.sign(sx) * larger;
    sy = Math.sign(sy) * larger;
  }
  return scaleAbout(sx, sy, anchor[0], anchor[1]);
}

/** The turn about the centre of the box by the angle the pointer went round it, in steps of 15 degrees if `snap`. */
export function rotate(box: Box, from: [number, number], to: [number, number], snap: boolean): Matrix {
  const cx = (box[0] + box[2]) / 2;
  const cy = (box[1] + box[3]) / 2;
  let angle = Math.atan2(to[1] - cy, to[0] - cx) - Math.atan2(from[1] - cy, from[0] - cx);
  if (snap) {
    const step = Math.PI / 12;
    angle = Math.round(angle / step) * step;
  }
  return rotateAbout(angle, cx, cy);
}
