// The production's wallpaper (Production Look): one picture behind Home and
// every page, dimmed and blurred so text on top stays easy to read.

import { pictureUrl } from "./pictures.svelte";

export const wallpaper = $state({ blob: "", url: "" });

export function setWallpaper(blob: string) {
  if (blob === wallpaper.blob) return;
  wallpaper.blob = blob;
  wallpaper.url = "";
  if (!blob) return;
  pictureUrl(blob).then(
    (u) => {
      if (wallpaper.blob === blob) wallpaper.url = u;
    },
    () => {},
  );
}
