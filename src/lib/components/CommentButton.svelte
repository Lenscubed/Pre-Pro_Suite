<script lang="ts">
  import { openThread, thread } from "$lib/comments.svelte";

  let { target, title, small = true }: { target: string; title: string; small?: boolean } = $props();
  const n = $derived(thread.counts[target] ?? 0);
</script>

{#if thread.shared || n > 0}
<button class="btn ghost comment" class:small class:has={n > 0} onclick={() => openThread(target, title)}
  aria-label={n ? `${n} open ${n === 1 ? "comment" : "comments"} on ${title}` : `Comment on ${title}`}
  title={n ? "Open comments" : "Add a comment"}>
  <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><path d="M2 3.5A1.5 1.5 0 0 1 3.5 2h9A1.5 1.5 0 0 1 14 3.5v6A1.5 1.5 0 0 1 12.5 11H7l-3 3v-3h-.5A1.5 1.5 0 0 1 2 9.5z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/></svg>
  {n ? n : "Comment"}
</button>
{/if}

<style>
  .comment { display: inline-flex; gap: 0.3rem; align-items: center; }
  .has { color: var(--accent); font-weight: 700; }
</style>
