// Whether the settings of the layers make a job that can be cut.
import type { Cut, DocumentState, Kind } from "./document";

export type Field = "power_percent" | "feed" | "passes" | "gap" | "angle" | "lines_per_mm" | "overscan";

/** The kind of a layer with the settings that a new one starts with. */
export function defaultKind(type: Kind["type"]): Kind {
  if (type === "fill") return { type, gap: 0.1, angle: 0 };
  if (type === "engrave") return { type, lines_per_mm: 10, shading: "dither", overscan: 2.5 };
  return { type };
}

export function kindOf(cut: Cut): Kind {
  return cut.kind ?? { type: "cut" };
}

/**
 * The fields that are not usable: power outside 0 to 100, feed that is not positive, passes that are
 * not a whole number of at least 1; a gap or lines per mm that are not above zero, an angle that is
 * not a number, an overscan below zero.
 */
export function invalidFields(cut: Cut): Field[] {
  const bad: Field[] = [];
  if (!(Number.isFinite(cut.power_percent) && cut.power_percent >= 0 && cut.power_percent <= 100)) {
    bad.push("power_percent");
  }
  if (!(Number.isFinite(cut.feed) && cut.feed > 0)) bad.push("feed");
  if (!(Number.isInteger(cut.passes) && cut.passes >= 1)) bad.push("passes");
  const kind = kindOf(cut);
  if (kind.type === "fill") {
    if (!(Number.isFinite(kind.gap) && kind.gap > 0)) bad.push("gap");
    if (!Number.isFinite(kind.angle)) bad.push("angle");
  }
  if (kind.type === "engrave") {
    if (!(Number.isFinite(kind.lines_per_mm) && kind.lines_per_mm > 0)) bad.push("lines_per_mm");
    if (!(Number.isFinite(kind.overscan) && kind.overscan >= 0)) bad.push("overscan");
  }
  return bad;
}

/**
 * Something would be done (a layer that is on and has objects of its kind: images for an
 * engraving, curves for a cut or a fill), and every layer that would do something is valid.
 */
export function cutIsPossible(state: DocumentState | null): boolean {
  if (state === null) return false;
  const withImages = new Set<number>();
  const withCurves = new Set<number>();
  for (const object of state.objects.values()) {
    (object.image ? withImages : withCurves).add(object.layer);
  }
  const working = state.layers.filter(
    (layer) => layer.cut.enabled && (kindOf(layer.cut).type === "engrave" ? withImages : withCurves).has(layer.id),
  );
  return working.length > 0 && working.every((layer) => invalidFields(layer.cut).length === 0);
}
