import { describe, expect, it } from "vitest";
import { type BenchResult, type Row, formatReport, judge } from "./run";

const result: BenchResult = {
  environment: {
    userAgent: "Mozilla/5.0 AppleWebKit/605.1.15",
    canvas: "1920x1080",
    devicePixelRatio: 1,
    refreshHz: 60,
    secondsPerPhase: 5,
    flush: true,
  },
  rows: [
    { scene: "S1", renderer: "naive", phase: "pan", frames: 100, fps: 41.2, p99Ms: 30, slow: 3, drawMs: 12.5 },
    { scene: "S1", renderer: "path2d", phase: "zoom", frames: 300, fps: 59.9, p99Ms: 17, slow: 0, drawMs: 2.1 },
  ],
  verdict: { pass: true, best: "path2d" },
};

describe("formatReport", () => {
  it("lists the environment, every row and the verdict", () => {
    const text = formatReport(result);

    expect(text).toContain("AppleWebKit/605.1.15");
    expect(text).toContain("1920x1080");
    expect(text).toContain("naive");
    expect(text).toContain("path2d");
    expect(text).toContain("41.2");
    expect(text).toContain("PASS");
  });

  it("says FAIL when no renderer passes", () => {
    const text = formatReport({ ...result, verdict: { pass: false, best: null } });

    expect(text).toContain("FAIL");
  });
});

function row(renderer: string, phase: Row["phase"], fps: number, scene = "S1"): Row {
  return { scene, renderer, phase, frames: 100, fps, p99Ms: 20, slow: 0, drawMs: 3 };
}

describe("judge", () => {
  it("passes when one renderer keeps 30 fps in all three phases of scene S1", () => {
    const rows = [
      row("naive", "pan", 12),
      row("naive", "zoom", 9),
      row("naive", "panzoom", 8),
      row("path2d", "pan", 58),
      row("path2d", "zoom", 41),
      row("path2d", "panzoom", 35),
    ];

    expect(judge(rows)).toEqual({ pass: true, best: "path2d" });
  });

  it("picks the renderer whose slowest phase is the fastest", () => {
    const rows = [
      row("batched", "pan", 60),
      row("batched", "zoom", 31),
      row("batched", "panzoom", 30),
      row("path2d", "pan", 40),
      row("path2d", "zoom", 45),
      row("path2d", "panzoom", 42),
    ];

    expect(judge(rows).best).toBe("path2d");
  });

  it("fails when every renderer is under 30 fps in some phase", () => {
    const rows = [row("naive", "pan", 60), row("naive", "zoom", 29.9), row("naive", "panzoom", 60)];

    expect(judge(rows)).toEqual({ pass: false, best: null });
  });

  it("ignores the informative scene S2", () => {
    const rows = [
      row("naive", "pan", 5, "S2"),
      row("naive", "zoom", 5, "S2"),
      row("naive", "panzoom", 5, "S2"),
    ];

    expect(judge(rows).pass).toBe(false);
  });
});
