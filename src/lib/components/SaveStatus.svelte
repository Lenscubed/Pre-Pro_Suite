<script lang="ts">
  // "Saved" in the top bar: everything saves as it changes. Shows "Saving…"
  // while a change is being written, and pulses when Ctrl+S is pressed.
  import { Check, LoaderCircle } from "@lucide/svelte";
  import { saveStatus } from "$lib/saveStatus.svelte";
  let pulse = $state(false);
  $effect(() => {
    if (!saveStatus.flash) return;
    pulse = true;
    const t = setTimeout(() => (pulse = false), 900);
    return () => clearTimeout(t);
  });
</script>

<span class="saved small" class:pulse role="status" title="Everything saves as you go. Ctrl+S also works.">
  {#if saveStatus.pending}<LoaderCircle size={14} class="spin" aria-hidden="true" /> Saving…{:else}<Check size={14} aria-hidden="true" /> Saved{/if}
</span>

<style>
  .saved { display: inline-flex; align-items: center; gap: 0.25rem; color: var(--ink-3); white-space: nowrap; padding: 0.15rem 0.45rem; border-radius: 999px; transition: background 0.2s, color 0.2s; }
  .saved.pulse { background: color-mix(in srgb, var(--good) 18%, transparent); color: var(--ink); }
  .saved :global(.spin) { animation: spin 0.9s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
