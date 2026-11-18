// The picture of the drawing: where to put it on the screen, and how to draw it. Everything
// here is in millimetres, with y pointing down like in the SVG. A path is cached once as a
// `Path2D` for every layer, which is what keeps a large drawing fast in WebKitGTK (experiment E1).

export interface DrawingPath {
  points: [number, number][];
  closed: boolean;
}

export interface DrawingLayer {
  id: string;
  paths: DrawingPath[];
}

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

const COLORS = ["#1f77b4", "#d62728", "#2ca02c", "#9467bd", "#ff7f0e"];
const OFF_COLOR = "#b0b0b0";
const ORIGIN_COLOR = "#000000";
const MIN_SCALE = 0.01;
const MAX_SCALE = 1000;

/** One colour per layer, and the same one again after the last. */
export function layerColor(index: number): string {
  return COLORS[index % COLORS.length];
}

/** The drawing and its origin, where the head stands when the job starts. */
export function drawingBounds(layers: DrawingLayer[]): Bounds {
  const bounds = { minX: 0, minY: 0, maxX: 0, maxY: 0 };
  for (const layer of layers) {
    for (const path of layer.paths) {
      for (const [x, y] of path.points) {
        bounds.minX = Math.min(bounds.minX, x);
        bounds.minY = Math.min(bounds.minY, y);
        bounds.maxX = Math.max(bounds.maxX, x);
        bounds.maxY = Math.max(bounds.maxY, y);
      }
    }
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

/** One path for every layer, with all its paths in it. `newPath` is `() => new Path2D()`. */
export function buildPaths(layers: DrawingLayer[], newPath: () => PathLike): PathLike[] {
  return layers.map((layer) => {
    const target = newPath();
    for (const path of layer.paths) {
      path.points.forEach(([x, y], i) => (i === 0 ? target.moveTo(x, y) : target.lineTo(x, y)));
      if (path.closed) target.closePath();
    }
    return target;
  });
}

/** Clears the canvas and draws every layer, in grey if it is not going to be cut, and the origin. */
export function draw(
  ctx: Context,
  layers: DrawingLayer[],
  paths: PathLike[],
  enabled: (layer: string) => boolean,
  view: View,
  size: Size,
): void {
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, size.width * size.dpr, size.height * size.dpr);
  const scale = view.scale * size.dpr;
  ctx.setTransform(scale, 0, 0, scale, view.x * size.dpr, view.y * size.dpr);
  // A line one CSS px wide however far the view is zoomed.
  ctx.lineWidth = 1 / view.scale;
  layers.forEach((layer, index) => {
    ctx.strokeStyle = enabled(layer.id) ? layerColor(index) : OFF_COLOR;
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
