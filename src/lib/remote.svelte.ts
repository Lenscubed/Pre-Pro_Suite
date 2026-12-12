// Changes that arrive from other computers. The desktop app sends a
// "remote-change" event; screens watch `remote.tick` and reload.

import { api, inDesktopApp } from "./api";
import { keep } from "./keep";
import type { KnockView, Present, RemoteChange } from "./types";

export const remote = $state({
  /** Bumps the moment a change arrives. */
  tick: 0,
  /** Bumps once it is safe to reload screens (nobody is mid-typing). */
  settled: 0,
  docs: [] as string[],
  manifest: false,
});

export function notifyRemote(change: RemoteChange) {
  remote.docs = change.docs;
  remote.manifest = change.manifest;
  remote.tick++;
}

/** Who is connected through the sync server, and where. */
export const presence = $state({ people: [] as Present[], me: "", knocks: [] as KnockView[] });

export async function refreshPresence() {
  try {
    const s = await api.serverStatus();
    // Status events come often: only touch what changed, so nothing redraws.
    presence.people = keep(presence.people, s.people);
    if (presence.me !== s.my_name) presence.me = s.my_name;
    presence.knocks = keep(presence.knocks, s.knocks ?? []);
  } catch {
    presence.people = [];
    presence.knocks = [];
  }
}

let started = false;

/** Starts listening once, for the life of the window. */
export async function listenForRemoteChanges() {
  if (started || !inDesktopApp) return;
  started = true;
  const { listen } = await import("@tauri-apps/api/event");
  await listen<RemoteChange>("remote-change", (e) => notifyRemote(e.payload));
  await listen("sync-status", refreshPresence);
  refreshPresence();
}

/** True while the person is typing in a field, so a refresh would lose it. */
export function isEditing(): boolean {
  const el = document.activeElement as HTMLElement | null;
  if (!el) return false;
  return el.matches("input:not([type=checkbox]):not([type=radio]), textarea, select, [contenteditable=true]");
}

// In the browser preview there is no other computer, so tests stand in for
// one: they change the mock and announce it through this hook.
if (!inDesktopApp && typeof window !== "undefined") {
  (window as unknown as Record<string, unknown>).__preproRemote = notifyRemote;
  void import("./mock").then(({ mock }) => {
    (window as unknown as Record<string, unknown>).__preproMock = mock;
  });
}
