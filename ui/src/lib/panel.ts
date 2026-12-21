// The values of the panel of a selection: place, size and angle in mm and degrees, and the matrix
// that a new value makes.
import { multiply, rotateAbout, scaleAbout, translate, type Box, type Matrix } from "./matrix";

export interface Frame {
  x: number;
  y: number;
  width: number;
  height: number;
}

/**
 * The place is that of the bottom-left corner, with y up from the origin as the rulers count. The
 * document has y down, as SVG, so that corner is (x0, y1) and its y is -y1.
 */
export function frameOf([x0, y0, x1, y1]: Box): Frame {
  return { x: x0, y: -y1 || 0, width: x1 - x0, height: y1 - y0 };
}

/**
 * The matrix that gives the box a new place or size. A size is taken from the bottom-left corner;
 * `keepRatio` makes a new width change the height alike, and the other way round. A size of zero
 * or below, or a value that is not a number, gives null.
 */
export function reframe(box: Box, patch: Partial<Frame>, keepRatio: boolean): Matrix | null {
  const frame = frameOf(box);
  if (Object.values(patch).some((v) => !Number.isFinite(v))) return null;
  let sx = patch.width === undefined ? 1 : patch.width / frame.width;
  let sy = patch.height === undefined ? 1 : patch.height / frame.height;
  if (keepRatio) {
    if (patch.width !== undefined) sy = sx;
    else if (patch.height !== undefined) sx = sy;
  }
  if (!(sx > 0 && sy > 0)) return null;
  const scaled = scaleAbout(sx, sy, frame.x, -frame.y);
  const x = patch.x ?? frame.x;
  const y = patch.y ?? frame.y;
  return multiply(translate(x - frame.x, -(y - frame.y)), scaled);
}

/** The turn of a matrix in degrees, from -180 to 180. */
export function angleOf([a, b]: Matrix): number {
  return (Math.atan2(b, a) * 180) / Math.PI;
}

/** The turn about the centre of the box from the angle `current` to `target`, in degrees. */
export function turnTo(box: Box, current: number, target: number): Matrix {
  return rotateAbout(((target - current) * Math.PI) / 180, (box[0] + box[2]) / 2, (box[1] + box[3]) / 2);
}
