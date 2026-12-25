// Cutting around a print: the marks around the drawing, and where the head should find the next one on the sheet.
import type { ObjectView } from "./document";
import type { Corner } from "./settings";

export type Place = [number, number];

/** The least margin in mm: a mark reaches 4 mm into it. */
export const LEAST_MARGIN = 5;

/** The marks in the drawing, always as: left and right at the smaller y (the top of the screen), left and right at the larger y. */
export function marksOf(objects: ObjectView[], margin: number): Place[] | null {
  const bounds = objects.flatMap((object) => (object.bounds === null ? [] : [object.bounds]));
  if (bounds.length === 0 || !(margin >= LEAST_MARGIN)) return null;
  const edge = (k: number, of: (...values: number[]) => number) => bounds.reduce((far, b) => of(far, b[k]!), bounds[0]![k]!);
  const [x0, y0, x1, y1] = [edge(0, Math.min) - margin, edge(1, Math.min) - margin, edge(2, Math.max) + margin, edge(3, Math.max) + margin];
  return [[x0, y0], [x1, y0], [x0, y1], [x1, y1]];
}

/** The mark at the corner that the plotter counts from. They are found in the order `first ^ 0` to `first ^ 3`: along x, along y, the opposite one. */
export const firstMark = (corner: Corner) => (corner.bottom ? 2 : 0) + (corner.right ? 1 : 0);

const less = (a: Place, b: Place): Place => [a[0] - b[0], a[1] - b[1]];
const more = (a: Place, b: Place): Place => [a[0] + b[0], a[1] + b[1]];

/**
 * Where the next mark should be, in mm from the origin of the plotter, by those that were found, in their order. The first
 * is at the origin; the second as it was drawn; the third as the sheet is turned; the last closes the parallelogram.
 */
export function expected(marks: Place[], first: number, found: Place[]): Place {
  const [a, b, c] = found;
  if (a === undefined) return [0, 0];
  const drawn = (n: number) => less(marks[first ^ n]!, marks[first]!);
  if (b === undefined) return more(a, drawn(1));
  if (c === undefined) {
    const [dx, dy] = less(b, a);
    const along = drawn(1)[0];
    const [x, y] = drawn(2);
    return more(a, [(dx * x - dy * y) / along, (dy * x + dx * y) / along]);
  }
  return less(more(b, c), a);
}

/** The found marks in the order of `marksOf`, as the core takes them. */
export const inOrder = (first: number, found: Place[]): Place[] => found.map((_, k) => found[first ^ k]!);

/** How far, in mm, each of the four marks is from the closest sheet that is only turned, stretched and skewed. */
export function misfit([a, b, c, d]: Place[]): number {
  return a && b && c && d ? Math.hypot(a[0] - b[0] - c[0] + d[0], a[1] - b[1] - c[1] + d[1]) / 4 : 0;
}

/** The place of the drawing at the origin of the plotter, as the core lays the job (`cam::sheet`), or about there until all marks are found. */
export function originOf(marks: Place[], first: number, found: Place[]): Place {
  if (found.length < 4) return less(marks[first]!, found[0] ?? [0, 0]);
  const middle = (places: Place[]): Place => [0, 1].map((k) => places.reduce((sum, p) => sum + p[k as 0 | 1], 0) / 4) as Place;
  return less(middle(marks), middle(found));
}
