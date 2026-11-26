// The picture of the drawing: where to put it on the screen, and how to draw it. Everything
// here is in millimetres, with y pointing down like in the SVG. A path is cached once as a
// `Path2D` for every layer, which is what keeps a large drawing fast in WebKitGTK (experiment E1).

import type { LayerView, ObjectView } from "./document";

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

/** What is drawn on a canvas. */
export interface Context {
  strokeStyle: string | CanvasGradient | CanvasPattern;
  lineWidth: number;
  setTransform(a: number, b: number, c: number, d: number, e: number, f: number): void;
  clearRect(x: number, y: number, width: number, height: number): void;
  stroke(path?: Path2D): void;
  beginPath(): void;
  moveTo(x: number, y: number): void;
  lineTo(x: number, y: number): void;
}

const OFF_COLOR = "#b0b0b0";
const ORIGIN_COLOR = "#000000";
const MIN_SCALE = 0.01;
const MAX_SCALE = 1000;

/** The objects and the origin of the drawing, where the head stands when the job starts. */
export function drawingBounds(objects: ObjectView[]): Bounds {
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

/** A point of an object, with its matrix applied: `[a, b, c, d, e, f]` as in SVG. */
export function place(matrix: ObjectView["transform"], [x, y]: [number, number]): [number, number] {
  const [a, b, c, d, e, f] = matrix;
  return [a * x + c * y + e, b * x + d * y + f];
}

/**
 * One path for every layer, in the order of the layers, with all the objects of the layer in it,
 * placed by their matrix. `newPath` is `() => new Path2D()`.
 */
export function buildPaths(layers: LayerView[], objects: ObjectView[], newPath: () => PathLike): PathLike[] {
  return layers.map((layer) => {
    const target = newPath();
    for (const object of objects) {
      if (object.layer !== layer.id) continue;
      for (const path of object.paths) {
        path.points.forEach((point, i) => {
          const [x, y] = place(object.transform, point);
          if (i === 0) target.moveTo(x, y);
          else target.lineTo(x, y);
        });
        if (path.closed) target.closePath();
      }
    }
    return target;
  });
}

/** Clears the canvas and draws every layer, in grey if it is not going to be cut, and the origin. */
export function draw(ctx: Context, layers: LayerView[], paths: PathLike[], view: View, size: Size): void {
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, size.width * size.dpr, size.height * size.dpr);
  const scale = view.scale * size.dpr;
  ctx.setTransform(scale, 0, 0, scale, view.x * size.dpr, view.y * size.dpr);
  // A line one CSS px wide however far the view is zoomed.
  ctx.lineWidth = 1 / view.scale;
  layers.forEach((layer, index) => {
    ctx.strokeStyle = layer.cut.enabled ? layer.color : OFF_COLOR;
    ctx.stroke(paths[index] as Path2D);
  });
  // The origin, a cross of 8 px, where the head stands when the job starts.
  const arm = 8 / view.scale;
  ctx.strokeStyle = ORIGIN_COLOR;
  ctx.beginPath();
  ctx.moveTo(-arm, 0);
  ctx.lineTo(arm, 0);
  ctx.moveTo(0, -arm);
  ctx.lineTo(0, arm);
  ctx.stroke();
}
