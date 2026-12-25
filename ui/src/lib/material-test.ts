// The tests of a material on a laser: a grid of squares with other values each, and a square to measure the kerf.
import type { Kind } from "./document";
import type { Values } from "./materials";
import { number } from "./settings";

export type What = Kind["type"];
type Range = { from: number; to: number; count: number };

/** What the core makes a grid of; see `material_test.rs`. */
export interface GridTest {
  what: What;
  power: Range;
  feed: Range;
  width: number;
  height: number;
  passes: number;
  gap: number;
  lines_per_mm: number;
  mark_power: number;
  mark_feed: number;
}

/** The grid as it will lie: the powers from the left, the speeds from the bottom, and its size in mm. */
export interface GridView {
  powers: number[];
  feeds: number[];
  size: number;
  width: number;
  height: number;
}

export interface KerfTest {
  side: number;
  power_percent: number;
  feed: number;
  passes: number;
}

/** What is typed for a grid. */
export const GRID_FORM = {
  powerFrom: "20", powerTo: "100", powers: "5", feedFrom: "300", feedTo: "1500", feeds: "5",
  width: "80", height: "80", passes: "1", gap: "0.1", lines: "10", markPower: "20", markFeed: "1500",
};
export type GridForm = typeof GRID_FORM;

export function gridTest(what: What, form: GridForm): GridTest {
  return {
    what,
    power: { from: number(form.powerFrom), to: number(form.powerTo), count: number(form.powers) },
    feed: { from: number(form.feedFrom), to: number(form.feedTo), count: number(form.feeds) },
    width: number(form.width), height: number(form.height), passes: number(form.passes),
    gap: number(form.gap), lines_per_mm: number(form.lines), mark_power: number(form.markPower), mark_feed: number(form.markFeed),
  };
}

/** What a square says to a material. A cut keeps the kerf that the material had. */
export function valuesOfSquare({ what, passes, gap, lines_per_mm }: GridTest, power_percent: number, feed: number, kerf = 0): Values {
  const own = what === "cut" ? { kerf } : what === "fill" ? { gap } : { lines_per_mm };
  return { power_percent, feed, passes, ...own };
}

/** The widest kerf that a measure may mean, in mm: more is a slip of the ruler. */
const WIDEST = 2;

/** How wide the beam burned, when a square cut along its lines has this side; null when that cannot be. */
export function kerfOf(drawn: number, measured: number): number | null {
  const kerf = Math.round((drawn - measured) * 1000) / 1000;
  return kerf >= 0 && kerf <= WIDEST ? kerf : null;
}
