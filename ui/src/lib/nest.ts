// What the user sets for a nesting: the material, the gaps, the number of pieces and how the parts may turn.
import type { DocumentState } from "./document";
import type { Box } from "./matrix";
import type { Kind, Tool } from "./protocol";
import type { Corner } from "./settings";

export type Turn = "not" | "half" | "quarter" | "freely";

/** What is made small: the rectangle around the layout, or its length, for a roll that is cut off behind it. */
export type Goal = "area" | "length";

export interface Nesting {
  /** The size across the direction in which the layout grows, in mm. */
  width: number;
  /** The size along it, or null for a roll. */
  length: number | null;
  /** Kept free along the edge of the material, and between two parts, in mm. */
  edge: number;
  gap: number;
  pieces: number;
  turn: Turn;
  goal: Goal;
  /** Everything stays together, as one part. */
  together: boolean;
  /** How long a better layout is looked for, in s. */
  seconds: number;
}

export type NestingField = "width" | "length" | "edge" | "gap" | "pieces" | "seconds";

export const DEFAULT_NESTING: Nesting = {
  width: 300, length: null, edge: 5, gap: 2, pieces: 1, turn: "quarter", goal: "area", together: false, seconds: 10,
};

/**
 * The fields that are not usable: a size, a time or a number of pieces that is not above zero, an edge that leaves
 * nothing of the material, a gap below the least one.
 */
export function invalidNesting(nesting: Nesting, leastGap = 0): NestingField[] {
  const bad: NestingField[] = [];
  const above = (value: number) => Number.isFinite(value) && value > 0;
  if (!above(nesting.width)) bad.push("width");
  if (nesting.length !== null && !above(nesting.length)) bad.push("length");
  const smaller = Math.min(nesting.width, nesting.length ?? Infinity);
  if (!(Number.isFinite(nesting.edge) && nesting.edge >= 0) || 2 * nesting.edge >= smaller) bad.push("edge");
  if (!(Number.isFinite(nesting.gap) && nesting.gap >= leastGap)) bad.push("gap");
  if (!(Number.isInteger(nesting.pieces) && nesting.pieces > 0)) bad.push("pieces");
  if (!above(nesting.seconds) || nesting.seconds > 3600) bad.push("seconds");
  return bad;
}

/**
 * The least gap between two parts, in mm. A mill needs the width of its widest tool that cuts around parts, or it
 * would cut into the neighbour; the other machines need none.
 */
export function leastGap(state: DocumentState | null, machine: Kind, tools: Tool[]): number {
  if (state === null || machine !== "grbl-mill") return 0;
  const around = state.layers.filter(({ mill }) => mill.enabled && (mill.operation === "outside" || mill.operation === "on"));
  return Math.max(0, ...around.map(({ mill }) => tools.find((tool) => tool.number === mill.tool)?.diameter ?? 0));
}

/** The material on the canvas, with its `corner` at the point where the head starts (y grows down). A roll goes on without an end. */
export function materialBox(nesting: Nesting, along: "x" | "y", corner: Corner, [x, y]: [number, number]): Box {
  const length = nesting.length ?? 1e5;
  const [w, h] = along === "x" ? [length, nesting.width] : [nesting.width, length];
  const [x0, y0] = [corner.right ? x - w : x, corner.bottom ? y - h : y];
  return [x0, y0, x0 + w, y0 + h];
}

const key = (machine: Kind) => `nesting-${machine}`;

/** The nesting that was used last with this kind of machine, on this computer. */
export function keptNesting(machine: Kind): Nesting {
  // A plotter cuts from a roll.
  const usual: Nesting = { ...DEFAULT_NESTING, goal: machine === "hpgl-plotter" ? "length" : "area" };
  try {
    const kept = { ...usual, ...JSON.parse(globalThis.localStorage?.getItem(key(machine)) ?? "{}") } as Nesting;
    // The text could be of another version or damaged.
    const turns: Turn[] = ["not", "half", "quarter", "freely"];
    if (invalidNesting(kept).length === 0 && turns.includes(kept.turn) && ["area", "length"].includes(kept.goal) && typeof kept.together === "boolean") return kept;
  } catch {
    // As if nothing was kept.
  }
  return usual;
}

export function keepNesting(machine: Kind, nesting: Nesting): void {
  globalThis.localStorage?.setItem(key(machine), JSON.stringify(nesting));
}
