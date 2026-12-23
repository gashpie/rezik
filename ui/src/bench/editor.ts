// The measurement of P5 of milestone 3: the editor draws 10,000 paths while 100 selected ones are
// dragged, with the same code as the editor (`buildScene`, `drawObjects`, `baseCache`). Like E1, it needs at
// least 30 frames per second.
import { baseCache, buildScene, drawObjects } from "../lib/canvas";
import { applyChange, type LayerView, type ObjectView } from "../lib/document";
import { IDENTITY, translate } from "../lib/matrix";
import { makeScene } from "./scene";
import { frameStats } from "./stats";

const COLORS = ["#1f77b4", "#d62728", "#2ca02c", "#9467bd", "#ff7f0e"];
const PATHS = 10_000;
const SELECTED = 100;

/** The scene of E1 as a document: every path an object, every hundredth one selected. */
function documentOfScene() {
  const scene = makeScene({ paths: PATHS, points: 20, layers: 5, seed: 1 });
  const layers: LayerView[] = COLORS.map((color, k) => ({
    id: k + 1,
    name: `layer ${k + 1}`,
    color,
    cut: { enabled: true, power_percent: 10, feed: 600, passes: 1 },
    plot: { enabled: false, tool: "knife", passes: 1, fill: null },
    mill: { enabled: false, operation: "outside", tool: 1, cutting: null, depth: 1, tabs: { count: 0, width: 4, height: 1 } },
  }));
  const objects: ObjectView[] = scene.paths.map((flat, i) => {
    const points: [number, number][] = [];
    for (let p = 0; p < flat.length; p += 2) points.push([flat[p], flat[p + 1]]);
    return { id: i + 1, layer: scene.layer[i] + 1, transform: IDENTITY, bounds: null, paths: [{ points, closed: false }] };
  });
  const state = applyChange(null, {
    reset: true, stock: { cut: { material: null, thickness: 3 }, plot: { material: null, thickness: 0 }, mill: { material: null, thickness: 6 } }, revision: 1, dirty: false, path: null, can_undo: false, can_redo: false,
    layers, order: objects.map((o) => o.id), changed: objects, removed: [], created: [],
  });
  const selected = objects.filter((_, i) => i % (PATHS / SELECTED) === 0).map((o) => o.id);
  return { state, selected, width: scene.width, height: scene.height };
}

/** Drags the selection round a circle for `seconds` and says how fast it was drawn. */
export async function runEditorBench(seconds: number): Promise<{ report: string; passed: boolean }> {
  const { state, selected, width, height } = documentOfScene();
  const canvas = document.createElement("canvas");
  const dpr = window.devicePixelRatio || 1;
  // At least the size of the window of the application, also in a smaller test window.
  const [w, h] = [Math.max(window.innerWidth, 1000), Math.max(window.innerHeight, 700)];
  canvas.width = Math.round(w * dpr);
  canvas.height = Math.round(h * dpr);
  Object.assign(canvas.style, { position: "fixed", inset: "0", width: `${w}px`, height: `${h}px`, background: "white", zIndex: "10" });
  document.body.append(canvas);
  const ctx = canvas.getContext("2d")!;
  const scale = Math.min(w / width, h / height);

  const built = performance.now();
  const scene = buildScene(state, selected, () => new Path2D());
  const buildMs = performance.now() - built;

  const base = baseCache();
  const times: number[] = [];
  await new Promise<void>((done) => {
    const start = performance.now();
    const frame = (now: number) => {
      times.push(now);
      const turn = ((now - start) / 2000) * 2 * Math.PI;
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      ctx.setTransform(scale * dpr, 0, 0, scale * dpr, 0, 0);
      drawObjects(ctx, scene, translate(40 * Math.cos(turn), 40 * Math.sin(turn)), scale, new Map(), base(ctx, scene));
      if (now - start < seconds * 1000) requestAnimationFrame(frame);
      else done();
    };
    requestAnimationFrame(frame);
  });
  canvas.remove();

  const stats = frameStats(times);
  const passed = stats.fps >= 30;
  const report = [
    `editor drag: ${PATHS} paths, ${selected.length} selected, window ${w} x ${h} px, dpr ${dpr}`,
    `building the paths: ${buildMs.toFixed(1)} ms`,
    `frames ${stats.frames}, fps ${stats.fps.toFixed(1)}, p99 ${stats.p99Ms.toFixed(1)} ms, slower than 1/30 s: ${stats.slow}`,
    `verdict (at least 30 fps): ${passed ? "PASS" : "FAIL"}`,
  ].join("\n");
  return { report, passed };
}
