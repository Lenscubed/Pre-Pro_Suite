// Live cursors: where everyone else is typing in the same script, through
// the sync server. Each editor keeps a Yjs "awareness" (who is here and
// where their cursor sits); the core relays it to the server, which passes
// it to everyone else and never stores it. Shared-folder sync has no live
// connection, so cursors only show with server sync.

import * as Y from "yjs";
import { Awareness, applyAwarenessUpdate, encodeAwarenessUpdate, removeAwarenessStates } from "y-protocols/awareness";
import { yCursorPlugin } from "y-prosemirror";
import type { Plugin } from "prosemirror-state";
import { api, inDesktopApp } from "./api";
import { fromBase64, toBase64 } from "./base64";
import { personColor } from "./personColor";

/** A person's cursor is their own color (personColor.ts). */
export const cursorColor = personColor;

export interface LiveCursors {
  plugin: Plugin;
  /** Updates the name shown on this person's cursor. */
  setName(name: string): void;
  destroy(): void;
}

export function liveCursors(ydoc: Y.Doc, docId: string, name: string): LiveCursors {
  const awareness = new Awareness(ydoc);
  const setName = (n: string) => {
    const shown = n.trim() || "Someone";
    awareness.setLocalStateField("user", { name: shown, color: cursorColor(shown) });
  };
  setName(name);

  // Our own changes (and the periodic "still here") go out; others' come in.
  const send = ({ added, updated, removed }: { added: number[]; updated: number[]; removed: number[] }, origin: unknown) => {
    if (origin !== "local" || !inDesktopApp) return;
    const changed = [...added, ...updated, ...removed].filter((id) => id === ydoc.clientID);
    if (!changed.length) return;
    void api.sendCursor(docId, toBase64(encodeAwarenessUpdate(awareness, changed))).catch(() => {});
  };
  awareness.on("update", send);

  let unlisten: (() => void) | null = null;
  let closed = false;
  if (inDesktopApp) {
    void import("@tauri-apps/api/event").then(({ listen }) =>
      listen<{ doc: string; data: string }>("remote-cursor", (e) => {
        if (e.payload.doc !== docId) return;
        try {
          applyAwarenessUpdate(awareness, fromBase64(e.payload.data), "remote");
        } catch {
          // A damaged or older message; the next one replaces it.
        }
      }).then((u) => (closed ? u() : (unlisten = u))),
    );
  }

  return {
    plugin: yCursorPlugin(awareness),
    setName,
    destroy() {
      closed = true;
      removeAwarenessStates(awareness, [ydoc.clientID], "local");
      unlisten?.();
      awareness.off("update", send);
      awareness.destroy();
    },
  };
}
