<script lang="ts">
  import { api, errorText, inDesktopApp } from "$lib/api";
  import UpdateButton from "./UpdateButton.svelte";
  import type { InviteInfo, ProjectSummary, SharedProject } from "$lib/types";
  import { forgetProduction, openedAgo, recentProductions, type RecentProduction } from "$lib/recent";
  import { PRODUCTION_ICONS, lookOf } from "$lib/productionLook";
  import { FilePlus2, FolderOpen, FolderSync, Link2, Sparkles, X } from "@lucide/svelte";
  import { addDays, toIso } from "$lib/dates";

  let { onopen }: { onopen: (s: ProjectSummary, fresh?: boolean) => void } = $props();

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
      onopen(await api.createProject(path, title), true);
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

  let recent = $state<RecentProduction[]>(recentProductions());

  async function openRecent(r: RecentProduction) {
    error = "";
    busy = true;
    try {
      onopen(await api.openProject(r.path));
    } catch (err) {
      error = `${errorText(err)}. If you moved or renamed its folder, use Open production and pick it again.`;
    } finally {
      busy = false;
    }
  }

  function forget(r: RecentProduction) {
    forgetProduction(r.path);
    recent = recentProductions();
  }

  async function openSample() {
    error = "";
    busy = true;
    try {
      const now = new Date();
      onopen(await api.openSample([toIso(addDays(now, 7)), toIso(addDays(now, 8))]));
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
  <img class="logo" src="/app-logo.svg" alt="" width="132" height="132" />

  <h1>Pre-Pro Suite</h1>
  <p class="muted tagline">Your production paperwork, linked together. You make the film; we handle the forms.</p>

  {#if mode === "choose"}
    <div class="tiles">
      <button class="tile main" onclick={() => (mode = "new")}>
        <span class="ic" aria-hidden="true"><FilePlus2 size={22} /></span>
        <strong>New production</strong>
        <span class="small">Start fresh, then import or write your script.</span>
      </button>
      <button class="tile" onclick={openExisting} disabled={!inDesktopApp} title={inDesktopApp ? "" : "Opening folders needs the desktop app"}>
        <span class="ic" aria-hidden="true"><FolderOpen size={22} /></span>
        <strong>Open production</strong>
        <span class="small muted">Pick a production folder on this computer.</span>
      </button>
      <button class="tile" onclick={() => (mode = "invite")} disabled={!inDesktopApp} title={inDesktopApp ? "" : "Needs the desktop app"}>
        <span class="ic" aria-hidden="true"><Link2 size={22} /></span>
        <strong>Join with an invite</strong>
        <span class="small muted">Paste the link your producer sent you.</span>
      </button>
      <button class="tile" onclick={() => (mode = "join")} disabled={!inDesktopApp} title={inDesktopApp ? "" : "Needs the desktop app"}>
        <span class="ic" aria-hidden="true"><FolderSync size={22} /></span>
        <strong>Open a shared folder</strong>
        <span class="small muted">Shared through Dropbox, Drive, Syncthing, or similar.</span>
      </button>
    </div>
    <button class="btn ghost sample" onclick={openSample} disabled={busy}>
      <Sparkles size={16} /> Explore a sample production
    </button>

    {#if recent.length}
      <section class="recent" aria-label="Recent productions">
        <h2>Recent</h2>
        <ul>
          {#each recent as r (r.path)}
            {@const lk = lookOf(r, r.title)}
            {@const RI = PRODUCTION_ICONS[lk.icon]}
            <li>
              <button class="row" onclick={() => openRecent(r)} disabled={busy} title={r.path}>
                <span class="badge" style:--c={lk.color} aria-hidden="true"><RI size={17} /></span>
                <span class="what">
                  <strong>{r.title}</strong>
                  <span class="small muted path">{r.path}</span>
                </span>
                <span class="small muted when">{openedAgo(r.opened)}</span>
              </button>
              <button class="btn ghost icon-only forget" onclick={() => forget(r)} title="Remove from this list (the files stay)" aria-label="Remove {r.title} from recent"><X size={15} /></button>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  {:else if mode === "invite"}
    <form class="card new" onsubmit={joinLink}>
      <h2>Join With an Invite Link</h2>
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
      <h2>Open a Shared Project</h2>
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
      <h2>Start a New Production</h2>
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
  .logo { margin-bottom: -0.5rem; animation: rise 0.5s cubic-bezier(.2,.9,.3,1.4) both; }
  @keyframes rise { from { transform: translateY(14px) scale(0.85); opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .logo { animation: none; } }
  .actions { display: flex; gap: 0.6rem; justify-content: center; margin-top: 0.5rem; }
  .tiles { display: grid; grid-template-columns: repeat(4, minmax(0, 11.5rem)); gap: 0.8rem; margin-top: 0.8rem; }
  .tile {
    display: grid; gap: 0.35rem; align-content: start; justify-items: start; text-align: left; padding: 1rem; cursor: pointer;
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); color: var(--ink);
    font: inherit; box-shadow: var(--shadow); transition: transform 0.15s ease, box-shadow 0.15s ease;
  }
  .tile:hover:not(:disabled) { transform: translateY(-2px); box-shadow: var(--shadow-lift); }
  .tile:disabled { opacity: 0.55; cursor: default; }
  .tile .ic { width: 40px; height: 40px; border-radius: 12px; display: grid; place-items: center; background: var(--surface-2); color: var(--accent); }
  .tile.main { background: var(--accent); color: var(--accent-ink); border-color: transparent; }
  .tile.main .ic { background: rgb(255 255 255 / 0.18); color: inherit; }
  @media (max-width: 860px) { .tiles { grid-template-columns: repeat(2, minmax(0, 13rem)); } }
  .sample { margin-top: 0.6rem; }
  .recent { width: min(48rem, 100%); text-align: left; margin-top: 1rem; }
  .recent h2 { font-size: 0.75rem; text-transform: uppercase; letter-spacing: 0.08em; color: var(--ink-3); margin: 0 0 0.4rem 0.2rem; }
  .recent ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.35rem; }
  .recent li { display: flex; align-items: center; gap: 0.3rem; }
  .row {
    flex: 1; min-width: 0; display: flex; align-items: center; gap: 0.75rem; padding: 0.55rem 0.7rem; cursor: pointer;
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius-sm); color: var(--ink); font: inherit; text-align: left;
  }
  .row:hover:not(:disabled) { border-color: var(--accent); }
  .badge { width: 34px; height: 34px; border-radius: 10px; flex: none; display: grid; place-items: center; font-weight: 800; background: color-mix(in srgb, var(--c) 20%, transparent); color: color-mix(in srgb, var(--c) 75%, var(--ink)); }
  .what { display: grid; min-width: 0; flex: 1; }
  .path { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .when { white-space: nowrap; }
  .forget { padding: 0.35rem; }
  .new { padding: 1.5rem; display: grid; gap: 0.9rem; width: min(28rem, 100%); text-align: left; }
  label, .where { display: grid; gap: 0.3rem; font-weight: 600; }
  .where .btn { justify-self: start; max-width: 100%; overflow: hidden; text-overflow: ellipsis; }
  .error { color: var(--danger); font-weight: 600; }
  .found { border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 0.5rem 0.8rem; display: grid; gap: 0.3rem; }
  .found legend { font-weight: 600; padding: 0 0.3rem; }
  .pick { display: flex; gap: 0.5rem; align-items: center; font-weight: 500; }
</style>
