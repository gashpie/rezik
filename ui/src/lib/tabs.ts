// The tabs of the mill on the drawing: where they are, and the place on an outline for a new one.

import { objectsInOrder, type DocumentState, type ObjectView } from "./document";
import { WITH_TABS } from "./layers";
import { apply } from "./matrix";

type Point = [number, number];

/** A tab in mm of the drawing, on the outline of its object. */
export interface Tab {
  object: number;
  at: Point;
}

const distance = (a: Point, b: Point) => Math.hypot(a[0] - b[0], a[1] - b[1]);

/** The objects that can have tabs: those with a closed shape on a layer that the mill cuts along an outline. */
export function canHaveTabs(state: DocumentState): ObjectView[] {
  const layers = new Set(state.layers.filter(({ mill }) => mill?.enabled && WITH_TABS.includes(mill.operation)).map(({ id }) => id));
  return objectsInOrder(state).filter((object) => layers.has(object.layer) && object.paths.some((path) => path.closed));
}

/** All the tabs: of an object those placed by hand, or else the ones that the core placed on its own. */
export function allTabs(state: DocumentState, automatic: Tab[]): Tab[] {
  return canHaveTabs(state).flatMap((object) =>
    object.tabs?.map((at) => ({ object: object.id, at: apply(object.transform, at) })) ?? automatic.filter((tab) => tab.object === object.id),
  );
}

/** The tab nearest to a point, if it is within `reach` mm. */
export function tabAt(tabs: Tab[], at: Point, reach: number): Tab | null {
  let best: Tab | null = null;
  for (const tab of tabs) {
    if (distance(tab.at, at) <= Math.min(reach, best === null ? Infinity : distance(best.at, at))) best = tab;
  }
  return best;
}

/** The place on the closed outlines of the objects nearest to a point, if it is within `reach` mm. */
export function onOutline(objects: ObjectView[], at: Point, reach = Infinity): Tab | null {
  let best: Tab | null = null;
  let far = reach;
  for (const object of objects) {
    for (const path of object.paths.filter((path) => path.closed)) {
      const points = path.points.map((point) => apply(object.transform, point));
      points.forEach((a, k) => {
        const b = points[(k + 1) % points.length];
        const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
        const length = dx * dx + dy * dy;
        const t = length === 0 ? 0 : Math.min(1, Math.max(0, ((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / length));
        const place: Point = [a[0] + dx * t, a[1] + dy * t];
        if (distance(place, at) <= far) {
          far = distance(place, at);
          best = { object: object.id, at: place };
        }
      });
    }
  }
  return best;
}
