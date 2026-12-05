<script lang="ts">
  import { api, errorText, inDesktopApp } from "$lib/api";
  import type { ProjectSummary } from "$lib/types";
  import { DEFAULT_PALETTE } from "$lib/mock";

  let { onopen }: { onopen: (s: ProjectSummary) => void } = $props();

  let mode = $state<"choose" | "new">("choose");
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
    </div>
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
  .welcome {
    min-height: 100vh; display: flex; flex-direction: column; align-items: center;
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
</style>
