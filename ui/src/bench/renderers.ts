// Three ways to draw the same scene. The experiment measures which one WebKitGTK can keep fast.
import type { Scene } from "./scene";
import type { View } from "./view";

export interface Size {
  /** In CSS px. */
  width: number;
  height: number;
  dpr: number;
}

export interface Renderer {
  name: string;
  /** Called once per scene, outside the measured frames. */
  prepare(scene: Scene): void;
  draw(ctx: CanvasRenderingContext2D, scene: Scene, view: View, size: Size): void;
}

/** One colour per layer, a layer being one operation. */
const COLORS = ["#1f77b4", "#d62728", "#2ca02c", "#9467bd", "#ff7f0e"];

/** Clears the canvas and puts the scene (in mm) on it, with a line one CSS px wide. */
function begin(ctx: CanvasRenderingContext2D, view: View, size: Size): void {
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, size.width * size.dpr, size.height * size.dpr);
  const scale = view.scale * size.dpr;
  ctx.setTransform(scale, 0, 0, scale, view.x * size.dpr, view.y * size.dpr);
  ctx.lineWidth = 1 / view.scale;
}

function trace(target: Path2D | CanvasRenderingContext2D, path: Float32Array): void {
  target.moveTo(path[0], path[1]);
  for (let i = 2; i < path.length; i += 2) {
    target.lineTo(path[i], path[i + 1]);
  }
}

/** The indices of the paths of every layer. */
function byLayer(scene: Scene): number[][] {
  const groups: number[][] = Array.from({ length: scene.layers }, () => []);
  scene.layer.forEach((layer, index) => groups[layer].push(index));
  return groups;
}

/** Every path is stroked on its own. */
function naive(): Renderer {
  return {
    name: "naive",
    prepare() {},
    draw(ctx, scene, view, size) {
      begin(ctx, view, size);
      scene.paths.forEach((path, index) => {
        ctx.strokeStyle = COLORS[scene.layer[index]];
        ctx.beginPath();
        trace(ctx, path);
        ctx.stroke();
      });
    },
  };
}

/** One path and one stroke per layer, built again in every frame. */
function batched(): Renderer {
  let groups: number[][] = [];
  return {
    name: "batched",
    prepare(scene) {
      groups = byLayer(scene);
    },
    draw(ctx, scene, view, size) {
      begin(ctx, view, size);
      groups.forEach((indices, layer) => {
        ctx.strokeStyle = COLORS[layer];
        ctx.beginPath();
        for (const index of indices) trace(ctx, scene.paths[index]);
        ctx.stroke();
      });
    },
  };
}

/** One `Path2D` per layer, built once. A frame only sets the transform and strokes. */
function path2d(): Renderer {
  let layers: Path2D[] = [];
  return {
    name: "path2d",
    prepare(scene) {
      layers = byLayer(scene).map((indices) => {
        const path = new Path2D();
        for (const index of indices) trace(path, scene.paths[index]);
        return path;
      });
    },
    draw(ctx, _scene, view, size) {
      begin(ctx, view, size);
      layers.forEach((path, layer) => {
        ctx.strokeStyle = COLORS[layer];
        ctx.stroke(path);
      });
    },
  };
}

export const renderers: Renderer[] = [naive(), batched(), path2d()];
