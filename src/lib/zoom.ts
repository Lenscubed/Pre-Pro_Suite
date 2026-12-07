// Draws the whole app bigger or smaller. The desktop app zooms its web view,
// which scales everything (text, borders, and pictures) the same way; in a
// browser the page's CSS zoom does the same.

import { inDesktopApp } from "./api";

export function applyZoom(zoom: number) {
  const z = Math.min(2.5, Math.max(0.5, zoom || 1));
  if (inDesktopApp) {
    void import("@tauri-apps/api/webview")
      .then(({ getCurrentWebview }) => getCurrentWebview().setZoom(z))
      .catch(() => (document.documentElement.style.zoom = String(z)));
  } else {
    document.documentElement.style.zoom = z === 1 ? "" : String(z);
  }
}
