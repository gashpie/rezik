// The settings of the layers of a drawing and what is made of them for the planner of the core.

export interface LayerSetting {
  /** A layer is cut only when the user has switched it on. */
  enabled: boolean;
  /** 0 to 100, of the full power of the machine. */
  power_percent: number;
  /** In mm/min. */
  feed: number;
  passes: number;
}

/** The shape of an operation in `cam.plan`, the same as in `operations.json` of the core. */
export interface Operation {
  layer: string;
  operation: "cut";
  power_percent: number;
  feed: number;
  passes: number;
}

export type Field = "power_percent" | "feed" | "passes";

/** Off, and a low power: the first thing a user does with a new drawing must not burn it. */
export const DEFAULT_SETTING: LayerSetting = { enabled: false, power_percent: 10, feed: 600, passes: 1 };

/** The fields that are not usable: power outside 0 to 100, feed that is not positive, passes that are not a whole number of at least 1. */
export function invalidFields(setting: LayerSetting): Field[] {
  const bad: Field[] = [];
  if (!(Number.isFinite(setting.power_percent) && setting.power_percent >= 0 && setting.power_percent <= 100)) {
    bad.push("power_percent");
  }
  if (!(Number.isFinite(setting.feed) && setting.feed > 0)) bad.push("feed");
  if (!(Number.isInteger(setting.passes) && setting.passes >= 1)) bad.push("passes");
  return bad;
}

type Settings = Record<string, LayerSetting>;

/** One operation for every layer that is switched on, in the order of the layers. */
export function operationsOf(layers: string[], settings: Settings): Operation[] {
  return layers
    .filter((id) => settings[id]?.enabled)
    .map((id) => {
      const { power_percent, feed, passes } = settings[id];
      return { layer: id, operation: "cut", power_percent, feed, passes };
    });
}

/** Something would be cut, and every layer that would be cut is valid. */
export function cutIsPossible(layers: string[], settings: Settings): boolean {
  const on = layers.filter((id) => settings[id]?.enabled);
  return on.length > 0 && on.every((id) => invalidFields(settings[id]).length === 0);
}

/** Says whether a job that was sent is still the job of the drawing and settings on the screen. */
export function jobKey(svg: string, operations: Operation[]): string {
  return JSON.stringify([svg, operations]);
}
