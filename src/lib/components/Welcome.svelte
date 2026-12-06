<script lang="ts">
  import { api, errorText, inDesktopApp } from "$lib/api";
  import UpdateButton from "./UpdateButton.svelte";
  import type { InviteInfo, ProjectSummary, SharedProject } from "$lib/types";
  import { DEFAULT_PALETTE } from "$lib/mock";

  let { onopen }: { onopen: (s: ProjectSummary) => void } = $props();

  let mode = $state<"choose" | "new" | "join" | "invite">("choose");
  let link = $state("");
  let invite = $state<InviteInfo | null>(null);
  let sharedFolder = $state("");
  let found = $state<SharedProject[]>([]);
  let joining = $state<SharedProject | null>(null);
  let title = $state("");
  let parent = $state("");
  let error = $state("");
  let busy = $state(false);

  async function pickFolder(): Promise<string | null> {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const picked = await open({ directory: true, multiple: false });
    return typeof picked === "string" ? picked : null;
  }

  async function chooseParent() {
    const p = await pickFolder();
    if (p) parent = p;
  }

  async function create(e: Event) {
    e.preventDefault();
    error = "";
    busy = true;
    try {
      let path = `/demo/${title.trim()}`;
      if (inDesktopApp) {
        const { join } = await import("@tauri-apps/api/path");
        path = await join(parent, title.trim());
      }
      onopen(await api.createProject(path, title));
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  async function chooseShared() {
    error = "";
    const p = await pickFolder();
    if (!p) return;
    sharedFolder = p;
    try {
      found = await api.findSharedProjects(p);
      joining = found.length === 1 ? found[0] : null;
    } catch (err) {
      error = errorText(err);
    }
  }

  async function join(e: Event) {
    e.preventDefault();
    if (!joining) return;
    error = "";
    busy = true;
    try {
      const { join: joinPath } = await import("@tauri-apps/api/path");
      const path = await joinPath(parent, joining.title.replace(/[\\/:*?"<>|]+/g, "-").trim() || "Production");
      onopen(await api.joinSharedProject(joining.path, path));
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  async function checkLink() {
    error = "";
    invite = null;
    if (!link.trim()) return;
    busy = true;
    try {
      invite = await api.checkInvite(link);
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  async function joinLink(e: Event) {
    e.preventDefault();
    if (!invite) return;
    error = "";
    busy = true;
    try {
      const { join: joinPath } = await import("@tauri-apps/api/path");
      const name = invite.production.replace(/[\\/:*?"<>|]+/g, "-").trim() || "Production";
      onopen(await api.joinWithLink(link, await joinPath(parent, name)));
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  async function openExisting() {
    error = "";
    try {
      const p = await pickFolder();
      if (p) onopen(await api.openProject(p));
    } catch (err) {
      error = errorText(err);
    }
  }
</script>

<main class="welcome">
  <div class="update"><UpdateButton /></div>
  <div class="strips" aria-hidden="true">
    {#each DEFAULT_PALETTE.slice(0, 8) as c, i}
      <span style:background={c.color} style:animation-delay="{i * 60}ms"></span>
    {/each}
  </div>

  <h1>Pre-Pro Suite</h1>
  <p class="muted tagline">Your production paperwork, linked together. You make the film; we handle the forms.</p>

  {#if mode === "choose"}
    <div class="actions">
      <button class="btn primary" onclick={() => (mode = "new")}>New production</button>
      <button class="btn" onclick={openExisting} disabled={!inDesktopApp} title={inDesktopApp ? "" : "Opening folders needs the desktop app"}>
        Open production…
      </button>
      <button class="btn" onclick={() => (mode = "invite")} disabled={!inDesktopApp} title={inDesktopApp ? "Paste the link your producer sent you" : "Needs the desktop app"}>
        Join with an invite link…
      </button>
      <button class="btn" onclick={() => (mode = "join")} disabled={!inDesktopApp} title={inDesktopApp ? "Join a production someone shared through Syncthing, Dropbox, Drive…" : "Needs the desktop app"}>
        Open a shared project…
      </button>
    </div>
  {:else if mode === "invite"}
    <form class="card new" onsubmit={joinLink}>
      <h2>Join with an invite link</h2>
      <p class="muted small">Paste the link your producer sent you. You get your own copy that stays in step, even offline.</p>
      <label>
        <span>Invite link</span>
        <input class="field" bind:value={link} placeholder="http://…/join/…" onchange={checkLink} onpaste={() => setTimeout(checkLink, 0)} />
      </label>
      {#if invite}
        <p class="found small">You're joining <strong>{invite.production}</strong> as <strong>{invite.name}</strong>. {invite.access}.</p>
      {/if}
      <div class="where">
        <span>Keep this computer's copy in</span>
        <button type="button" class="btn" onclick={chooseParent}>{parent || "Choose a folder…"}</button>
      </div>
      <div class="actions">
        <button type="button" class="btn ghost" onclick={() => (mode = "choose")}>Back</button>
        <button class="btn primary" disabled={busy || !invite || !parent}>{busy ? "Joining…" : "Join production"}</button>
      </div>
    </form>
  {:else if mode === "join"}
    <form class="card new" onsubmit={join}>
      <h2>Open a shared project</h2>
      <p class="muted small">
        Pick the folder your crew shares through Dropbox, Google Drive, Syncthing, or similar.
      </p>
      <div class="where">
        <span>Shared folder</span>
        <button type="button" class="btn" onclick={chooseShared}>{sharedFolder || "Choose the shared folder…"}</button>
      </div>
      {#if sharedFolder && !found.length}
        <p class="small">No shared production in that folder yet. If someone just shared it, wait for the sync app to finish copying.</p>
      {/if}
      {#if found.length}
        <fieldset class="found">
          <legend>Production</legend>
          {#each found as p (p.project_id)}
            <label class="pick">
              <input type="radio" name="shared" checked={joining?.project_id === p.project_id} onchange={() => (joining = p)} />
              {p.title} <span class="muted small">· {p.computers} {p.computers === 1 ? "computer" : "computers"}</span>
            </label>
          {/each}
        </fieldset>
      {/if}
      <div class="where">
        <span>Keep this computer's copy in</span>
        <button type="button" class="btn" onclick={chooseParent}>{parent || "Choose a folder…"}</button>
      </div>
      <p class="muted small">Pick a normal folder on this computer, not the shared one.</p>
      <div class="actions">
        <button type="button" class="btn ghost" onclick={() => (mode = "choose")}>Back</button>
        <button class="btn primary" disabled={busy || !joining || !parent}>Open shared project</button>
      </div>
    </form>
  {:else}
    <form class="card new" onsubmit={create}>
      <h2>Start a new production</h2>
      <label>
        <span>Title</span>
        <!-- svelte-ignore a11y_autofocus -->
        <input class="field" bind:value={title} placeholder="e.g. The Long Night" autofocus required />
      </label>
      {#if inDesktopApp}
        <div class="where">
          <span>Save in</span>
          <button type="button" class="btn" onclick={chooseParent}>{parent || "Choose a folder…"}</button>
        </div>
        <p class="muted small">A folder named after your production is created there. Copy it to back everything up.</p>
      {/if}
      <div class="actions">
        <button type="button" class="btn ghost" onclick={() => (mode = "choose")}>Back</button>
        <button class="btn primary" disabled={busy || !title.trim() || (inDesktopApp && !parent)}>Create production</button>
      </div>
    </form>
  {/if}

  {#if error}<p class="error" role="alert">{error}</p>{/if}
</main>

<style>
  .update { position: absolute; top: 1rem; right: 1rem; }
  .welcome {
    min-height: 100vh; position: relative; display: flex; flex-direction: column; align-items: center;
    justify-content: center; gap: 1rem; padding: 2rem; text-align: center;
  }
  h1 { font-size: 2.8rem; }
  .tagline { max-width: 34rem; font-size: 1.1rem; }
  .strips { display: flex; gap: 6px; margin-bottom: 0.5rem; }
  .strips span {
    width: 14px; height: 54px; border-radius: 7px;
    animation: rise 0.5s cubic-bezier(.2,.9,.3,1.4) both;
  }
  @keyframes rise { from { transform: translateY(14px) scaleY(0.4); opacity: 0; } }
  .actions { display: flex; gap: 0.6rem; justify-content: center; margin-top: 0.5rem; }
  .new { padding: 1.5rem; display: grid; gap: 0.9rem; width: min(28rem, 100%); text-align: left; }
  label, .where { display: grid; gap: 0.3rem; font-weight: 600; }
  .where .btn { justify-self: start; max-width: 100%; overflow: hidden; text-overflow: ellipsis; }
  .error { color: var(--danger); font-weight: 600; }
  .found { border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 0.5rem 0.8rem; display: grid; gap: 0.3rem; }
  .found legend { font-weight: 600; padding: 0 0.3rem; }
  .pick { display: flex; gap: 0.5rem; align-items: center; font-weight: 500; }
</style>
