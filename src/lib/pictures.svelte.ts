// Reference picture counts for the badges, which panel is open, and a
// cache of loaded pictures (they never change: a blob is named by its hash).

import { api } from "./api";

export const pictures = $state({
  counts: {} as Record<string, number>,
  open: null as { target: string; title: string } | null,
});

export async function refreshPictureCounts() {
  try {
    pictures.counts = await api.referenceImageCounts();
  } catch {
    pictures.counts = {};
  }
}

export function openPictures(target: string, title: string) {
  pictures.open = { target, title };
}

const cache = new Map<string, Promise<string>>();

/** A data URL for a picture; failures aren't cached so they can retry. */
export function pictureUrl(blob: string): Promise<string> {
  let p = cache.get(blob);
  if (!p) {
    p = api.imageData(blob);
    cache.set(blob, p);
    p.catch(() => cache.delete(blob));
  }
  return p;
}

/** Shrinks big photos before they're added, so they sync quickly. */
export async function shrink(file: File, max = 2000): Promise<{ data: string; name: string }> {
  const name = file.name;
  const raw = new Uint8Array(await file.arrayBuffer());
  const small = file.size < 1_500_000 || file.type === "image/gif";
  if (!small && typeof createImageBitmap === "function") {
    try {
      const bmp = await createImageBitmap(file);
      const scale = Math.min(1, max / Math.max(bmp.width, bmp.height));
      const canvas = document.createElement("canvas");
      canvas.width = Math.round(bmp.width * scale);
      canvas.height = Math.round(bmp.height * scale);
      canvas.getContext("2d")!.drawImage(bmp, 0, 0, canvas.width, canvas.height);
      const blob = await new Promise<Blob | null>((r) => canvas.toBlob(r, "image/jpeg", 0.85));
      if (blob) return { data: toB64(new Uint8Array(await blob.arrayBuffer())), name };
    } catch {
      // Fall back to the original file.
    }
  }
  return { data: toB64(raw), name };
}

function toB64(bytes: Uint8Array): string {
  let s = "";
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}

/** A small JPEG copy of a picture (as a data URL), for lists kept on this computer. */
export async function thumbnail(url: string, width = 560): Promise<string> {
  if (!url || typeof document === "undefined") return "";
  const img = new Image();
  img.src = url;
  try {
    await img.decode();
  } catch {
    return "";
  }
  const w = Math.min(width, img.naturalWidth || width);
  const h = Math.round((w / (img.naturalWidth || w)) * (img.naturalHeight || w));
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  c.getContext("2d")?.drawImage(img, 0, 0, w, h);
  return c.toDataURL("image/jpeg", 0.78);
}
