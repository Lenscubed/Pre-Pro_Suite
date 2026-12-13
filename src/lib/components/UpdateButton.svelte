<script lang="ts">
  // Updates: an icon in the top bar that turns into "Update ready" when a
  // new version is out. The pop-up installs it, checks by hand, and has the
  // switch for automatic checks. Desktop app only.
  import { onMount } from "svelte";
  import { ArrowDownToLine, RefreshCw } from "@lucide/svelte";
  import { inDesktopApp } from "$lib/api";
  import { prefs } from "$lib/prefs.svelte";
  import { updates } from "$lib/updates.svelte";
  import Modal from "./Modal.svelte";

  let open = $state(false);
  onMount(() => updates.start());

  const notes = $derived(
    (updates.available?.body ?? "")
      .split("\n")
      .map((l) => l.replace(/^[-*#\s]+/, "").trim())
      .filter(Boolean)
      .slice(0, 6),
  );
</script>

{#if inDesktopApp && !updates.storeManaged}
  {#if updates.available}
    <button class="btn primary ready" onclick={() => (open = true)} title="A new version of Pre-Pro Suite is ready">
      <ArrowDownToLine size={16} aria-hidden="true" /> Update ready
    </button>
  {:else}
    <button class="btn icon-only" onclick={() => (open = true)} title="Updates" aria-label="Updates">
      <ArrowDownToLine size={17} aria-hidden="true" />
    </button>
  {/if}
{/if}

{#if open}
  <Modal title={updates.available ? `Version ${updates.available.version} is ready` : "Updates"} icon={ArrowDownToLine} onclose={() => (open = false)}>
    {#if updates.available}
      {#if notes.length}
        <ul class="notes small">
          {#each notes as n}<li>{n}</li>{/each}
        </ul>
      {/if}
      <p class="small muted">Your productions stay as they are. The app restarts when it's done.</p>
      {#if updates.installing}
        <progress max="1" value={updates.progress} aria-label="Downloading the update"></progress>
      {/if}
      <div class="row">
        <button class="btn primary" onclick={() => updates.install()} disabled={updates.installing}>
          {updates.installing ? "Installing…" : "Install and restart"}
        </button>
        <button class="btn ghost" onclick={() => (open = false)} disabled={updates.installing}>Later</button>
      </div>
    {:else}
      <p class="small">
        {#if updates.checking}Checking…{:else if updates.upToDate}You have the newest version.{:else}Pre-Pro Suite updates itself when a new version is out.{/if}
      </p>
      <div class="row">
        <button class="btn" onclick={() => updates.check()} disabled={updates.checking}>
          <RefreshCw size={15} aria-hidden="true" /> Check now
        </button>
      </div>
    {/if}
    {#if updates.error}<p class="small error" role="alert">{updates.error}</p>{/if}
    <label class="auto small">
      <input type="checkbox" bind:checked={prefs.autoUpdate} />
      Look for updates automatically
    </label>
    {#if updates.version}<p class="small muted">You're on version {updates.version}.</p>{/if}
  </Modal>
{/if}

<style>
  .ready { display: inline-flex; align-items: center; gap: 0.35rem; }
  .row { display: flex; gap: 0.5rem; flex-wrap: wrap; margin: 0.5rem 0; }
  .row .btn { display: inline-flex; align-items: center; gap: 0.35rem; }
  .notes { margin: 0 0 0.5rem; padding-left: 1.2rem; }
  progress { width: 100%; height: 0.5rem; appearance: none; border: 0; border-radius: 999px; background: var(--border); overflow: hidden; }
  progress::-webkit-progress-bar { background: var(--border); border-radius: 999px; }
  progress::-webkit-progress-value { background: var(--accent); border-radius: 999px; }
  progress::-moz-progress-bar { background: var(--accent); border-radius: 999px; }
  .auto { display: flex; align-items: center; gap: 0.4rem; margin-top: 0.75rem; }
  .error { color: var(--danger); }
</style>
