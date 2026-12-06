<script lang="ts">
  // "Find more": the optional tagging model. It reads each scene and picks a
  // category for phrases the word list doesn't know ("the glock" → Props).
  // It can only answer with a category name, never write text, and its picks
  // land as suggestions to review. Desktop app only; a one-time download.
  import { ScanSearch, Download, Trash2 } from "@lucide/svelte";
  import { onDestroy } from "svelte";
  import { api, errorText } from "$lib/api";
  import type { TaggingModelStatus } from "$lib/types";
  import Modal from "./Modal.svelte";

  let { scriptId, onresult }: {
    scriptId: string;
    /** The new suggestions, as a Yjs update for the editor. */
    onresult: (update: string, count: number) => void;
  } = $props();

  let open = $state(false);
  let status = $state<TaggingModelStatus | null>(null);
  let progress = $state<{ stage: string; done: number; total: number } | null>(null);
  let running = $state(false);
  let error = $state("");
  let result = $state("");
  let unlisten: (() => void) | null = null;

  async function show() {
    open = true;
    error = "";
    result = "";
    try {
      status = await api.taggingModelStatus();
    } catch (e) {
      error = errorText(e);
    }
    if (!unlisten) {
      const { listen } = await import("@tauri-apps/api/event");
      unlisten = await listen<{ stage: string; done: number; total: number }>("tagging-progress", (e) => (progress = e.payload));
    }
  }

  onDestroy(() => unlisten?.());

  async function work(task: () => Promise<void>) {
    running = true;
    error = "";
    result = "";
    progress = null;
    try {
      await task();
    } catch (e) {
      error = errorText(e);
    } finally {
      running = false;
      progress = null;
      status = await api.taggingModelStatus().catch(() => status);
    }
  }

  const download = () => work(() => api.downloadTaggingModel());

  const run = () =>
    work(async () => {
      const r = await api.runTaggingModel(scriptId);
      onresult(r.update, r.count);
      result = r.count ? `Found ${r.count} new suggestion${r.count === 1 ? "" : "s"} in ${r.scenes} scene${r.scenes === 1 ? "" : "s"}.` : "Nothing new to suggest.";
    });

  const remove = () => work(() => api.removeTaggingModel());

  function gb(bytes: number) {
    return `${(bytes / 1e9).toFixed(1)} GB`;
  }

  const percent = $derived(progress && progress.total ? Math.round((progress.done / progress.total) * 100) : 0);
</script>

<button class="btn" onclick={show} title="Use the optional tagging model to find things the word list misses">
  <ScanSearch size={16} aria-hidden="true" /> Find more
</button>

{#if open}
  <Modal title="Find more suggestions" icon={ScanSearch} onclose={() => (open = false)}>
    <p class="small muted">An optional model on this computer reads each scene and suggests a category for things the word list misses, like “the glock” → Props. It only picks categories. It never writes anything, and you review every pick.</p>

    {#if status && !status.installed}
      <p class="small">{status.name} · {gb(status.bytes)} download, once · {status.license}, free for paid films</p>
      {#if running}
        <div class="bar" role="progressbar" aria-valuenow={percent} aria-valuemin="0" aria-valuemax="100"><span style:width="{percent}%"></span></div>
        <div class="row">
          <span class="small muted">{progress ? `${gb(progress.done)} of ${gb(progress.total)}` : "Starting…"}</span>
          <button class="btn ghost" onclick={() => api.cancelTaggingModel()}>Stop</button>
        </div>
      {:else}
        <button class="btn primary" onclick={download}><Download size={16} aria-hidden="true" /> Download model</button>
      {/if}
    {:else if status}
      {#if running}
        <div class="bar" role="progressbar" aria-valuenow={percent} aria-valuemin="0" aria-valuemax="100"><span style:width="{percent}%"></span></div>
        <div class="row">
          <span class="small muted">{progress?.stage === "tagging" ? `Scene ${progress.done + 1} of ${progress.total}` : "Loading the model…"}</span>
          <button class="btn ghost" onclick={() => api.cancelTaggingModel()}>Stop</button>
        </div>
      {:else}
        <button class="btn primary" onclick={run}><ScanSearch size={16} aria-hidden="true" /> Find more in this script</button>
        {#if result}<p class="small" role="status">{result}</p>{/if}
        <p class="small muted">Takes a few seconds per scene. Works offline.</p>
        <button class="btn ghost small" onclick={remove}><Trash2 size={14} aria-hidden="true" /> Delete the model ({gb(status.bytes)})</button>
      {/if}
    {/if}
    {#if error}<p class="small error" role="alert">{error}</p>{/if}
  </Modal>
{/if}

<style>
  .btn { display: inline-flex; align-items: center; gap: 0.35rem; }
  .bar { height: 0.5rem; border-radius: 999px; background: var(--border); overflow: hidden; margin: 0.75rem 0 0.4rem; }
  .bar span { display: block; height: 100%; background: var(--accent); transition: width 0.3s; }
  .row { display: flex; justify-content: space-between; align-items: center; gap: 0.5rem; }
  .btn.primary { margin: 0.5rem 0; }
  .error { color: var(--danger); }
</style>
