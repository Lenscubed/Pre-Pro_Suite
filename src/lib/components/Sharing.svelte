<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { api, errorText, inDesktopApp, pickFolder } from "$lib/api";
  import type { ServerStatus, SyncStatus } from "$lib/types";
  import { Copy, Folder, Info, Laptop, Server, Users } from "@lucide/svelte";
  import CrewAccess from "./CrewAccess.svelte";
  import Modal from "./Modal.svelte";
  import { prefs } from "$lib/prefs.svelte";
  import { personColor } from "$lib/personColor";

  let { onclose }: { onclose: () => void } = $props();

  let folderStatus = $state<SyncStatus>({ folder: null });
  let server = $state<ServerStatus | null>(null);
  let choice = $state<"host" | "server" | "folder" | null>(null);
  let error = $state("");
  let busy = $state(false);
  // Filled in from last time, so hosting again doesn't ask twice.
  let form = $state({ name: prefs.myName, email: prefs.myEmail, url: "", code: "" });
  if (!form.name) api.me().then((m) => { if (m && !form.name) form.name = m.name; }).catch(() => {});

  function remember() {
    prefs.myName = form.name.trim();
    prefs.myEmail = form.email.trim();
    prefs.apply();
  }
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

  let confirmStop = $state(false);
  let confirmLeave = $state(false);
  let elsewhere = $state(false);
  let copiedCode = $state(false);

  async function copyText(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      copiedCode = true;
      setTimeout(() => (copiedCode = false), 1500);
    } catch {
      error = "Couldn't copy. Select it and copy by hand.";
    }
  }

  const OPTIONS = [
    { key: "host", icon: Laptop, title: "Host here", line: "This computer is the server. For a crew on a private Wi-Fi, or elsewhere with Tailscale." },
    { key: "server", icon: Server, title: "Your own server", line: "Always on, for crews in different places. Phones work anywhere." },
    { key: "folder", icon: Folder, title: "Your own computers", line: "Through Dropbox, Drive, or Syncthing. For one person on several computers." },
  ] as const;

  const onServer = $derived(!!server?.url);
  const PLACES: Record<string, string> = {
    home: "Home", script: "the script", breakdown: "breakdown sheets", stripboard: "the stripboard",
    call_sheets: "call sheets", shot_list: "the shot list", equipment: "equipment", people: "cast and crew", day_out_of_days: "the day out of days",
    department: "department lists",
  };
</script>

<Modal title="Work Together" icon={Users} wide {onclose}>
  {#if onServer && server}
    <div class="status">
      <p class="state" class:bad={!server.connected}>
        <span class="dot" aria-hidden="true"></span>
        {#if server.rejected}
          Not connected
        {:else if server.paused}
          Disconnected. Your changes stay on this computer until you reconnect.
        {:else if !server.connected}
          Offline. Your changes go up when the connection is back.
        {:else if server.hosting}
          Hosting from this computer
        {:else}
          Connected to {server.server_name || server.url}
        {/if}
      </p>
      <p class="small muted">
        {server.my_name ? `You're ${server.my_name}` : ""}{server.access_text ? ` · ${server.access_text}` : ""}
      </p>
      {#if server.problem}<p class="small warn">{server.problem}</p>{/if}
      {#if server.hosting}
        <div class="code small">
          <span class="muted">Address</span> <b>{server.hosting.address}</b>
          <span class="muted">Setup code</span> <b>{server.hosting.setup_code}</b>
          <button class="btn ghost small icon-btn" title="Copy the address" aria-label="Copy the address" onclick={() => copyText(server!.hosting!.address)}><Copy size={14} /></button>
          <button class="btn ghost small icon-btn" title="Crew in other places?" aria-label="Crew in other places?" onclick={() => (elsewhere = true)}><Info size={14} /></button>
          {#if copiedCode}<span class="small good">Copied</span>{/if}
        </div>
        {#if server.hosting.tailscale}
          <div class="code small">
            <span class="muted">Tailscale</span> <b>{server.hosting.tailscale}</b>
            <button class="btn ghost small icon-btn" title="Copy the Tailscale address" aria-label="Copy the Tailscale address" onclick={() => copyText(server!.hosting!.tailscale!)}><Copy size={14} /></button>
          </div>
        {/if}
        <p class="small muted">Crew on this Wi-Fi can pick Join a production in their app and ask to join; you let them in here. Keep the app open while your crew works.</p>
        <p class="small muted">Use a private Wi-Fi, like at home, school, or on set. On public Wi-Fi, connect through Tailscale instead.</p>
      {/if}
    </div>

    {#if server.access?.producer && server.connected}
      <CrewAccess people={server.people} />
    {:else if server.people.length}
      <div>
        <h3>Here now</h3>
        <ul class="people">
          {#each server.people as p, i (i)}
            <li><span class="avatar" aria-hidden="true" style:background={personColor(p.name)}>{p.name.slice(0, 1).toUpperCase()}</span>{p.name} <span class="muted small">in {PLACES[p.place] ?? p.place}</span></li>
          {/each}
        </ul>
      </div>
    {/if}

    <div class="foot">
      {#if server.paused || server.rejected}
        <button class="btn ghost small" disabled={busy} onclick={() => (confirmLeave = true)}>Make it my own copy</button>
        <button class="btn primary small" disabled={busy} onclick={() => act(() => api.reconnectServer())}>Reconnect</button>
      {:else}
        <button class="btn ghost small" disabled={busy} onclick={() => (confirmStop = true)}>
          {server.hosting ? "Stop hosting" : "Disconnect"}
        </button>
      {/if}
    </div>
  {:else if folderStatus.folder}
    {@const f = folderStatus.folder}
    <div class="status">
      <p class="state" class:bad={!!f.problem}>
        <span class="dot" aria-hidden="true"></span>
        {#if f.problem}Can't sync. {f.problem}{:else}Syncing through a shared folder{/if}
      </p>
      <p class="small muted path" title={f.folder}>{f.folder}</p>
      <p class="small muted">
        {f.others === 0 ? "No one else yet." : `${f.others} other ${f.others === 1 ? "computer" : "computers"}.`} Last checked {when(f.last_sync)}.
      </p>
      {#if f.others === 0}<p class="small">To add another of your computers: on it, choose <b>Open a shared folder</b> and pick this folder. For a crew, stop sharing here and use Host here instead.</p>{/if}
    </div>
    <div class="foot"><button class="btn ghost small" onclick={() => act(() => api.stopFolderSync())}>Stop sharing</button></div>
  {:else}
    <p class="muted">Share this production with your crew. Everyone's changes merge, even ones made offline.</p>
    <div class="tiles">
      {#each OPTIONS as o (o.key)}
        <button class="tile" onclick={() => (choice = o.key)}>
          <span class="tile-icon" aria-hidden="true"><o.icon size={22} /></span>
          <strong>{o.title}</strong>
          <span class="small muted">{o.line}</span>
        </button>
      {/each}
    </div>
  {/if}

  {#if error}<p class="error" role="alert">{error}</p>{/if}
</Modal>

{#if choice === "host"}
  <Modal title="Host From This Computer" icon={Laptop} onclose={() => (choice = null)}>
    <form class="form" onsubmit={(e) => { e.preventDefault(); remember(); act(() => api.hostHere(form.name, form.email)); }}>
      <input class="field" bind:value={form.name} placeholder="Your name" aria-label="Your name" />
      <input class="field" bind:value={form.email} type="email" placeholder="Your email (optional)" aria-label="Your email" />
      <p class="small muted">You'll be the producer and invite your crew by role. Your computer may ask to allow connections.</p>
      <div><button class="btn primary" disabled={busy || !form.name.trim() || !inDesktopApp} title={inDesktopApp ? "" : "Needs the desktop app"}>{busy ? "Starting…" : "Start hosting"}</button></div>
    </form>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </Modal>
{:else if choice === "server"}
  <Modal title="Use Your Own Server" icon={Server} onclose={() => (choice = null)}>
    <form class="form" onsubmit={(e) => { e.preventDefault(); remember(); act(() => api.connectServer(form.url, form.code, form.name, form.email)); }}>
      <input class="field" bind:value={form.url} placeholder="Server address, like https://sync.myfilm.com" aria-label="Server address" />
      <input class="field" bind:value={form.code} placeholder="Setup code" aria-label="Setup code" />
      <input class="field" bind:value={form.name} placeholder="Your name" aria-label="Your name" />
      <input class="field" bind:value={form.email} type="email" placeholder="Your email (optional)" aria-label="Your email" />
      <p class="small muted">The setup code shows when the server starts. Joining someone else's production? Use their invite link on the start screen.</p>
      <div><button class="btn primary" disabled={busy || !form.url.trim() || !form.code.trim() || !form.name.trim() || !inDesktopApp}>{busy ? "Connecting…" : "Connect"}</button></div>
    </form>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </Modal>
{:else if choice === "folder"}
  <Modal title="Share Through a Folder" icon={Folder} onclose={() => (choice = null)}>
    <p class="small">Keeps your own computers in step, say a laptop and a desktop, through a folder your sync app (Dropbox, Google Drive, OneDrive, Nextcloud, or Syncthing) copies everywhere. Changes arrive as fast as that app copies them, usually within a minute.</p>
    <div class="note small">
      <strong>Made for one person, not a team.</strong> A shared folder has no invites, roles, or limits (everyone with the folder can change everything), no phone view or call sheet sending, no email alerts, and no live cursors or faces. Chat arrives as slowly as the folder syncs. For a crew, use <b>Host here</b>, or your own server.
    </div>
    <p class="small muted">On Linux, Google Drive needs a tool such as rclone.</p>
    <div><button class="btn primary" onclick={share} disabled={busy || !inDesktopApp} title={inDesktopApp ? "" : "Needs the desktop app"}>{busy ? "Connecting…" : "Choose a folder…"}</button></div>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </Modal>
{/if}

{#if elsewhere}
  <Modal title="Crew in Other Places" icon={Info} onclose={() => (elsewhere = false)}>
    <p class="small">The address above works on this Wi-Fi only. For crew in other places, use <b>Tailscale</b>, a free private network that links your computers as if they shared a Wi-Fi.</p>
    <ol class="small steps">
      <li>Install Tailscale on this computer and sign in. Invite each crew member to your Tailscale network from the Tailscale app (it calls it a "tailnet").</li>
      <li>They install Tailscale on their computer, sign in, and accept your invite.</li>
      <li>Open Work Together again: a Tailscale address shows under this one. Open a person on the crew list and copy their <b>Tailscale link</b>.</li>
    </ol>
    <p class="small"><b>What to expect:</b> everything works as on the Wi-Fi, except:</p>
    <ul class="small steps">
      <li>Ask to join and the "On the same Wi-Fi" list don't reach them. They join with their link.</li>
      <li>Their phone needs the Tailscale app, signed in, to open the call sheet link.</li>
      <li>Phones keep a copy for no signal only on https addresses, which Tailscale links aren't. Keep the call sheet tab open on set.</li>
      <li>This computer must be on with the app open for anyone to sync.</li>
    </ul>
  </Modal>
{/if}

{#if confirmStop && server}
  <Modal title={server.hosting ? "Stop hosting?" : "Disconnect?"} onclose={() => (confirmStop = false)}>
    <p class="small">
      {server.hosting
        ? "The production goes offline for everyone until you host again. Nothing is deleted."
        : server.access && !server.access.producer
          ? "Your copy stays on this computer. Reconnect any time to catch up."
          : "Your copy stays on this computer. Everyone else carries on."}
    </p>
    <div class="row">
      <button class="btn primary" disabled={busy} onclick={() => { confirmStop = false; act(() => api.stopServerSync()); }}>{server.hosting ? "Stop hosting" : "Disconnect"}</button>
      <button class="btn ghost" onclick={() => (confirmStop = false)}>Cancel</button>
    </div>
  </Modal>
{/if}

{#if confirmLeave}
  <Modal title="Make It Your Own Copy?" onclose={() => (confirmLeave = false)}>
    <p class="small">Your copy stops syncing with the production for good, and you can change everything in it. To join again later, ask your producer for a new link.</p>
    <div class="row">
      <button class="btn primary" disabled={busy} onclick={() => { confirmLeave = false; act(() => api.leaveProduction()); }}>Make it my own</button>
      <button class="btn ghost" onclick={() => (confirmLeave = false)}>Cancel</button>
    </div>
  </Modal>
{/if}

<style>
  h3 { font-size: 1rem; margin: 0 0 0.4rem; }
  .status { display: grid; gap: 0.25rem; }
  .status p { margin: 0; }
  .tiles { display: grid; grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr)); gap: 0.6rem; }
  .tile {
    all: unset; cursor: var(--cur-pointer, pointer); display: grid; gap: 0.3rem; align-content: start; padding: 0.9rem;
    border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--surface);
  }
  .tile:hover { border-color: var(--accent); }
  .tile:focus-visible { box-shadow: var(--focus); }
  .tile-icon { color: var(--accent); }
  .form { display: grid; gap: 0.5rem; }
  .state { display: flex; gap: 0.5rem; align-items: center; font-weight: 600; overflow-wrap: anywhere; }
  .dot { width: 0.6rem; height: 0.6rem; border-radius: 50%; background: var(--good); flex: none; }
  .state.bad .dot { background: var(--danger); }
  .warn { color: var(--danger); }
  .good { color: var(--good); }
  .path { overflow-wrap: anywhere; }
  .code { display: flex; flex-wrap: wrap; gap: 0.3rem 0.5rem; align-items: center; margin-top: 0.3rem; }
  .icon-btn { padding: 0.25rem; display: grid; place-items: center; }
  .people { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: 0.4rem 1rem; }
  .people li { display: flex; gap: 0.4rem; align-items: center; }
  .avatar { width: 1.5rem; height: 1.5rem; border-radius: 50%; background: var(--accent); color: #fff; display: grid; place-items: center; font-size: 0.75rem; font-weight: 700; }
  .foot { display: flex; justify-content: flex-end; gap: 0.5rem; border-top: 1px solid var(--border); padding-top: 0.7rem; }
  .row { display: flex; gap: 0.5rem; }
  .error { color: var(--danger); font-weight: 600; }
  .note { padding: 0.6rem 0.75rem; border-radius: var(--radius-sm); background: var(--surface-2); border-left: 3px solid var(--accent); }
  .steps { margin: 0; padding-left: 1.2rem; display: grid; gap: 0.3rem; }
</style>
