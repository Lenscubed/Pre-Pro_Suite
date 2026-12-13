<script lang="ts">
  // "Saved" in the top bar: everything saves as it changes. Shows "Saving…"
  // while a change is being written, pulses when Ctrl+S is pressed, after a
  // delete offers "Undo" for a few seconds, and after Ctrl+Z says what
  // happened (with Redo).
  import { Check, LoaderCircle, Redo2, Undo2 } from "@lucide/svelte";
  import { saveStatus } from "$lib/saveStatus.svelte";
  import { undoStep } from "$lib/appUndo.svelte";
  import HereNow from "./HereNow.svelte";
  let pulse = $state(false);
  $effect(() => {
    if (!saveStatus.flash) return;
    pulse = true;
    const t = setTimeout(() => (pulse = false), 900);
    return () => clearTimeout(t);
  });
  // The Undo offer fades after ten seconds.
  $effect(() => {
    const u = saveStatus.undo;
    if (!u) return;
    const t = setTimeout(() => saveStatus.undo === u && (saveStatus.undo = null), 10000);
    return () => clearTimeout(t);
  });

  $effect(() => {
    const s = saveStatus.stepped;
    if (!s) return;
    const t = setTimeout(() => saveStatus.stepped === s && (saveStatus.stepped = null), 6000);
    return () => clearTimeout(t);
  });

  async function undo() {
    const u = saveStatus.undo;
    if (!u) return;
    await undoStep(true);
    u.reload();
  }
</script>

<HereNow />
{#if saveStatus.undo && !saveStatus.pending}
  <span class="saved small undo" role="status">
    <Check size={14} aria-hidden="true" /> Deleted{saveStatus.undo.label ? ` ${saveStatus.undo.label}` : ""}.
    <button class="undo-btn" onclick={undo}><Undo2 size={13} aria-hidden="true" /> Undo</button>
  </span>
{:else if saveStatus.stepped && !saveStatus.pending}
  <span class="saved small undo" role="status">
    {saveStatus.stepped.text}
    {#if saveStatus.stepped.redo}
      <button class="undo-btn" onclick={() => undoStep(false)} title="Ctrl+Shift+Z"><Redo2 size={13} aria-hidden="true" /> Redo</button>
    {/if}
  </span>
{:else}
  <span class="saved small" class:pulse role="status" title="Everything saves as you go. Ctrl+S also works. Ctrl+Z steps back a change.">
    {#if saveStatus.pending}<LoaderCircle size={14} class="spin" aria-hidden="true" /> Saving…{:else}<Check size={14} aria-hidden="true" /> Saved{/if}
  </span>
{/if}

<style>
  .saved { display: inline-flex; align-items: center; gap: 0.25rem; color: var(--ink-3); white-space: nowrap; padding: 0.15rem 0.45rem; border-radius: 999px; transition: background 0.2s, color 0.2s; }
  .saved.pulse { background: color-mix(in srgb, var(--good) 18%, transparent); color: var(--ink); }
  .saved.undo { color: var(--ink-2); max-width: 18rem; overflow: hidden; text-overflow: ellipsis; }
  .undo-btn { display: inline-flex; align-items: center; gap: 0.2rem; margin-left: 0.25rem; padding: 0.1rem 0.5rem; border: 1px solid var(--border); border-radius: 999px; background: var(--surface); color: var(--ink); font: inherit; font-weight: 600; cursor: var(--cur-pointer, pointer); }
  .undo-btn:hover { border-color: var(--accent); }
  .saved :global(.spin) { animation: spin 0.9s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
