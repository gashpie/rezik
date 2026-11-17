// The scripted movement of the view during the benchmark, so that every run does the same.
import type { Scene } from "./scene";

export type Phase = "pan" | "zoom" | "panzoom";

/** A point of the scene at (x, y) px is drawn at world * scale + (x, y). */
export interface View {
  scale: number;
  x: number;
  y: number;
}

export interface Viewport {
  width: number;
  height: number;
}

/** Seconds of one turn of the movement. */
const PERIOD = 5;

export function scriptedView(
  phase: Phase,
  seconds: number,
  scene: Scene,
  viewport: Viewport,
): View {
  const angle = (2 * Math.PI * seconds) / PERIOD;
  // Zoom: the scale goes smoothly between 0.5 and 4 and back.
  const scale = phase === "pan" ? 1 : 0.5 * 8 ** ((1 + Math.sin(angle)) / 2);
  // Pan: the centre of the view runs round a circle (an ellipse) in the scene.
  const turn = phase === "zoom" ? 0 : 0.4;
  const cx = scene.width / 2 + turn * scene.width * Math.cos(angle);
  const cy = scene.height / 2 + turn * scene.height * Math.sin(angle);
  return {
    scale,
    x: viewport.width / 2 - cx * scale,
    y: viewport.height / 2 - cy * scale,
  };
}
