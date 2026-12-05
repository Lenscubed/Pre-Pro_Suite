<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { api, errorText, inDesktopApp, pickFolder } from "$lib/api";
  import type { ServerStatus, SyncStatus } from "$lib/types";
  import CrewAccess from "./CrewAccess.svelte";
  import MailAlerts from "./MailAlerts.svelte";

  let { onclose }: { onclose: () => void } = $props();

  let folderStatus = $state<SyncStatus>({ folder: null });
  let server = $state<ServerStatus | null>(null);
  let choice = $state<"host" | "server" | "folder" | null>(null);
  let error = $state("");
  let busy = $state(false);
  let form = $state({ name: "", email: "", url: "", code: "" });
  let timer: ReturnType<typeof setInterval> | undefined;
  let unlisten: (() => void) | undefined;

  async function load() {
    try {
      [folderStatus, server] = await Promise.all([api.syncStatus(), api.serverStatus()]);
    } catch (e) {
      error = errorText(e);
    }
  }

  onMount(async () => {
    load();
    timer = setInterval(load, 3000);
    if (inDesktopApp) {
      const { listen } = await import("@tauri-apps/api/event");
      unlisten = await listen("sync-status", load);
    }
  });
  onDestroy(() => {
    clearInterval(timer);
    unlisten?.();
  });

  async function act(p: () => Promise<unknown>) {
    error = "";
    busy = true;
    try {
      await p();
      await load();
      choice = null;
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  async function share() {
    const folder = await pickFolder();
    if (folder) await act(() => api.shareToFolder(folder));
  }

  function when(iso: string | null): string {
    if (!iso) return "not yet";
    return new Date(iso).toLocaleTimeString([], { hour: "numeric", minute: "2-digit", second: "2-digit" });
  }

  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape") onclose();
  }

  const onServer = $derived(!!server?.url);
  const PLACES: Record<string, string> = {
    home: "Home", script: "the script", breakdown: "breakdown sheets", stripboard: "the stripboard",
    call_sheets: "call sheets", shot_list: "the shot list", equipment: "equipment", people: "cast and crew", day_out_of_days: "the day out of days",
    department: "department lists",
  };
</script>

<svelte:window onkeydown={onkey} />

<div class="backdrop" onclick={onclose} aria-hidden="true"></div>
<div class="panel card" role="dialog" aria-modal="true" aria-labelledby="share-title">
  <header>
    <h2 id="share-title">Work together</h2>
    <button class="btn ghost small" onclick={onclose} aria-label="Close">✕</button>
  </header>

  {#if onServer && server}
    <section>
      <p class="state" class:bad={!server.connected}>
        <span class="dot" aria-hidden="true"></span>
        {#if server.connected}
          Connected to {server.server_name || server.url}{server.my_name ? ` as ${server.my_name}` : ""}
        {:else}
          Not connected right now. Your changes are kept and go up when the connection is back.
        {/if}
      </p>
      {#if server.access_text}<p class="small">Your access: <strong>{server.access_text}</strong></p>{/if}
      {#if server.problem}<p class="small warn">{server.problem}</p>{/if}
      {#if server.hosting}
        <div class="hosting">
          <p class="small">
            <strong>This computer is the sync server.</strong> Keep the app open while your crew works. People on the
            same Wi-Fi join with their invite link. For crew elsewhere, see "Crew in other places" in the hosting guide
            (it uses Tailscale, a free private network).
          </p>
          <p class="small muted">Address: {server.hosting.address} · Setup code: {server.hosting.setup_code}</p>
        </div>
      {/if}
      {#if server.people.length}
        <div>
          <h3>Here now</h3>
          <ul class="people">
            {#each server.people as p, i (i)}
              <li><span class="avatar" aria-hidden="true">{p.name.slice(0, 1).toUpperCase()}</span>{p.name} <span class="muted small">in {PLACES[p.place] ?? p.place}</span></li>
            {/each}
          </ul>
        </div>
      {/if}
    </section>
    {#if server.access?.producer && server.connected}
      <CrewAccess people={server.people} />
      <MailAlerts />
    {/if}
    <section>
      <div class="actions">
        <button class="btn" disabled={busy} onclick={() => act(() => api.stopServerSync())}>
          {server.hosting ? "Stop hosting" : "Disconnect this computer"}
        </button>
      </div>
      <p class="small muted">
        {server.hosting
          ? "Stopping takes the server offline for everyone until you host again. Nothing is deleted."
          : "Disconnecting keeps your copy on this computer. The server and everyone else carry on."}
      </p>
    </section>
  {:else if folderStatus.folder}
    {@const f = folderStatus.folder}
    <section>
      <h3>Shared folder</h3>
      <p class="state" class:bad={!!f.problem}>
        <span class="dot" aria-hidden="true"></span>
        {#if f.problem}Can't sync right now. {f.problem}{:else}Syncing through <strong title={f.folder}>{f.folder}</strong>{/if}
      </p>
      <p class="small muted">
        {f.others === 0
          ? "No other computer has joined yet. On theirs, choose \"Open a shared project\" on the start screen and pick this same folder."
          : `${f.others} other ${f.others === 1 ? "computer has" : "computers have"} joined.`}
        Last checked: {when(f.last_sync)}.
      </p>
      <div class="actions"><button class="btn" onclick={() => act(() => api.stopFolderSync())}>Stop sharing</button></div>
      <p class="small muted">Stopping keeps everything on this computer and in the folder. You can connect again any time.</p>
    </section>
  {:else}
    <p class="muted">
      Your production lives on this computer and works offline. To work on it with your crew, pick one way to connect.
      Everyone's changes merge automatically, even ones made offline, so nobody ends up with a "conflicted copy".
    </p>

    <section class="option" class:open={choice === "host"}>
      <button class="pick" onclick={() => (choice = choice === "host" ? null : "host")} aria-expanded={choice === "host"}>
        <strong>Host from this computer</strong>
        <span class="small muted">Easiest. This computer is the server; crew join with a link. Best when you're together on the same Wi-Fi.</span>
      </button>
      {#if choice === "host"}
        <form class="form" onsubmit={(e) => { e.preventDefault(); act(() => api.hostHere(form.name, form.email)); }}>
          <input class="field" bind:value={form.name} placeholder="Your name, as on the crew list" aria-label="Your name" />
          <input class="field" bind:value={form.email} type="email" placeholder="Your email (optional)" aria-label="Your email" />
          <p class="small muted">You become the producer: you invite people by their crew role, which sets what each can change. The app needs to stay open for others to sync, and your computer may ask to allow incoming connections.</p>
          <div><button class="btn primary" disabled={busy || !form.name.trim() || !inDesktopApp} title={inDesktopApp ? "" : "Needs the desktop app"}>{busy ? "Starting…" : "Start hosting"}</button></div>
        </form>
      {/if}
    </section>

    <section class="option" class:open={choice === "server"}>
      <button class="pick" onclick={() => (choice = choice === "server" ? null : "server")} aria-expanded={choice === "server"}>
        <strong>Use your production's own server</strong>
        <span class="small muted">For crews in different places. Someone runs the free sync server on a home server or a rented one, usually with Docker. There's no official service and no account.</span>
      </button>
      {#if choice === "server"}
        <form class="form" onsubmit={(e) => { e.preventDefault(); act(() => api.connectServer(form.url, form.code, form.name, form.email)); }}>
          <input class="field" bind:value={form.url} placeholder="Server address, e.g. https://sync.myfilm.com" aria-label="Server address" />
          <input class="field" bind:value={form.code} placeholder="Setup code (shown when the server starts)" aria-label="Setup code" />
          <input class="field" bind:value={form.name} placeholder="Your name, as on the crew list" aria-label="Your name" />
          <input class="field" bind:value={form.email} type="email" placeholder="Your email (optional)" aria-label="Your email" />
          <p class="small muted">This puts the production on the server and makes you its producer. Joining someone else's production? Use their invite link from the start screen instead.</p>
          <div><button class="btn primary" disabled={busy || !form.url.trim() || !form.code.trim() || !form.name.trim() || !inDesktopApp}>{busy ? "Connecting…" : "Put it on the server"}</button></div>
        </form>
      {/if}
    </section>

    <section class="option" class:open={choice === "folder"}>
      <button class="pick" onclick={() => (choice = choice === "folder" ? null : "folder")} aria-expanded={choice === "folder"}>
        <strong>Shared folder</strong>
        <span class="small muted">No server at all: use a folder that Syncthing, Nextcloud, Dropbox, Google Drive or OneDrive already keeps on every computer. Slower, and everyone can change everything.</span>
      </button>
      {#if choice === "folder"}
        <div class="form">
          <p class="small muted">A new folder for this production appears inside the one you pick. Changes arrive when the sync app copies them, usually within a minute. On Linux, Google Drive needs a tool such as rclone, since Google has no Linux app.</p>
          <div><button class="btn primary" onclick={share} disabled={busy || !inDesktopApp} title={inDesktopApp ? "" : "Sharing needs the desktop app"}>{busy ? "Connecting…" : "Choose a shared folder…"}</button></div>
        </div>
      {/if}
    </section>
  {/if}

  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>

<style>
  .backdrop { position: fixed; inset: 0; background: rgb(0 0 0 / 0.25); z-index: 20; }
  .panel {
    position: fixed; top: 5vh; left: 50%; transform: translateX(-50%); z-index: 21;
    width: min(40rem, calc(100vw - 2rem)); max-height: 90vh; overflow: auto;
    padding: 1.4rem 1.5rem; display: grid; gap: 0.9rem;
  }
  header { display: flex; justify-content: space-between; align-items: center; }
  h3 { font-size: 1rem; margin: 0 0 0.4rem; }
  section { display: grid; gap: 0.5rem; }
  .option { border: 1px solid var(--border); border-radius: var(--radius-sm); }
  .option.open { border-color: var(--accent); }
  .pick { all: unset; cursor: pointer; display: grid; gap: 0.2rem; padding: 0.75rem 0.9rem; }
  .pick:focus-visible { outline: 2px solid var(--focus); border-radius: var(--radius-sm); }
  .form { display: grid; gap: 0.5rem; padding: 0 0.9rem 0.9rem; }
  .state { display: flex; gap: 0.5rem; align-items: center; font-weight: 600; overflow-wrap: anywhere; margin: 0; }
  .dot { width: 0.6rem; height: 0.6rem; border-radius: 50%; background: var(--good); flex: none; }
  .state.bad .dot { background: var(--danger); }
  .warn { color: var(--danger); }
  .hosting { border-left: 3px solid var(--accent); padding-left: 0.7rem; }
  .people { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: 0.4rem 1rem; }
  .people li { display: flex; gap: 0.4rem; align-items: center; }
  .avatar { width: 1.5rem; height: 1.5rem; border-radius: 50%; background: var(--accent); color: var(--accent-ink, #fff); display: grid; place-items: center; font-size: 0.75rem; font-weight: 700; }
  .actions { display: flex; gap: 0.5rem; }
  .error { color: var(--danger); font-weight: 600; }
</style>
