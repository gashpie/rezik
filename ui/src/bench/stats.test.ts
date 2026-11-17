import { describe, expect, it } from "vitest";
import { frameStats } from "./stats";

/** Timestamps of `n` frames, `interval` ms apart. */
function frames(n: number, interval: number): number[] {
  return Array.from({ length: n }, (_, i) => 1000 + i * interval);
}

describe("frameStats", () => {
  it("measures a steady 60 frames per second", () => {
    const stats = frameStats(frames(301, 1000 / 60));

    expect(stats.fps).toBeCloseTo(60, 1);
    expect(stats.p99Ms).toBeCloseTo(16.67, 1);
    expect(stats.slow).toBe(0);
  });

  it("shows a stall: fewer frames per second and one slow frame", () => {
    const times = frames(301, 1000 / 60);
    for (let i = 150; i < times.length; i++) times[i] += 100;

    const stats = frameStats(times);

    expect(stats.slow).toBe(1);
    expect(stats.fps).toBeLessThan(60);
  });

  it("shows in the 99th percentile when more than 1 % of the frames stall", () => {
    const times = frames(301, 1000 / 60);
    for (const stall of [30, 80, 130, 180, 230]) {
      for (let i = stall; i < times.length; i++) times[i] += 100;
    }

    expect(frameStats(times).p99Ms).toBeGreaterThan(100);
  });

  it("counts a frame as slow when it takes more than 1/30 s", () => {
    expect(frameStats([0, 34, 68]).slow).toBe(2);
    expect(frameStats([0, 33, 66]).slow).toBe(0);
  });

  it("does not divide by zero for fewer than two frames", () => {
    expect(frameStats([])).toEqual({ frames: 0, fps: 0, p99Ms: 0, slow: 0 });
    expect(frameStats([5]).fps).toBe(0);
  });
});
