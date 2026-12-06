<script lang="ts">
  // Opens the reference pictures for one thing. Shown only when the
  // production uses the Reference images pro tool.
  import { openPictures, pictures } from "$lib/pictures.svelte";
  import { proOn } from "$lib/pro";
  import { proState } from "$lib/proState.svelte";

  let { target, title, small = true }: { target: string; title: string; small?: boolean } = $props();
  const on = $derived(proOn(proState.pro, "reference_images"));
  const n = $derived(pictures.counts[target] ?? 0);
</script>

{#if on}
  <button class="btn ghost pic" class:small class:has={n > 0} onclick={() => openPictures(target, title)}
    aria-label={n ? `${n} reference ${n === 1 ? "picture" : "pictures"} for ${title}` : `Add reference pictures for ${title}`}
    title={n ? "See reference pictures" : "Add reference pictures"}>
    <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><rect x="2" y="3" width="12" height="10" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.4"/><circle cx="6" cy="6.5" r="1.2" fill="currentColor"/><path d="M2.5 12l3.5-3.5 2.5 2.5 2-2 3 3" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/></svg>
    {n ? n : ""}
  </button>
{/if}

<style>
  .pic { display: inline-flex; gap: 0.3rem; align-items: center; }
  .has { color: var(--accent); font-weight: 700; }
</style>
