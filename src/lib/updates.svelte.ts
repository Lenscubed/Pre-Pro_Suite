// App updates: looks for a newer signed release on GitHub at launch and
// once a day, and installs it when the person says so. Desktop app only.

import type { Update } from "@tauri-apps/plugin-updater";
import { api, inDesktopApp } from "./api";
import { prefs } from "./prefs.svelte";

const DAY = 24 * 60 * 60 * 1000;

class Updates {
  /** This app's version, such as "0.7.0". */
  version = $state("");
  available = $state<Update | null>(null);
  checking = $state(false);
  installing = $state(false);
  /** Download progress, 0 to 1, while installing. */
  progress = $state(0);
  /** Last problem, in plain words. */
  error = $state("");
  /** Set after a check that found nothing new. */
  upToDate = $state(false);
  /** Installed from an app store (Flathub), which does the updating. */
  storeManaged = $state(false);
  private started = false;

  /** Starts the launch check and the daily one, once per app run. */
  async start() {
    if (!inDesktopApp || this.started) return;
    this.started = true;
    import("@tauri-apps/api/app").then(({ getVersion }) => getVersion()).then((v) => (this.version = v));
    this.storeManaged = await api.storeManaged().catch(() => false);
    if (this.storeManaged) return;
    const auto = () => {
      if (prefs.autoUpdate) void this.check(true);
    };
    setTimeout(auto, 5000);
    setInterval(auto, DAY);
  }

  /** Looks for an update; `quiet` keeps network trouble off the screen. */
  async check(quiet = false) {
    if (!inDesktopApp || this.storeManaged || this.checking || this.installing) return;
    this.checking = true;
    this.error = "";
    this.upToDate = false;
    try {
      const { check } = await import("@tauri-apps/plugin-updater");
      this.available = await check();
      this.upToDate = !this.available;
    } catch (e) {
      if (!quiet) this.error = "Couldn't reach the update server. Check your internet and try again.";
      console.warn("update check failed", e);
    } finally {
      this.checking = false;
    }
  }

  /** Downloads and installs the update, then restarts the app. */
  async install() {
    const update = this.available;
    if (!update || this.installing) return;
    this.installing = true;
    this.error = "";
    this.progress = 0;
    let total = 0;
    let done = 0;
    try {
      await update.downloadAndInstall((event) => {
        if (event.event === "Started") total = event.data.contentLength ?? 0;
        if (event.event === "Progress") {
          done += event.data.chunkLength;
          this.progress = total ? Math.min(done / total, 1) : 0;
        }
      });
      const { relaunch } = await import("@tauri-apps/plugin-process");
      await relaunch();
    } catch (e) {
      this.error = `The update didn't install: ${e instanceof Error ? e.message : String(e)}`;
    } finally {
      this.installing = false;
    }
  }
}

export const updates = new Updates();
