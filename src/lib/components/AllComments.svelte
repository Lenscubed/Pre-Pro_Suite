<script lang="ts">
  // Every comment thread in the production in one place, grouped by where it
  // was left, with a link back to that page.
  import { X, MessagesSquare } from "@lucide/svelte";
  import { onMount } from "svelte";
  import { api, errorText } from "$lib/api";
  import { refreshAvatars } from "$lib/comments.svelte";
  import { remote } from "$lib/remote.svelte";
  import type { Comment } from "$lib/types";
  import Avatar from "./Avatar.svelte";

  let { onclose, onopen }: {
    onclose: () => void;
    /** Go to where a thread was left and open it there. */
    onopen: (c: Comment) => void;
  } = $props();

  let list = $state<Comment[]>([]);
  let error = $state("");
  let showResolved = $state(false);

  async function load() {
    try {
      list = await api.comments();
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }
  onMount(() => void refreshAvatars());
  $effect(() => {
    void remote.settled;
    load();
  });

  const threads = $derived(
    list.filter((c) => !c.parent && (showResolved || !c.resolved)).sort((a, b) => latest(b).localeCompare(latest(a))),
  );
  const resolvedCount = $derived(list.filter((c) => !c.parent && c.resolved).length);
  const replies = (id: string) => list.filter((c) => c.parent === id);
  function latest(c: Comment): string {
    return replies(c.id).reduce((m, r) => (r.at > m ? r.at : m), c.at);
  }
  /** Threads grouped by place, newest activity first. */
  const groups = $derived.by(() => {
    const out: Array<{ place: string; items: Comment[] }> = [];
    for (const c of threads) {
      const place = c.place || "Elsewhere";
      const g = out.find((x) => x.place === place);
      if (g) g.items.push(c);
      else out.push({ place, items: [c] });
    }
    return out;
  });

  function when(iso: string): string {
    const d = new Date(iso);
    return isNaN(d.getTime()) ? "" : d.toLocaleString([], { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose()} />

<aside class="thread card" aria-label="All comments">
  <header>
    <div>
      <p class="eyebrow">Comments</p>
      <h3>All Comments</h3>
    </div>
    <button class="btn ghost small" onclick={onclose} aria-label="Close comments"><X size={15} /></button>
  </header>

  {#if !groups.length}
    <div class="empty">
      <MessagesSquare size={28} aria-hidden="true" />
      <p class="small muted">No open comments. Comments left on scenes, shoot days, and pinned spots gather here.</p>
    </div>
  {/if}
  {#each groups as g (g.place)}
    <section>
      <h4>{g.place}</h4>
      <ul>
        {#each g.items as c (c.id)}
          {@const n = replies(c.id).length}
          <li>
            <button class="open" class:resolved={c.resolved} onclick={() => onopen(c)} title={c.link ? "Go there and open this thread" : "Open this thread"}>
              <span class="meta"><Avatar name={c.author} size={24} /><strong>{c.author}</strong> <span class="muted small">{when(c.at)}</span></span>
              <span class="text">{c.text}</span>
              {#if n || c.resolved}
                <span class="small muted">{n ? `${n} ${n === 1 ? "reply" : "replies"}` : ""}{n && c.resolved ? " · " : ""}{c.resolved ? "Resolved" : ""}</span>
              {/if}
            </button>
          </li>
        {/each}
      </ul>
    </section>
  {/each}
  {#if resolvedCount}
    <button class="btn ghost small" onclick={() => (showResolved = !showResolved)}>
      {showResolved ? "Hide" : "Show"} {resolvedCount} resolved
    </button>
  {/if}
  {#if error}<p class="error small" role="alert">{error}</p>{/if}
</aside>

<style>
  .thread {
    position: fixed; right: 1rem; top: 4.5rem; bottom: 1rem; width: min(24rem, calc(100vw - 2rem)); z-index: 15;
    padding: 1rem; display: flex; flex-direction: column; gap: 0.8rem; overflow: auto; box-shadow: var(--shadow-lift);
  }
  header { display: flex; justify-content: space-between; align-items: start; gap: 0.5rem; }
  .eyebrow { text-transform: uppercase; letter-spacing: 0.08em; font-size: 0.7rem; font-weight: 700; color: var(--accent); margin: 0; }
  h3 { font-size: 1rem; margin: 0; }
  h4 { font-size: 0.8rem; margin: 0 0 0.35rem; color: var(--muted); }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.45rem; }
  .open {
    width: 100%; text-align: left; display: grid; gap: 0.25rem; font: inherit; color: inherit; cursor: pointer;
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 0.5rem 0.65rem;
  }
  .open:hover { border-color: var(--accent); }
  .open.resolved { opacity: 0.7; }
  .meta { display: flex; align-items: center; gap: 0.45rem; }
  .text { overflow: hidden; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow-wrap: anywhere; }
  .empty { display: grid; justify-items: center; gap: 0.4rem; text-align: center; color: var(--muted); padding: 1.5rem 0.5rem; }
  .error { color: var(--danger); font-weight: 600; }
</style>
