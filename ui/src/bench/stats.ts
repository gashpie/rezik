export interface FrameStats {
  frames: number;
  fps: number;
  /** The frame time that 99 % of the frames stay under. */
  p99Ms: number;
  /** Frames that took longer than 1/30 s. */
  slow: number;
}

const SLOW_MS = 1000 / 30;

/** Statistics of the timestamps (in ms) of the frames, as `requestAnimationFrame` gives them. */
export function frameStats(times: number[]): FrameStats {
  if (times.length < 2) {
    return { frames: times.length, fps: 0, p99Ms: 0, slow: 0 };
  }
  const intervals = times.slice(1).map((time, i) => time - times[i]);
  const sorted = [...intervals].sort((a, b) => a - b);
  const seconds = (times[times.length - 1] - times[0]) / 1000;
  return {
    frames: times.length,
    fps: intervals.length / seconds,
    p99Ms: sorted[Math.ceil(0.99 * sorted.length) - 1],
    slow: intervals.filter((interval) => interval > SLOW_MS).length,
  };
}
