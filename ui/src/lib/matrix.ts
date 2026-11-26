// Affine matrices of the drawing, `[a, b, c, d, e, f]` as in SVG and in the core: a point (x, y)
// goes to (a x + c y + e, b x + d y + f). The y axis points down, as in the drawing.

export type Matrix = [number, number, number, number, number, number];
/** `[x0, y0, x1, y1]`, in mm. */
export type Box = [number, number, number, number];

export const IDENTITY: Matrix = [1, 0, 0, 1, 0, 0];

export function apply([a, b, c, d, e, f]: Matrix, [x, y]: [number, number]): [number, number] {
  return [a * x + c * y + e, b * x + d * y + f];
}

/** `m` after `n`: the point goes through `n` first. */
export function multiply(m: Matrix, n: Matrix): Matrix {
  const [a, b, c, d, e, f] = m;
  const [p, q, r, s, t, u] = n;
  return [a * p + c * q, b * p + d * q, a * r + c * s, b * r + d * s, a * t + c * u + e, b * t + d * u + f];
}

export function translate(dx: number, dy: number): Matrix {
  return [1, 0, 0, 1, dx, dy];
}

/** Scales by (sx, sy) and keeps the point (cx, cy) where it is. A negative factor mirrors. */
export function scaleAbout(sx: number, sy: number, cx: number, cy: number): Matrix {
  return [sx, 0, 0, sy, cx - sx * cx, cy - sy * cy];
}

/** Turns by `angle` radians about (cx, cy); with y down a positive angle turns clockwise on the screen. */
export function rotateAbout(angle: number, cx: number, cy: number): Matrix {
  const cos = Math.cos(angle);
  const sin = Math.sin(angle);
  return [cos, sin, -sin, cos, cx - cos * cx + sin * cy, cy - sin * cx - cos * cy];
}

export function invert([a, b, c, d, e, f]: Matrix): Matrix | null {
  const det = a * d - b * c;
  if (Math.abs(det) < 1e-12) return null;
  return [d / det, -b / det, -c / det, a / det, (c * f - d * e) / det, (b * e - a * f) / det];
}

/** The smallest box around the corners of `box` after the matrix. */
export function boundsAfter(box: Box, m: Matrix): Box {
  const [x0, y0, x1, y1] = box;
  const corners = [apply(m, [x0, y0]), apply(m, [x1, y0]), apply(m, [x1, y1]), apply(m, [x0, y1])];
  const xs = corners.map((p) => p[0]);
  const ys = corners.map((p) => p[1]);
  return [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
}

/** The box around all the boxes, or null for none. */
export function union(boxes: Box[]): Box | null {
  if (boxes.length === 0) return null;
  return boxes.reduce((u, b) => [Math.min(u[0], b[0]), Math.min(u[1], b[1]), Math.max(u[2], b[2]), Math.max(u[3], b[3])]);
}
