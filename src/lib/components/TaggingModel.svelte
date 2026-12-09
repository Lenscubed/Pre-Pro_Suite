<script lang="ts">
  // The suggestions model. "Find suggestions" runs the word list and then
  // this model in one step: it reads each scene, double-checks the word
  // list's picks there (keeping, moving, or setting them aside), and picks a
  // category for phrases the word list doesn't know ("the glock" → Props).
  // It can only answer with a category name, never write text, and its picks
  // land as suggestions to review. Desktop app only; a one-time download.
  //
  // No button of its own: "Find suggestions" opens this pop-up to download
  // it the first time, and its arrow menu has "Suggestions model…".
  import { Sparkles, Download, Trash2 } from "@lucide/svelte";
  import { onDestroy, onMount } from "svelte";
  import { api, errorText } from "$lib/api";
  import type { TaggingModelStatus } from "$lib/types";
  import Modal from "./Modal.svelte";

  let { scriptId, installed = $bindable<boolean | null>(null), ondownloaded }: {
    scriptId: string;
    /** Whether the model is on this computer; null until known. */
    installed?: boolean | null;
    /** Called once a download finishes (to go on and find suggestions). */
    ondownloaded?: () => void;
  } = $props();

  let open = $state(false);
  let status = $state<TaggingModelStatus | null>(null);
  let progress = $state<{ stage: string; done: number; total: number } | null>(null);
  let running = $state(false);
  let error = $state("");
  let unlisten: (() => void) | null = null;

  async function refresh() {
    try {
      status = await api.taggingModelStatus();
      installed = status.installed;
    } catch (e) {
      error = errorText(e);
    }
  }

  onMount(async () => {
    await refresh();
    const { listen } = await import("@tauri-apps/api/event");
    unlisten = await listen<{ stage: string; done: number; total: number }>("tagging-progress", (e) => (progress = e.payload));
  });

  onDestroy(() => unlisten?.());

  /** Opens the pop-up that offers the download (or deletes the model). */
  export function openDialog() {
    open = true;
    error = "";
    void refresh();
  }

  async function work<T>(task: () => Promise<T>): Promise<T | undefined> {
    running = true;
    error = "";
    progress = null;
    try {
      return await task();
    } catch (e) {
      error = errorText(e);
      return undefined;
    } finally {
      running = false;
      progress = null;
      await refresh();
    }
  }

  const download = async () => {
    await work(() => api.downloadTaggingModel());
    if (installed) {
      open = false;
      ondownloaded?.();
    }
  };

  /**
   * Runs the model over the script, showing its progress in the pop-up.
   * Returns the new suggestions as a Yjs update, or null if it's not installed,
   * was stopped, or failed (the pop-up then stays open with the error).
   */
  export async function run(): Promise<{ update: string; count: number; dropped: number } | null> {
    if (!installed) return null;
    open = true;
    const r = await work(() => api.runTaggingModel(scriptId));
    if (r && !error) open = false;
    return r ? { update: r.update, count: r.count, dropped: r.dropped } : null;
  }

  const remove = () => work(() => api.removeTaggingModel());

  function gb(bytes: number) {
    return `${(bytes / 1e9).toFixed(1)} GB`;
  }

  const percent = $derived(progress && progress.total ? Math.round((progress.done / progress.total) * 100) : 0);
</script>

{#if open}
  <Modal title="Suggestions Model" icon={Sparkles} onclose={() => !running && (open = false)}>
    {#if running && installed}
      <p class="small muted">Reading each scene to find what it needs. Works offline.</p>
      <div class="meter" role="progressbar" aria-valuenow={percent} aria-valuemin="0" aria-valuemax="100"><span style:width="{percent}%"></span></div>
      <div class="row">
        <span class="small muted">{progress?.stage === "tagging" ? `Scene ${progress.done + 1} of ${progress.total}` : "Loading the model…"}</span>
        <button class="btn ghost" onclick={() => api.cancelTaggingModel()}>Stop</button>
      </div>
    {:else}
      <p class="small muted">
        Suggestions come from a model on this computer that reads each scene. It knows “fire” in “fire in his eyes” isn't a
        fire, and that “the glock” is a prop. It only picks categories. It never writes anything, and you review every pick.
      </p>
      {#if status && !status.installed}
        <p class="small">{status.name} · {gb(status.bytes)} download, once · {status.license}, free for paid films</p>
        {#if running}
          <div class="meter" role="progressbar" aria-valuenow={percent} aria-valuemin="0" aria-valuemax="100"><span style:width="{percent}%"></span></div>
          <div class="row">
            <span class="small muted">{progress ? `${gb(progress.done)} of ${gb(progress.total)}` : "Starting…"}</span>
            <button class="btn ghost" onclick={() => api.cancelTaggingModel()}>Stop</button>
          </div>
        {:else}
          <button class="btn primary" onclick={download}><Download size={16} aria-hidden="true" /> Download model</button>
          <p class="small muted">Needed once, then it works offline.</p>
        {/if}
      {:else if status}
        <p class="small"><strong>Installed.</strong> “Find suggestions” uses it.</p>
        <button class="btn ghost small" onclick={remove}><Trash2 size={14} aria-hidden="true" /> Delete the model ({gb(status.bytes)})</button>
      {/if}
    {/if}
    {#if error}<p class="small error" role="alert">{error}</p>{/if}
  </Modal>
{/if}

<style>
  .btn { display: inline-flex; align-items: center; gap: 0.35rem; }
  .meter { height: 0.5rem; border-radius: 999px; background: var(--border); overflow: hidden; margin: 0.75rem 0 0.4rem; }
  .meter span { display: block; height: 100%; background: var(--accent); transition: width 0.3s; }
  .row { display: flex; justify-content: space-between; align-items: center; gap: 0.5rem; }
  .btn.primary { margin: 0.5rem 0; }
  .error { color: var(--danger); }
</style>
