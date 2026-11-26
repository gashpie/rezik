// Whether the settings of the layers make a job that can be cut.
import type { Cut, DocumentState } from "./document";

export type Field = "power_percent" | "feed" | "passes";

/** The fields that are not usable: power outside 0 to 100, feed that is not positive, passes that are not a whole number of at least 1. */
export function invalidFields(cut: Cut): Field[] {
  const bad: Field[] = [];
  if (!(Number.isFinite(cut.power_percent) && cut.power_percent >= 0 && cut.power_percent <= 100)) {
    bad.push("power_percent");
  }
  if (!(Number.isFinite(cut.feed) && cut.feed > 0)) bad.push("feed");
  if (!(Number.isInteger(cut.passes) && cut.passes >= 1)) bad.push("passes");
  return bad;
}

/** Something would be cut (a layer that is on and has objects), and every layer that would be cut is valid. */
export function cutIsPossible(state: DocumentState | null): boolean {
  if (state === null) return false;
  const used = new Set([...state.objects.values()].map((object) => object.layer));
  const cut = state.layers.filter((layer) => layer.cut.enabled && used.has(layer.id));
  return cut.length > 0 && cut.every((layer) => invalidFields(layer.cut).length === 0);
}
