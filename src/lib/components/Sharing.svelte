<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { api, errorText, inDesktopApp, pickFolder } from "$lib/api";
  import type { SyncStatus } from "$lib/types";

  let { onclose }: { onclose: () => void } = $props();

  let status = $state<SyncStatus>({ folder: null });
  let error = $state("");
  let busy = $state(false);
  let timer: ReturnType<typeof setInterval> | undefined;

  async function load() {
    try {
      status = await api.syncStatus();
    } catch (e) {
      error = errorText(e);
    }
  }

  onMount(() => {
    load();
    timer = setInterval(load, 3000);
  });
  onDestroy(() => clearInterval(timer));

  async function share() {
    error = "";
    const folder = await pickFolder();
    if (!folder) return;
    busy = true;
    try {
      status = await api.shareToFolder(folder);
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  async function stop() {
    error = "";
    try {
      status = await api.stopFolderSync();
    } catch (e) {
      error = errorText(e);
    }
  }

  function when(iso: string | null): string {
    if (!iso) return "not yet";
    return new Date(iso).toLocaleTimeString([], { hour: "numeric", minute: "2-digit", second: "2-digit" });
  }

  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape") onclose();
  }
</script>

<svelte:window onkeydown={onkey} />

<div class="backdrop" onclick={onclose} aria-hidden="true"></div>
<div class="panel card" role="dialog" aria-modal="true" aria-labelledby="share-title">
  <header>
    <h2 id="share-title">Work together</h2>
    <button class="btn ghost small" onclick={onclose} aria-label="Close">✕</button>
  </header>
  <p class="muted">
    Your production always lives on this computer and works offline. To share it with your crew, connect it to a
    folder that already syncs between your computers. Everyone's changes merge automatically, even ones made
    offline, so nobody ends up with a "conflicted copy".
  </p>

  <section>
    <h3>Shared folder</h3>
    {#if status.folder}
      {@const f = status.folder}
      <p class="state" class:bad={!!f.problem}>
        <span class="dot" aria-hidden="true"></span>
        {#if f.problem}
          Can't sync right now. {f.problem}
        {:else}
          Syncing through <strong title={f.folder}>{f.folder}</strong>
        {/if}
      </p>
      <p class="small muted">
        {f.others === 0
          ? "No other computer has joined yet. On theirs, choose \"Open a shared project\" on the start screen and pick this same folder."
          : `${f.others} other ${f.others === 1 ? "computer has" : "computers have"} joined.`}
        Last checked: {when(f.last_sync)}.
      </p>
      <div class="actions">
        <button class="btn" onclick={stop}>Stop sharing</button>
      </div>
      <p class="small muted">Stopping keeps everything on this computer and in the folder. You can connect again any time.</p>
    {:else}
      <p class="small">
        Works with Syncthing, Nextcloud, Dropbox, Google Drive, OneDrive or a network drive. Pick a folder that the
        sync app keeps on every computer; a new folder for this production appears inside it.
      </p>
      <p class="small muted">
        Changes arrive when the sync app copies them, usually within seconds to a minute. On Linux, Google Drive needs a
        tool such as rclone, since Google has no Linux app.
      </p>
      <div class="actions">
        <button class="btn primary" onclick={share} disabled={busy || !inDesktopApp} title={inDesktopApp ? "" : "Sharing needs the desktop app"}>
          {busy ? "Connecting…" : "Choose a shared folder…"}
        </button>
      </div>
    {/if}
  </section>

  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>

<style>
  .backdrop { position: fixed; inset: 0; background: rgb(0 0 0 / 0.25); z-index: 20; }
  .panel {
    position: fixed; top: 6vh; left: 50%; transform: translateX(-50%); z-index: 21;
    width: min(36rem, calc(100vw - 2rem)); max-height: 88vh; overflow: auto;
    padding: 1.4rem 1.5rem; display: grid; gap: 0.8rem;
  }
  header { display: flex; justify-content: space-between; align-items: center; }
  h3 { font-size: 1rem; margin-bottom: 0.4rem; }
  section { display: grid; gap: 0.5rem; border-top: 1px solid var(--border); padding-top: 0.9rem; }
  .state { display: flex; gap: 0.5rem; align-items: center; font-weight: 600; overflow-wrap: anywhere; }
  .dot { width: 0.6rem; height: 0.6rem; border-radius: 50%; background: var(--good); flex: none; }
  .state.bad .dot { background: var(--danger); }
  .actions { display: flex; gap: 0.5rem; }
  .error { color: var(--danger); font-weight: 600; }
</style>
