// Whether changes are being written right now, for the "Saved" check in
// each top bar. Everything saves as it changes; this only shows it.
export const saveStatus = $state({ pending: 0, flash: 0 });

const WRITES = /^(set|update|remove|add|import|move|reorder|resolve|rename|delete|cancel|replace|accept|reject|apply|fill|send|lock|clear|start|save|new|keep|toggle|mark|publish|duplicate|restore)_/;

/** Wraps a command: writes count as saving until they finish. */
export async function tracked<T>(cmd: string, run: () => Promise<T>): Promise<T> {
  if (!WRITES.test(cmd)) return run();
  saveStatus.pending++;
  try {
    return await run();
  } finally {
    saveStatus.pending--;
  }
}

/** Ctrl+S outside an editor: nothing to do but say so. */
export function confirmSaved() {
  saveStatus.flash = Date.now();
}
