<script lang="ts">
  // Every comment thread in the production in one place, grouped by where it
  // was left, with a link back to that page.
  import { MessagesSquare, MapPin } from "@lucide/svelte";
  import { onMount } from "svelte";
  import { api, errorText } from "$lib/api";
  import { refreshAvatars } from "$lib/comments.svelte";
  import { remote } from "$lib/remote.svelte";
  import type { Comment } from "$lib/types";
  import Avatar from "./Avatar.svelte";
  import Modal from "./Modal.svelte";

  let { onclose, onopen }: {
    onclose: () => void;
    /** Go to where a thread was left and open it there. */
    onopen: (c: Comment) => void;
  } = $props();

  let list = $state<Comment[]>([]);
  let error = $state("");
  let showResolved = $state(false);
  /** "all" lists every thread; "pinned" only those pinned to a spot on a page. */
  let view = $state<"all" | "pinned">("all");
  const isPin = (c: Comment) => c.target.startsWith("pin:");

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
    list.filter((c) => !c.parent && (showResolved || !c.resolved) && (view === "all" || isPin(c))).sort((a, b) => latest(b).localeCompare(latest(a))),
  );
  const resolvedCount = $derived(list.filter((c) => !c.parent && c.resolved && (view === "all" || isPin(c))).length);
  const pinCount = $derived(list.filter((c) => !c.parent && !c.resolved && isPin(c)).length);
  const openCount = $derived(list.filter((c) => !c.parent && !c.resolved).length);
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
    return out.sort((a, b) => (a.place === "Elsewhere" ? 1 : b.place === "Elsewhere" ? -1 : a.place.localeCompare(b.place)));
  });

  function when(iso: string): string {
    const d = new Date(iso);
    return isNaN(d.getTime()) ? "" : d.toLocaleString([], { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
  }
</script>

<Modal title="All Comments" icon={MessagesSquare} wide {onclose}>
  <div class="tabs" role="tablist" aria-label="Which comments">
    <button role="tab" aria-selected={view === "all"} class:on={view === "all"} onclick={() => (view = "all")}>
      <MessagesSquare size={15} aria-hidden="true" /> All{#if openCount}<span class="n">{openCount}</span>{/if}
    </button>
    <button role="tab" aria-selected={view === "pinned"} class:on={view === "pinned"} onclick={() => (view = "pinned")}>
      <MapPin size={15} aria-hidden="true" /> Pinned{#if pinCount}<span class="n">{pinCount}</span>{/if}
    </button>
  </div>

  {#if !groups.length}
    <div class="empty">
      {#if view === "pinned"}<MapPin size={28} aria-hidden="true" />{:else}<MessagesSquare size={28} aria-hidden="true" />{/if}
      <p class="small muted">
        {view === "pinned" ? "No open pinned comments. Pin one to any spot on a page and it shows here." : "No open comments. Comments left on scenes, shoot days, and pinned spots gather here."}
      </p>
    </div>
  {/if}
  <div class="pages">
    {#each groups as g (g.place)}
      <section>
        <h4>{g.place} <span class="muted">{g.items.length}</span></h4>
        <ul>
          {#each g.items as c (c.id)}
            {@const n = replies(c.id).length}
            <li>
              <button class="open" class:resolved={c.resolved} onclick={() => onopen(c)} title={c.link ? "Go there and open this thread" : "Open this thread"}>
                <span class="meta"><Avatar name={c.author} size={24} /><strong>{c.author}</strong> <span class="muted small">{when(c.at)}</span>{#if isPin(c)}<MapPin size={13} class="pin" aria-label="Pinned" />{/if}</span>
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
  </div>
  {#if resolvedCount}
    <button class="btn ghost small" onclick={() => (showResolved = !showResolved)}>
      {showResolved ? "Hide" : "Show"} {resolvedCount} resolved
    </button>
  {/if}
  {#if error}<p class="error small" role="alert">{error}</p>{/if}
</Modal>

<style>
  .tabs { display: flex; gap: 0.3rem; padding: 0.25rem; background: var(--surface-2); border-radius: 999px; width: fit-content; margin-bottom: 1rem; }
  .tabs button {
    display: inline-flex; align-items: center; gap: 0.35rem; border: 0; background: none; font: inherit; font-size: 0.88rem; font-weight: 600;
    color: var(--ink-2, var(--muted)); padding: 0.35rem 0.9rem; border-radius: 999px; cursor: pointer;
  }
  .tabs button.on { background: var(--surface); color: var(--ink); box-shadow: var(--shadow); }
  .n { font-size: 0.72rem; background: var(--accent); color: var(--accent-ink, #fff); border-radius: 999px; padding: 0 0.4rem; min-width: 1.1rem; text-align: center; }
  .pages { display: grid; gap: 1.1rem; max-height: min(60vh, 40rem); overflow: auto; padding-right: 0.2rem; }
  h4 { font-size: 0.78rem; text-transform: uppercase; letter-spacing: 0.06em; margin: 0 0 0.4rem; color: var(--ink-3, var(--muted)); }
  .meta :global(.pin) { color: var(--accent); margin-left: auto; }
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
