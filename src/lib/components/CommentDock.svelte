<script lang="ts">
  // The one way into comments: a button in the bottom-left corner of every
  // page, once the production is shared. It opens every comment, where a
  // new one can be about this page or pinned to a spot on it.
  import { MessagesSquare } from "@lucide/svelte";
  import { openTotal, thread } from "$lib/comments.svelte";
  const n = $derived(openTotal());
</script>

<button class="btn dock" class:on={thread.all} onclick={() => { thread.open = null; thread.all = !thread.all; }}
  aria-label={n ? `Comments, ${n} open` : "Comments"} title="Comments from your crew, on any page">
  <MessagesSquare size={17} aria-hidden="true" /> Comments{#if n}<span class="count">{n}</span>{/if}
</button>

<style>
  .dock {
    position: fixed; left: 1rem; bottom: 1rem; z-index: 14; display: inline-flex; align-items: center; gap: 0.4rem;
    box-shadow: var(--shadow-lift); background: var(--surface);
  }
  .count {
    min-width: 1.2rem; height: 1.2rem; padding: 0 0.3rem; border-radius: 999px; display: grid; place-items: center;
    background: var(--accent); color: var(--accent-ink, #fff); font-size: 0.7rem; font-weight: 700;
  }
</style>
