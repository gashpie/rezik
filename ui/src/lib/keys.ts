// The keys of the editor.

export type Action = "undo" | "redo" | "delete" | "duplicate" | "select-all" | "escape" | { nudge: [number, number] };

export interface Key {
  key: string;
  ctrlKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
  target: { tagName?: string } | null;
}

const ARROWS: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

/** What a key does, or null. Nothing while the user types in a field. */
export function actionOf(event: Key): Action | null {
  const tag = event.target?.tagName ?? "";
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return null;
  const command = event.ctrlKey || event.metaKey;
  const key = event.key.toLowerCase();
  if (command && key === "z") return event.shiftKey ? "redo" : "undo";
  if (command && key === "y") return "redo";
  if (command && key === "d") return "duplicate";
  if (command && key === "a") return "select-all";
  if (event.key === "Delete" || event.key === "Backspace") return "delete";
  if (event.key === "Escape") return "escape";
  const arrow = ARROWS[event.key];
  if (arrow !== undefined) {
    const step = event.shiftKey ? 10 : 1;
    return { nudge: [arrow[0] * step, arrow[1] * step] };
  }
  return null;
}
