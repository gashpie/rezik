// A synthetic drawing for the canvas experiment: many short polylines on a few layers.

export interface Scene {
  /** Size of the drawing in mm. */
  width: number;
  height: number;
  layers: number;
  /** Per path the points as x, y, x, y, ... in mm. */
  paths: Float32Array[];
  /** The layer of every path. */
  layer: Uint8Array;
}

export interface SceneOptions {
  paths: number;
  points: number;
  layers: number;
  seed: number;
  width?: number;
  height?: number;
}

/** A small seeded generator (mulberry32), so that every run draws the same scene. */
function random(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export function makeScene(options: SceneOptions): Scene {
  const { paths, points, layers, seed, width = 1000, height = 600 } = options;
  const next = random(seed);
  const scene: Scene = {
    width,
    height,
    layers,
    paths: [],
    layer: new Uint8Array(paths),
  };
  for (let i = 0; i < paths; i++) {
    // A random walk with steps of 1 to 6 mm, kept inside the drawing.
    const path = new Float32Array(points * 2);
    let x = next() * width;
    let y = next() * height;
    for (let p = 0; p < points; p++) {
      path[p * 2] = x;
      path[p * 2 + 1] = y;
      const angle = next() * 2 * Math.PI;
      const step = 1 + next() * 5;
      x = Math.min(width, Math.max(0, x + Math.cos(angle) * step));
      y = Math.min(height, Math.max(0, y + Math.sin(angle) * step));
    }
    scene.paths.push(path);
    scene.layer[i] = Math.floor(next() * layers);
  }
  return scene;
}
