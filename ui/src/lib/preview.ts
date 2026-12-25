// Where the drawing is on the screen: fitting, zooming and panning. Everything here is in
// millimetres, with y pointing down like in the SVG. What is drawn is in `canvas.ts`.

import type { ObjectView } from "./document";
import type { Box } from "./matrix";
import type { Snapshot } from "./protocol";
import type { Corner } from "./settings";

export interface Bounds {
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
}

/** A point of the drawing at (x, y) mm is on the screen at (x, y) * scale + (view.x, view.y) px. */
export interface View {
  scale: number;
  x: number;
  y: number;
}

export interface Size {
  /** In CSS px. */
  width: number;
  height: number;
  dpr: number;
}

/** The part of a `Path2D` that is used, so that a test can use a fake one. */
export interface PathLike {
  moveTo(x: number, y: number): void;
  lineTo(x: number, y: number): void;
  closePath(): void;
}

const MIN_SCALE = 0.01;
const MAX_SCALE = 1000;

/** The objects and the origin of the drawing, where the head stands when the job starts. */
export function drawingBounds(objects: Pick<ObjectView, "bounds">[]): Bounds {
  const bounds = { minX: 0, minY: 0, maxX: 0, maxY: 0 };
  for (const object of objects) {
    if (object.bounds === null) continue;
    const [x0, y0, x1, y1] = object.bounds;
    bounds.minX = Math.min(bounds.minX, x0);
    bounds.minY = Math.min(bounds.minY, y0);
    bounds.maxX = Math.max(bounds.maxX, x1);
    bounds.maxY = Math.max(bounds.maxY, y1);
  }
  return bounds;
}

/**
 * Where the head stands when the job starts. It is the origin, but a plotter cannot go to the other side of its corner:
 * it moves a job that reaches there into the corner, so the start is at the edge of the job.
 */
export function headStart(job: Bounds, corner: Corner, plotter: boolean): [number, number] {
  return plotter ? [corner.right ? job.maxX : job.minX, corner.bottom ? job.maxY : job.minY] : [0, 0];
}

/** The corner of what is cut that lies at the origin, when the job starts in it. */
export function cornerOf([x0, y0, x1, y1]: Box, corner: Corner): [number, number] {
  return [corner.right ? x1 : x0, corner.bottom ? y1 : y0];
}

/**
 * Where the head is in the drawing now, or null when that is not known. A machine counts from the origin that was set and
 * a plotter from its own corner, which is at `start`; the axes are turned back from how the settings have them.
 */
export function headAt(snapshot: Snapshot, start: [number, number]): [number, number] | null {
  const { connection, status, abilities, origin_set, settings } = snapshot;
  if (connection.type !== "Connected") return null;
  const at = !abilities.origin ? status?.position : origin_set ? status?.work_position : null;
  if (at == null) return null;
  const a = at[0] / settings.scale_x * (settings.invert_x ? -1 : 1);
  const b = at[1] / settings.scale_y * (settings.invert_y ? -1 : 1);
  return settings.swap_xy ? [start[0] + b, start[1] + a] : [start[0] + a, start[1] + b];
}

/** The view in which `bounds` fills the window, with a margin in px, in the middle. */
export function fit(bounds: Bounds, window: { width: number; height: number }, margin = 16): View {
  const width = Math.max(bounds.maxX - bounds.minX, 1);
  const height = Math.max(bounds.maxY - bounds.minY, 1);
  const scale = Math.max(
    Math.min((window.width - 2 * margin) / width, (window.height - 2 * margin) / height),
    MIN_SCALE,
  );
  return {
    scale,
    x: (window.width - width * scale) / 2 - bounds.minX * scale,
    y: (window.height - height * scale) / 2 - bounds.minY * scale,
  };
}

/** Zooms by `factor` and keeps the point under the cursor (px, py) where it is. */
export function zoomAt(view: View, factor: number, px: number, py: number): View {
  const scale = Math.min(Math.max(view.scale * factor, MIN_SCALE), MAX_SCALE);
  const ratio = scale / view.scale;
  return { scale, x: px - (px - view.x) * ratio, y: py - (py - view.y) * ratio };
}

export function pan(view: View, dx: number, dy: number): View {
  return { ...view, x: view.x + dx, y: view.y + dy };
}
