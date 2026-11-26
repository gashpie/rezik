import { describe, expect, it } from "vitest";
import { actionOf } from "./keys";

const key = (k: string, mods: { ctrl?: boolean; shift?: boolean; meta?: boolean } = {}, tag = "BODY") => ({
  key: k,
  ctrlKey: mods.ctrl ?? false,
  shiftKey: mods.shift ?? false,
  metaKey: mods.meta ?? false,
  target: { tagName: tag },
});

describe("keys", () => {
  it("undo, redo, delete, duplicate, select all and escape", () => {
    expect(actionOf(key("z", { ctrl: true }))).toBe("undo");
    expect(actionOf(key("z", { meta: true }))).toBe("undo");
    expect(actionOf(key("Z", { ctrl: true, shift: true }))).toBe("redo");
    expect(actionOf(key("y", { ctrl: true }))).toBe("redo");
    expect(actionOf(key("Delete"))).toBe("delete");
    expect(actionOf(key("Backspace"))).toBe("delete");
    expect(actionOf(key("d", { ctrl: true }))).toBe("duplicate");
    expect(actionOf(key("a", { ctrl: true }))).toBe("select-all");
    expect(actionOf(key("Escape"))).toBe("escape");
  });

  it("the arrows move by 1 mm, and by 10 mm with Shift", () => {
    expect(actionOf(key("ArrowRight"))).toEqual({ nudge: [1, 0] });
    expect(actionOf(key("ArrowUp", { shift: true }))).toEqual({ nudge: [0, -10] });
    expect(actionOf(key("ArrowDown"))).toEqual({ nudge: [0, 1] });
    expect(actionOf(key("ArrowLeft", { shift: true }))).toEqual({ nudge: [-10, 0] });
  });

  it("are left alone while the user types in a field, and other keys do nothing", () => {
    expect(actionOf(key("Delete", {}, "INPUT"))).toBe(null);
    expect(actionOf(key("z", { ctrl: true }, "TEXTAREA"))).toBe(null);
    expect(actionOf(key("ArrowLeft", {}, "SELECT"))).toBe(null);
    expect(actionOf(key("q"))).toBe(null);
    expect(actionOf(key("d"))).toBe(null);
  });
});
