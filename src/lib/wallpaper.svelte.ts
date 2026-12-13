// The production's wallpaper (Production Look): one picture behind Home and
// every page, dimmed and blurred so text on top stays easy to read.

import { pictureUrl } from "./pictures.svelte";

export const wallpaper = $state({ blob: "", url: "" });

export function setWallpaper(blob: string) {
  // The same picture again: only look again if it wasn't here before (a
  // wallpaper set on another computer arrives a moment after its name).
  if (blob === wallpaper.blob && (wallpaper.url || !blob)) return;
  wallpaper.blob = blob;
  wallpaper.url = "";
  if (!blob) return;
  pictureUrl(blob)
    .then((u) => soften(u).catch(() => u))
    .then(
      (u) => {
        if (wallpaper.blob === blob) wallpaper.url = u;
      },
      () => {},
    );
}

/**
 * The picture blurred once, here, at a small size; stretched back over the
 * window it looks like the old soft blur. (A live CSS blur on a full-window
 * layer was redrawn with every change on the page, and flickered on Linux.)
 */
async function soften(url: string): Promise<string> {
  const img = new Image();
  img.src = url;
  await img.decode();
  const scale = 160 / Math.max(img.naturalWidth, img.naturalHeight, 1);
  const w = Math.max(1, Math.round(img.naturalWidth * scale));
  const h = Math.max(1, Math.round(img.naturalHeight * scale));
  const canvas = document.createElement("canvas");
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext("2d");
  if (!ctx) return url;
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(img, 0, 0, w, h);
  const data = ctx.getImageData(0, 0, w, h);
  // Three box blurs each way come close to a smooth (Gaussian) blur.
  for (let pass = 0; pass < 3; pass++) {
    boxBlur(data.data, w, h, 3, 1, w);
    boxBlur(data.data, h, w, 3, w, 1);
  }
  ctx.putImageData(data, 0, 0);
  return canvas.toDataURL("image/png");
}

/** One box blur along lines of `len` pixels (`step` apart), `lines` of them (`next` apart). */
function boxBlur(px: Uint8ClampedArray, len: number, lines: number, r: number, step: number, next: number) {
  const line = new Float32Array(len * 4);
  for (let l = 0; l < lines; l++) {
    const base = l * next;
    for (let i = 0; i < len; i++) for (let c = 0; c < 4; c++) line[i * 4 + c] = px[(base + i * step) * 4 + c];
    for (let i = 0; i < len; i++) {
      for (let c = 0; c < 4; c++) {
        let sum = 0;
        for (let k = -r; k <= r; k++) sum += line[Math.min(len - 1, Math.max(0, i + k)) * 4 + c];
        px[(base + i * step) * 4 + c] = sum / (2 * r + 1);
      }
    }
  }
}
