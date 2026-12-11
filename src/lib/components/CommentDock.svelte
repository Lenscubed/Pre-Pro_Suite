<script lang="ts">
  // The one way into comments: a round button in the bottom-right corner of
  // every page, once the production is shared. It opens every comment, where
  // a new one can be about this page or pinned to a spot on it.
  import { MessagesSquare } from "@lucide/svelte";
  import { openTotal, thread } from "$lib/comments.svelte";

  const n = $derived(openTotal());
</script>

<button class="comment-dock" class:on={thread.all} onclick={() => { thread.open = null; thread.all = !thread.all; }}
  aria-label={n ? `Comments, ${n} open` : "Comments"} title={n ? `Comments (${n} open)` : "Comments"}>
  <MessagesSquare size={24} aria-hidden="true" />
  {#if n}<span class="count" aria-hidden="true">{n}</span>{/if}
</button>

<style>
  .comment-dock {
    position: fixed; right: 1.2rem; bottom: 1.2rem; z-index: 16; width: 3.4rem; height: 3.4rem; border-radius: 50%;
    display: grid; place-items: center; border: 0; cursor: var(--cur-pointer, pointer);
    background: var(--accent); color: var(--accent-ink, #fff); box-shadow: var(--shadow-lift);
    transition: transform 0.12s ease, box-shadow 0.12s ease;
  }
  .comment-dock:hover { transform: translateY(-1px) scale(1.04); }
  .comment-dock:focus-visible { outline: none; box-shadow: var(--focus), var(--shadow-lift); }
  .comment-dock.on { background: color-mix(in srgb, var(--accent) 80%, var(--ink)); }
  .count {
    position: absolute; top: -0.2rem; right: -0.2rem; min-width: 1.35rem; height: 1.35rem; padding: 0 0.3rem; border-radius: 999px;
    display: grid; place-items: center; background: var(--danger, #e5484d); color: #fff; font-size: 0.72rem; font-weight: 700;
    box-shadow: 0 0 0 2px var(--bg);
  }
</style>
