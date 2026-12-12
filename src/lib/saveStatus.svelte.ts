// Whether changes are being written right now, for the "Saved" check in
// each top bar. Everything saves as it changes; this only shows it.
import { untrack } from "svelte";
export const saveStatus = $state({
  pending: 0,
  flash: 0,
  /** A delete that "Undo" in the Saved note can take back, for a few seconds. */
  undo: null as { label: string; reload: () => void; at: number } | null,
  /** What the last Ctrl+Z or Ctrl+Shift+Z did, shown for a few seconds. */
  stepped: null as { text: string; redo: boolean; at: number } | null,
});

/** After a delete on a list page: offers "Undo" next to Saved. */
export function offerUndo(label: string, reload: () => void) {
  saveStatus.stepped = null;
  saveStatus.undo = { label, reload, at: Date.now() };
}

const WRITES = /^(set|update|remove|add|import|move|reorder|resolve|rename|delete|cancel|replace|accept|reject|apply|fill|send|lock|clear|start|save|new|keep|toggle|mark|publish|duplicate|restore)_/;

/** Wraps a command: writes count as saving until they finish. */
export async function tracked<T>(cmd: string, run: () => Promise<T>): Promise<T> {
  if (!WRITES.test(cmd)) return run();
  // Commands often run inside effects: counting must not make them depend on it.
  untrack(() => saveStatus.pending++);
  try {
    return await run();
  } finally {
    untrack(() => saveStatus.pending--);
  }
}

/** Ctrl+S outside an editor: nothing to do but say so. */
export function confirmSaved() {
  saveStatus.flash = Date.now();
}
