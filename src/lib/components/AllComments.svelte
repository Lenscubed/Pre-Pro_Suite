<script lang="ts">
  // Every comment thread in the production in one place: a tab for each
  // paper that has comments, replies and resolving right here, and a way to
  // go to the spot a thread was left.
  import { ArrowRight, FileText, Globe, MapPin, MessagesSquare, Reply } from "@lucide/svelte";
  import { onMount } from "svelte";
  import { api, errorText } from "$lib/api";
  import { GENERAL, openThread, refreshAvatars, thread } from "$lib/comments.svelte";
  import { pageName } from "$lib/words";
  import { prefs } from "$lib/prefs.svelte";
  import { presence, remote } from "$lib/remote.svelte";
  import { sectionCard } from "$lib/sections";
  import type { Comment } from "$lib/types";
  import Avatar from "./Avatar.svelte";
  import Modal from "./Modal.svelte";

  let { onclose, ongo, onchange }: {
    onclose: () => void;
    /** Go to the page a thread was left on (no side panel). */
    ongo: (c: Comment) => void;
    /** Comments were added or resolved, for the counts elsewhere. */
    onchange?: () => void;
  } = $props();

  let list = $state<Comment[]>([]);
  let error = $state("");
  let showResolved = $state(false);
  /** "all", "pinned", or a paper's key. */
  let view = $state("all");
  let openId = $state<string | null>(null);
  let replyText = $state("");
  const isPin = (c: Comment) => c.target.startsWith("pin:");
  const author = $derived(presence.me || prefs.myName);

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

  /** The paper a thread belongs to, from the page it was left on. */
  function paperOf(c: Comment): { key: string; title: string } {
    try {
      const kind = c.link ? (JSON.parse(c.link) as { kind?: string } | null)?.kind : undefined;
      if (kind) {
        const card = sectionCard(kind);
        return { key: card?.key ?? kind, title: card?.title ?? kind };
      }
    } catch {
      /* an old or odd link: falls through */
    }
    return { key: "other", title: "Elsewhere" };
  }

  const tops = $derived(list.filter((c) => !c.parent));
  /** The page on screen, for "About this page" and "Pin to a spot". */
  const here = $derived.by(() => {
    try {
      return thread.link ? ((JSON.parse(thread.link) as { kind?: string } | null)?.kind ?? "") : "";
    } catch {
      return "";
    }
  });
  const papers = $derived.by(() => {
    const out = new Map<string, { key: string; title: string; open: number }>();
    for (const c of tops) {
      const p = paperOf(c);
      const e = out.get(p.key) ?? { ...p, open: 0 };
      if (!c.resolved) e.open++;
      out.set(p.key, e);
    }
    return [...out.values()].sort((a, b) => (a.key === "other" ? 1 : b.key === "other" ? -1 : a.title.localeCompare(b.title)));
  });
  const inView = (c: Comment) => view === "all" || (view === "pinned" ? isPin(c) : paperOf(c).key === view);
  const threads = $derived(
    tops.filter((c) => (showResolved || !c.resolved) && inView(c)).sort((a, b) => latest(b).localeCompare(latest(a))),
  );
  const resolvedCount = $derived(tops.filter((c) => c.resolved && inView(c)).length);
  const pinCount = $derived(tops.filter((c) => !c.resolved && isPin(c)).length);
  const openCount = $derived(tops.filter((c) => !c.resolved).length);
  const replies = (id: string) => list.filter((c) => c.parent === id).sort((a, b) => a.at.localeCompare(b.at));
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

  async function run(p: Promise<Comment[]>) {
    try {
      await p;
      await load();
      onchange?.();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function reply(e: Event, c: Comment) {
    e.preventDefault();
    if (!replyText.trim()) return;
    if (!presence.me) prefs.apply();
    await run(api.addComment({ target: c.target, author, text: replyText, parent: c.id, place: c.place, link: c.link || thread.link }));
    if (!error) replyText = "";
  }

  function toggle(c: Comment) {
    openId = openId === c.id ? null : c.id;
    replyText = "";
  }

  function when(iso: string): string {
    const d = new Date(iso);
    return isNaN(d.getTime()) ? "" : d.toLocaleString([], { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
  }
</script>

<Modal title="Comments" icon={MessagesSquare} wide {onclose}>
  <div class="new" aria-label="New comment">
    {#if here}
      <button class="btn small" onclick={() => openThread(`general:${here}`, pageName(here))}><FileText size={14} aria-hidden="true" /> About this page</button>
      <button class="btn small" onclick={() => { thread.all = false; thread.pinning = true; }}><MapPin size={14} aria-hidden="true" /> Pin to a spot</button>
    {/if}
    <button class="btn small" onclick={() => openThread(GENERAL, "The whole production")}><Globe size={14} aria-hidden="true" /> About the whole production</button>
  </div>
  <div class="tabs" role="tablist" aria-label="Which comments">
    <button role="tab" aria-selected={view === "all"} class:on={view === "all"} onclick={() => (view = "all")}>
      <MessagesSquare size={15} aria-hidden="true" /> All{#if openCount}<span class="n">{openCount}</span>{/if}
    </button>
    <button role="tab" aria-selected={view === "pinned"} class:on={view === "pinned"} onclick={() => (view = "pinned")}>
      <MapPin size={15} aria-hidden="true" /> Pinned{#if pinCount}<span class="n">{pinCount}</span>{/if}
    </button>
    {#each papers as p (p.key)}
      <button role="tab" aria-selected={view === p.key} class:on={view === p.key} onclick={() => (view = p.key)}>
        {p.title}{#if p.open}<span class="n">{p.open}</span>{/if}
      </button>
    {/each}
  </div>

  {#if !groups.length}
    <div class="empty">
      {#if view === "pinned"}<MapPin size={28} aria-hidden="true" />{:else}<MessagesSquare size={28} aria-hidden="true" />{/if}
      <p class="small muted">
        {view === "pinned" ? "No open pinned comments. Use Pin to a spot above, on any page, to leave one." : "No open comments here. Comments left on scenes, shoot days, and pinned spots gather here."}
      </p>
    </div>
  {/if}
  <div class="pages">
    {#each groups as g (g.place)}
      <section>
        <h4>{g.place} <span class="muted">{g.items.length}</span></h4>
        <ul>
          {#each g.items as c (c.id)}
            {@const rs = replies(c.id)}
            {@const open = openId === c.id}
            <li class="thread" class:open class:resolved={c.resolved}>
              <button class="head" onclick={() => toggle(c)} aria-expanded={open}>
                <span class="meta"><Avatar name={c.author} size={24} /><strong>{c.author}</strong> <span class="muted small">{when(c.at)}</span>{#if isPin(c)}<MapPin size={13} class="pin" aria-label="Pinned" />{/if}</span>
                <span class="text" class:clamp={!open}>{c.text}</span>
                {#if !open && (rs.length || c.resolved)}
                  <span class="small muted">{rs.length ? `${rs.length} ${rs.length === 1 ? "reply" : "replies"}` : ""}{rs.length && c.resolved ? " · " : ""}{c.resolved ? "Resolved" : ""}</span>
                {/if}
              </button>
              {#if open}
                {#if rs.length}
                  <ul class="replies">
                    {#each rs as r (r.id)}
                      <li>
                        <span class="meta"><Avatar name={r.author} size={20} /><strong>{r.author}</strong> <span class="muted small">{when(r.at)}</span></span>
                        <span class="text">{r.text}</span>
                      </li>
                    {/each}
                  </ul>
                {/if}
                <form class="reply" onsubmit={(e) => reply(e, c)}>
                  <textarea class="field" rows="2" placeholder="Reply… (@name to mention)" bind:value={replyText} aria-label="Reply"
                    onkeydown={(e) => e.key === "Enter" && (e.metaKey || e.ctrlKey) && reply(e, c)}></textarea>
                  <div class="acts">
                    {#if c.link}
                      <button type="button" class="btn ghost small" onclick={() => ongo(c)} title="Go to the page this was left on"><ArrowRight size={14} aria-hidden="true" /> Go there</button>
                    {/if}
                    <span class="grow"></span>
                    <button type="button" class="btn ghost small" onclick={() => run(api.resolveComment(c.id, !c.resolved))}>{c.resolved ? "Reopen" : "Resolve"}</button>
                    <button class="btn primary small" disabled={!replyText.trim()}><Reply size={14} aria-hidden="true" /> Reply</button>
                  </div>
                </form>
              {/if}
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
  .new { display: flex; flex-wrap: wrap; gap: 0.4rem; margin-bottom: 0.8rem; }
  .new .btn { display: inline-flex; align-items: center; gap: 0.35rem; }
  .tabs { display: flex; flex-wrap: wrap; gap: 0.3rem; padding: 0.25rem; background: var(--surface-2); border-radius: 18px; width: fit-content; max-width: 100%; margin-bottom: 1rem; }
  .tabs button {
    display: inline-flex; align-items: center; gap: 0.35rem; border: 0; background: none; font: inherit; font-size: 0.88rem; font-weight: 600;
    color: var(--ink-2, var(--muted)); padding: 0.35rem 0.9rem; border-radius: 999px; cursor: var(--cur-pointer, pointer); white-space: nowrap;
  }
  .tabs button.on { background: var(--surface); color: var(--ink); box-shadow: var(--shadow); }
  .n { font-size: 0.72rem; background: var(--accent); color: var(--accent-ink, #fff); border-radius: 999px; padding: 0 0.4rem; min-width: 1.1rem; text-align: center; }
  .pages { display: grid; gap: 1.1rem; max-height: min(60vh, 40rem); overflow: auto; padding-right: 0.2rem; }
  h4 { font-size: 0.78rem; text-transform: uppercase; letter-spacing: 0.06em; margin: 0 0 0.4rem; color: var(--ink-3, var(--muted)); }
  .meta :global(.pin) { color: var(--accent); margin-left: auto; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.45rem; }
  .thread { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius-sm); }
  .thread:hover, .thread.open { border-color: var(--accent); }
  .thread.resolved { opacity: 0.75; }
  .head {
    width: 100%; text-align: left; display: grid; gap: 0.25rem; font: inherit; color: inherit; cursor: var(--cur-pointer, pointer);
    background: none; border: 0; border-radius: var(--radius-sm); padding: 0.5rem 0.65rem;
  }
  .head:focus-visible { outline: none; box-shadow: var(--focus); }
  .meta { display: flex; align-items: center; gap: 0.45rem; flex-wrap: wrap; }
  .text { overflow-wrap: anywhere; white-space: pre-wrap; }
  .text.clamp { overflow: hidden; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; }
  .replies { margin: 0 0.65rem 0 2.4rem; padding: 0.2rem 0 0.4rem; gap: 0.5rem; border-left: 2px solid var(--border); padding-left: 0.7rem; }
  .replies li { display: grid; gap: 0.15rem; }
  .reply { display: grid; gap: 0.4rem; padding: 0 0.65rem 0.6rem; }
  .reply textarea { resize: vertical; min-height: 2.6rem; }
  .acts { display: flex; align-items: center; gap: 0.35rem; flex-wrap: wrap; }
  .acts .btn { display: inline-flex; align-items: center; gap: 0.3rem; }
  .grow { flex: 1; }
  .empty { display: grid; justify-items: center; gap: 0.4rem; text-align: center; color: var(--muted); padding: 1.5rem 0.5rem; }
  .error { color: var(--danger); font-weight: 600; }
</style>
