// The canvas experiment: every renderer draws every scene through every scripted movement,
// and the frames are timed. It runs in the window of the real application.
import { renderers, type Renderer, type Size } from "./renderers";
import { makeScene, type Scene } from "./scene";
import { frameStats } from "./stats";
import { type Phase, scriptedView } from "./view";

export interface Row {
  scene: string;
  renderer: string;
  phase: Phase;
  frames: number;
  fps: number;
  p99Ms: number;
  slow: number;
  /** The time of the drawing calls themselves, on average. */
  drawMs: number;
}

export interface Environment {
  userAgent: string;
  canvas: string;
  devicePixelRatio: number;
  /** The display's refresh rate, which is the ceiling of the frames per second. */
  refreshHz: number;
  secondsPerPhase: number;
  /** Every frame waits until the canvas has really been painted. */
  flush: boolean;
}

export interface Verdict {
  pass: boolean;
  best: string | null;
}

export interface BenchResult {
  environment: Environment;
  rows: Row[];
  verdict: Verdict;
}

const PHASES: Phase[] = ["pan", "zoom", "panzoom"];
/** The frames of the first second of a phase are thrown away. */
const WARMUP_SECONDS = 1;
const REQUIRED_FPS = 30;

/** Draws the scripted movement of one phase and returns the times of the frames. */
function play(
  canvas: HTMLCanvasElement,
  renderer: Renderer,
  scene: Scene,
  phase: Phase,
  seconds: number,
  flush: boolean,
): Promise<{ times: number[]; drawMs: number }> {
  const ctx = canvas.getContext("2d")!;
  const dpr = window.devicePixelRatio;
  const size: Size = { width: canvas.width / dpr, height: canvas.height / dpr, dpr };
  return new Promise((resolve) => {
    let start = -1;
    let drawn = 0;
    const times: number[] = [];
    const step = (now: number) => {
      if (start < 0) start = now;
      const elapsed = (now - start) / 1000;
      const before = performance.now();
      renderer.draw(ctx, scene, scriptedView(phase, elapsed, scene, size), size);
      // A browser may only record the drawing calls and paint later, so that the frames
      // look faster than they are. Reading one pixel back makes it paint now.
      if (flush) ctx.getImageData(0, 0, 1, 1);
      if (elapsed >= WARMUP_SECONDS) {
        times.push(now);
        drawn += performance.now() - before;
      }
      if (elapsed >= WARMUP_SECONDS + seconds) {
        resolve({ times, drawMs: drawn / times.length });
      } else {
        requestAnimationFrame(step);
      }
    };
    requestAnimationFrame(step);
  });
}

/** The refresh rate of the display, from the median time between idle frames. */
async function refreshRate(): Promise<number> {
  const times: number[] = [];
  await new Promise<void>((resolve) => {
    const step = (now: number) => {
      times.push(now);
      if (times.length > 40) resolve();
      else requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  });
  const intervals = times.slice(1).map((time, i) => time - times[i]).sort((a, b) => a - b);
  return 1000 / intervals[Math.floor(intervals.length / 2)];
}

/**
 * Passes when one renderer keeps at least 30 frames per second in every phase of scene S1.
 * Of those, the best is the one whose slowest phase is the fastest.
 */
export function judge(rows: Row[]): Verdict {
  let best: string | null = null;
  let bestSlowest = 0;
  for (const name of new Set(rows.map((row) => row.renderer))) {
    const own = rows.filter((row) => row.scene === "S1" && row.renderer === name);
    const slowest = Math.min(...own.map((row) => row.fps));
    if (own.length === PHASES.length && slowest >= REQUIRED_FPS && slowest > bestSlowest) {
      best = name;
      bestSlowest = slowest;
    }
  }
  return { pass: best !== null, best };
}

/** The two scenes: S1 decides, S2 is heavier and only informs. */
function scenes(): [string, Scene][] {
  return [
    ["S1", makeScene({ paths: 10_000, points: 20, layers: 5, seed: 1 })],
    ["S2", makeScene({ paths: 10_000, points: 100, layers: 5, seed: 1 })],
  ];
}

export async function runBench(
  canvas: HTMLCanvasElement,
  secondsPerPhase: number,
  flush: boolean,
  progress: (label: string) => void = () => {},
): Promise<BenchResult> {
  const rows: Row[] = [];
  for (const [sceneName, scene] of scenes()) {
    for (const renderer of renderers) {
      renderer.prepare(scene);
      for (const phase of PHASES) {
        progress(`${sceneName} ${renderer.name} ${phase}`);
        const { times, drawMs } = await play(
          canvas,
          renderer,
          scene,
          phase,
          secondsPerPhase,
          flush,
        );
        const stats = frameStats(times);
        rows.push({
          scene: sceneName,
          renderer: renderer.name,
          phase,
          frames: stats.frames,
          fps: stats.fps,
          p99Ms: stats.p99Ms,
          slow: stats.slow,
          drawMs,
        });
      }
    }
  }
  return {
    environment: {
      userAgent: navigator.userAgent,
      canvas: `${canvas.width}x${canvas.height}`,
      devicePixelRatio: window.devicePixelRatio,
      refreshHz: await refreshRate(),
      secondsPerPhase,
      flush,
    },
    rows,
    verdict: judge(rows),
  };
}

/** Runs the experiment on a canvas that covers the whole window, and removes it again. */
export async function runBenchFullWindow(
  secondsPerPhase: number,
  flush: boolean,
  progress?: (label: string) => void,
): Promise<BenchResult> {
  const canvas = document.createElement("canvas");
  canvas.style.cssText = "position:fixed;inset:0;width:100vw;height:100vh;z-index:10;background:#fff";
  canvas.width = Math.round(window.innerWidth * window.devicePixelRatio);
  canvas.height = Math.round(window.innerHeight * window.devicePixelRatio);
  document.body.append(canvas);
  try {
    return await runBench(canvas, secondsPerPhase, flush, progress);
  } finally {
    canvas.remove();
  }
}

const pad = (text: string | number, width: number) => String(text).padEnd(width);

/** The result as plain text, to be copied into the notes of the experiment. */
export function formatReport(result: BenchResult): string {
  const { environment: env, rows, verdict } = result;
  const lines = [
    "Vojeto E1 canvas benchmark",
    `user agent: ${env.userAgent}`,
    `canvas: ${env.canvas} px, devicePixelRatio ${env.devicePixelRatio}, display about ${env.refreshHz.toFixed(0)} Hz`,
    `seconds per phase: ${env.secondsPerPhase}, frame flush: ${env.flush ? "yes" : "no"}`,
    "",
    `${pad("scene", 6)}${pad("renderer", 10)}${pad("phase", 9)}${pad("frames", 8)}${pad("fps", 8)}${pad("p99 ms", 8)}${pad(">33 ms", 8)}draw ms`,
  ];
  for (const row of rows) {
    lines.push(
      `${pad(row.scene, 6)}${pad(row.renderer, 10)}${pad(row.phase, 9)}${pad(row.frames, 8)}${pad(row.fps.toFixed(1), 8)}${pad(row.p99Ms.toFixed(1), 8)}${pad(row.slow, 8)}${row.drawMs.toFixed(1)}`,
    );
  }
  lines.push(
    "",
    `verdict (S1, at least ${REQUIRED_FPS} fps in pan, zoom and panzoom): ${verdict.pass ? `PASS, best renderer ${verdict.best}` : "FAIL"}`,
  );
  return lines.join("\n");
}
