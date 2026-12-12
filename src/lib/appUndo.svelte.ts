// Ctrl+Z for lists, tables, and the stripboard. Every change made on this
// computer is a step; Ctrl+Z steps back, Ctrl+Shift+Z (or Ctrl+Y) steps
// forward again. Text boxes, the script editor, and drawing or 3D pop-ups
// keep their own undo.
import { api } from "./api";
import { remote } from "./remote.svelte";
import { saveStatus } from "./saveStatus.svelte";

/** Steps back (or forward, with `back` false) and reloads every screen. */
export async function undoStep(back = true) {
  saveStatus.undo = null;
  try {
    const r = back ? await api.undo() : await api.redo();
    saveStatus.stepped = { text: r.done ? (back ? "Undone." : "Redone.") : back ? "Nothing to undo." : "Nothing to redo.", redo: back ? r.can_redo : false, at: Date.now() };
    if (r.done) remote.settled++;
  } catch {
    saveStatus.stepped = { text: "Couldn't undo that.", redo: false, at: Date.now() };
  }
}

/** True for the keys that undo (Ctrl+Z) or redo (Ctrl+Shift+Z, Ctrl+Y). */
export function undoKey(e: KeyboardEvent): "undo" | "redo" | null {
  if (!(e.ctrlKey || e.metaKey) || e.altKey) return null;
  const k = e.key.toLowerCase();
  if (k === "z") return e.shiftKey ? "redo" : "undo";
  if (k === "y" && !e.shiftKey) return "redo";
  return null;
}
