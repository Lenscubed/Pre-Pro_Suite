// Open-comment counts for the little badges, which thread is open, the
// all-comments panel, and profile pictures.

import { api } from "./api";

export const thread = $state({
  counts: {} as Record<string, number>,
  open: null as { target: string; title: string } | null,
  /** The all-comments panel. */
  all: false,
  /** A link back to the page on screen (a Nav as JSON), saved with new comments. */
  link: "",
  /** Profile pictures: lowercased name → picture blob. */
  avatars: {} as Record<string, string>,
});

export async function refreshCounts() {
  try {
    thread.counts = await api.commentCounts();
  } catch {
    thread.counts = {};
  }
}

export async function refreshAvatars() {
  try {
    thread.avatars = await api.avatars();
  } catch {
    thread.avatars = {};
  }
}

export function openThread(target: string, title: string) {
  thread.all = false;
  thread.open = { target, title };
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
