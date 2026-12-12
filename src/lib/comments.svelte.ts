// The chat panel's shared state: every comment, open counts for the badges,
// what the panel shows, the pins on screen, and profile pictures.

import { api } from "./api";
import { keep } from "./keep";
import type { Comment } from "./types";

export const thread = $state({
  counts: {} as Record<string, number>,
  /** Every comment in the production, oldest first, for the chat panel and the pins. */
  list: [] as Comment[],
  /** The chat panel is open. */
  panel: false,
  /** "here": this page (and any pop-up on it); "all": everything. */
  view: "here" as "here" | "all",
  /** One thing's comments (a scene, a shot), from its Comment button. */
  open: null as { target: string; title: string } | null,
  /** The thread picked in the panel or on a pin (its first comment's id). */
  selected: null as string | null,
  /** A link back to the page on screen (a Nav as JSON), saved with new comments. */
  link: "",
  /** The links of every page on screen (both sides of the split view). */
  here: [] as string[],
  /** Surfaces on screen that can take a pin (pages and open pop-ups). */
  surfaces: [] as string[],
  /** Numbers of the open pins on screen, by target. */
  numbers: {} as Record<string, number>,
  /** Profile pictures: lowercased name → picture blob. */
  avatars: {} as Record<string, string>,
  /** Each person's picked color: lowercased name → "#rrggbb" (personColor.ts). */
  colors: {} as Record<string, string>,
  /** Shared with a crew (server or shared folder): only then do comments show. */
  shared: false,
  /** Picking a spot to pin a message to. */
  pinning: false,
  /** The spot picked for the next message. */
  draft: null as { target: string; label: string; link: string } | null,
});

/** A comment about the whole production, not tied to a page. */
export const GENERAL = "general:production";

/** Comments are for working together, so a solo production doesn't see them. */
export async function refreshShared() {
  try {
    const [f, srv] = await Promise.all([api.syncStatus(), api.serverStatus()]);
    thread.shared = !!f.folder || !!srv.url;
  } catch {
    thread.shared = false;
  }
}

/** Every open thread in the production. */
export function openTotal(): number {
  return Object.values(thread.counts).reduce((a, n) => a + n, 0);
}

export async function refreshCounts() {
  try {
    const [counts, list] = await Promise.all([api.commentCounts(), api.comments()]);
    thread.counts = keep(thread.counts, counts);
    thread.list = keep(thread.list, list);
  } catch {
    thread.counts = {};
    thread.list = [];
  }
}

export async function refreshAvatars() {
  try {
    const [avatars, colors] = await Promise.all([api.avatars(), api.personColors()]);
    thread.avatars = keep(thread.avatars, avatars);
    thread.colors = keep(thread.colors, colors);
  } catch {
    thread.avatars = {};
    thread.colors = {};
  }
}

/** Opens the chat panel on one thing's comments (a scene, a shot). */
export function openThread(target: string, title: string) {
  thread.open = { target, title };
  thread.selected = null;
  thread.panel = true;
}

/** Opens the chat panel on this page, with one thread picked. */
export function showThread(id: string | null) {
  thread.open = null;
  thread.view = "here";
  thread.selected = id;
  thread.panel = true;
}

/** A square, small JPEG of a photo for a profile picture, as base64. */
export async function avatarData(file: File, size = 128): Promise<string> {
  const bmp = await createImageBitmap(file);
  const side = Math.min(bmp.width, bmp.height);
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = size;
  canvas.getContext("2d")!.drawImage(bmp, (bmp.width - side) / 2, (bmp.height - side) / 2, side, side, 0, 0, size, size);
  const blob = await new Promise<Blob | null>((r) => canvas.toBlob(r, "image/jpeg", 0.85));
  if (!blob) throw new Error("that picture couldn't be read");
  const bytes = new Uint8Array(await blob.arrayBuffer());
  let s = "";
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}
