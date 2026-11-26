// The calibration guide: what the core gives it, and how one of its pictures is drawn.
import type { MachineSettings } from "./protocol";

/** How the test pattern lies on the table next to the screen; see `post::calibrate::Seen` of the core. */
export interface Seen {
  swapped: boolean;
  mirrored_x: boolean;
  mirrored_y: boolean;
}

/** A point (x, y) of the pattern is drawn at (a x + b y, c x + d y). */
export type PictureMatrix = [number, number, number, number];

export interface Pattern {
  /** The `d` of an SVG path, in mm. */
  path: string;
  /** The sides of its rectangle, in mm. */
  long: number;
  short: number;
  pictures: { seen: Seen; matrix: PictureMatrix }[];
}

/** The part of the settings that the calibration computes. */
export interface Profile {
  swap_xy: boolean;
  invert_x: boolean;
  invert_y: boolean;
  scale_x: number;
  scale_y: number;
  power_max: number;
}

export function profileOf(settings: MachineSettings): Profile {
  const { swap_xy, invert_x, invert_y, scale_x, scale_y, power_max } = settings;
  return { swap_xy, invert_x, invert_y, scale_x, scale_y, power_max };
}

/** The `transform` of SVG for a picture: SVG lists a matrix by columns. */
export function svgMatrix([a, b, c, d]: PictureMatrix): string {
  return `matrix(${a} ${c} ${b} ${d} 0 0)`;
}

/**
 * The `viewBox` in which every picture has the same scale and the origin (where the head stood)
 * at the same place: a square around the origin that holds the pattern whichever way it lies.
 */
export function pictureBox(long: number, short: number, margin = 8): string {
  const reach = Math.max(long, short) + margin;
  return `${-reach} ${-reach} ${2 * reach} ${2 * reach}`;
}
