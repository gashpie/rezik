// What the editor draws, apart from the components: the paths of a document split into the
// selected objects and the others, the step of the grid and the marks of the rulers.
import { objectsInOrder, type DocumentState, type LayerView, type PathView } from "./document";
import { apply, type Matrix } from "./matrix";
import type { PathLike } from "./preview";

export interface Scene {
  layers: LayerView[];
  /** Per layer, the objects that are not selected. Made again only when the document or the selection changes. */
  base: PathLike[];
  /** Per layer, the selected objects, drawn with the matrix of a gesture while the mouse is down. */
  selected: PathLike[];
  /** The images, in the order of drawing. Their frames are in the paths of their layers. */
  images: SceneImage[];
}

export interface SceneImage {
  id: number;
  transform: Matrix;
  width_mm: number;
  height_mm: number;
  selected: boolean;
}

/** The two sets of paths, one path per layer in each, in the coordinates of the drawing. */
export function buildScene(state: DocumentState, selection: number[], newPath: () => PathLike): Scene {
  const chosen = new Set(selection);
  const base = state.layers.map(() => newPath());
  const selected = state.layers.map(() => newPath());
  const index = new Map(state.layers.map((layer, k) => [layer.id, k]));
  const images: SceneImage[] = [];
  for (const object of objectsInOrder(state)) {
    const k = index.get(object.layer);
    if (k === undefined) continue;
    const target = chosen.has(object.id) ? selected[k] : base[k];
    // An image has no curve: its frame is drawn in the colour of its layer.
    const { image } = object;
    const frame: PathView[] = image
      ? [{ points: [[0, 0], [image.width_mm, 0], [image.width_mm, image.height_mm], [0, image.height_mm]], closed: true }]
      : [];
    if (image) {
      const { width_mm, height_mm } = image;
      images.push({ id: object.id, transform: object.transform, width_mm, height_mm, selected: chosen.has(object.id) });
    }
    for (const path of [...frame, ...object.paths]) {
      path.points.forEach((point, i) => {
        const [x, y] = apply(object.transform, point);
        if (i === 0) target.moveTo(x, y);
        else target.lineTo(x, y);
      });
      if (path.closed) target.closePath();
    }
  }
  return { layers: state.layers, base, selected, images };
}

/** The fewest px between two lines of the grid. */
const GRID_MIN_PX = 8;

/** The step of the grid in mm as drawn: the set step, or the smallest of 2, 5, 10, 20, ... times it that is far enough apart. */
export function gridStep(size: number, scale: number): number {
  const factors = [1, 2, 5];
  for (let power = 1; ; power *= 10) {
    for (const factor of factors) {
      const step = size * factor * power;
      if (step * scale >= GRID_MIN_PX) return step;
    }
  }
}

/** The fewest px between two numbers of a ruler. */
const RULER_MIN_PX = 50;

/**
 * The marks of a ruler along one axis: `scale` px per mm, `origin` the px of 0 mm, `length` the px
 * of the ruler. The step is 1, 2.5 or 5 times a power of ten mm.
 */
export function rulerTicks(scale: number, origin: number, length: number): { mm: number; px: number }[] {
  let step = 1;
  for (const candidate of [0.1, 0.25, 0.5, 1, 2.5, 5, 10, 25, 50, 100, 250, 500, 1000, 2500, 5000]) {
    step = candidate;
    if (candidate * scale >= RULER_MIN_PX) break;
  }
  const first = Math.ceil(-origin / scale / step) * step;
  const ticks: { mm: number; px: number }[] = [];
  for (let mm = first; mm * scale + origin <= length; mm += step) {
    // Rounded, so that 0.1 + 0.2 shows as 0.3.
    const value = Math.round(mm * 1000) / 1000;
    ticks.push({ mm: value, px: value * scale + origin });
  }
  return ticks;
}

/** What `drawObjects` needs of a canvas. */
export interface Context {
  strokeStyle: string | CanvasGradient | CanvasPattern;
  lineWidth: number;
  stroke(path?: Path2D): void;
  save(): void;
  restore(): void;
  transform(a: number, b: number, c: number, d: number, e: number, f: number): void;
  imageSmoothingEnabled?: boolean;
  drawImage?(image: CanvasImageSource, x: number, y: number, width: number, height: number): void;
}

/**
 * Draws the objects: the images that are loaded, the cached paths of the others, then the selected
 * ones with the matrix of a gesture on top. The canvas has the view already, `scale` px per mm. A layer that is off is grey.
 */
export function drawObjects(
  ctx: Context, scene: Scene, live: Matrix, scale: number, bitmaps: Map<number, CanvasImageSource> = new Map(),
): void {
  // The images first, under every curve; each pixel as a square, as the laser burns it.
  ctx.imageSmoothingEnabled = false;
  for (const image of scene.images) {
    const bitmap = bitmaps.get(image.id);
    if (bitmap === undefined || ctx.drawImage === undefined) continue;
    ctx.save();
    if (image.selected) ctx.transform(live[0], live[1], live[2], live[3], live[4], live[5]);
    const m = image.transform;
    ctx.transform(m[0], m[1], m[2], m[3], m[4], m[5]);
    ctx.drawImage(bitmap, 0, 0, image.width_mm, image.height_mm);
    ctx.restore();
  }
  ctx.lineWidth = 1 / scale;
  scene.layers.forEach((layer, k) => {
    ctx.strokeStyle = layer.cut.enabled ? layer.color : OFF_COLOR;
    ctx.stroke(scene.base[k] as Path2D);
  });
  ctx.save();
  ctx.transform(live[0], live[1], live[2], live[3], live[4], live[5]);
  ctx.lineWidth = 1.5 / scale;
  scene.layers.forEach((layer, k) => {
    ctx.strokeStyle = layer.cut.enabled ? layer.color : OFF_COLOR;
    ctx.stroke(scene.selected[k] as Path2D);
  });
  ctx.restore();
}

const OFF_COLOR = "#b0b0b0";
