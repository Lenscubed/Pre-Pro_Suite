<script lang="ts" module>
  const unsent = { text: "" };
</script>

<script lang="ts">
  // The one chat panel: every comment in the production, in one place that
  // looks the same everywhere. "This page" shows the conversations on the
  // page on screen (and any pop-up on it); "Everything" shows them all, with
  // filters. Pinned messages carry the same numbers as their pins on the
  // page. A message without a pin is about this page, about one thing (from
  // a Comment button), or, in Everything, about the whole production.
  import { ArrowRight, Camera, Check, MapPin, MessagesSquare, Reply, RotateCcw, Send, Trash2, X } from "@lucide/svelte";
  import { onMount, tick } from "svelte";
  import { api, errorText } from "$lib/api";
  import { avatarData, GENERAL, refreshAvatars, refreshCounts, thread } from "$lib/comments.svelte";
  import { isPinTarget, legacyPinKey, parseSpot } from "$lib/pins";
  import { prefs } from "$lib/prefs.svelte";
  import { presence, remote } from "$lib/remote.svelte";
  import { readableAccent, sectionCard } from "$lib/sections";
  import type { Comment } from "$lib/types";
  import { pageName } from "$lib/words";
  import Avatar from "./Avatar.svelte";

  let { ongo }: {
    /** Go to the page a thread was left on. */
    ongo: (c: Comment) => void;
  } = $props();

  // Kept while the panel is closed, so a click outside doesn't lose words.
  let text = $state(unsent.text);
  $effect(() => {
    unsent.text = text;
  });
  let error = $state("");
  let showResolved = $state(false);
  let filter = $state("all");
  let replyText = $state("");
  let box = $state<HTMLTextAreaElement>();
  let listEl = $state<HTMLElement>();
  let picker = $state<HTMLInputElement>();

  const author = $derived(presence.me || prefs.myName);
  const hasPicture = $derived(!!thread.avatars[author.trim().toLowerCase()]);

  onMount(() => {
    void refreshAvatars();
    void refreshCounts();
    // A click anywhere else closes the panel, except while picking a spot
    // for a pin (and on pins or the chat button, which have their own jobs).
    const outside = (e: PointerEvent) => {
      if (thread.pinning || e.defaultPrevented || !(e.target instanceof Element)) return;
      if (e.target.closest(".chat-panel, .comment-dock, .pin-ui, .mention-list")) return;
      close();
    };
    document.addEventListener("pointerdown", outside, true);
    return () => document.removeEventListener("pointerdown", outside, true);
  });
  // Others' messages arrive while the panel is open.
  $effect(() => {
    void remote.settled;
    void refreshCounts();
  });

  const kindOf = (link: string): string => {
    try {
      return link ? ((JSON.parse(link) as { kind?: string } | null)?.kind ?? "") : "";
    } catch {
      return "";
    }
  };
  /** The page on screen (the active side). */
  const here = $derived(kindOf(thread.link));

  /** Whether a thread belongs to what's on screen now. */
  function onScreen(c: Comment): boolean {
    if (isPinTarget(c.target)) {
      if (thread.numbers[c.target]) return true;
      const spot = parseSpot(c.target);
      if (spot ? thread.surfaces.includes(spot.surface) : legacyPinKey(c.target) && thread.here.includes(c.link)) return true;
    }
    return !!c.link && thread.here.includes(c.link);
  }

  function paperOf(c: Comment): { key: string; title: string } {
    const kind = kindOf(c.link) || (c.target.startsWith("general:") && c.target !== GENERAL ? c.target.slice(8) : "");
    if (!kind) return { key: "production", title: "Whole production" };
    const card = sectionCard(kind);
    return { key: card?.key ?? kind, title: card ? pageName(kind) : kind };
  }

  /** A page's color (its Home card's), readable on this theme; none for the production chat. */
  function colorOf(key: string): string | undefined {
    const card = key === "production" ? undefined : sectionCard(key);
    return card ? readableAccent(card.accent, prefs.theme) : undefined;
  }

  /** On Home there's no page: the first tab is the production's own chat. */
  const onHome = $derived(!here);
  /** The first tab: this page's threads, or on Home the production chat (and Home's pins). */
  const inFirstTab = (c: Comment) => (onHome ? c.target === GENERAL || onScreen(c) : onScreen(c));

  const tops = $derived(thread.list.filter((c) => !c.parent));
  const repliesOf = (id: string) => thread.list.filter((c) => c.parent === id);
  const latest = (c: Comment) => repliesOf(c.id).reduce((m, r) => (r.at > m ? r.at : m), c.at);

  const papers = $derived.by(() => {
    const out = new Map<string, { key: string; title: string; open: number }>();
    for (const c of tops) {
      const p = paperOf(c);
      if (p.key === "production") continue;
      const e = out.get(p.key) ?? { ...p, open: 0 };
      if (!c.resolved) e.open++;
      out.set(p.key, e);
    }
    return [...out.values()].sort((a, b) => a.title.localeCompare(b.title));
  });

  function inView(c: Comment): boolean {
    if (thread.open) return c.target === thread.open.target;
    if (thread.view === "here") return inFirstTab(c);
    if (filter === "pinned") return isPinTarget(c.target);
    if (filter !== "all") return paperOf(c).key === filter;
    return true;
  }
  const inScope = $derived(tops.filter(inView));
  const shown = $derived(
    inScope.filter((c) => showResolved || !c.resolved).sort((a, b) => latest(b).localeCompare(latest(a))),
  );
  const resolvedCount = $derived(inScope.filter((c) => c.resolved).length);
  const openAll = $derived(tops.filter((c) => !c.resolved).length);
  const openHere = $derived(tops.filter((c) => !c.resolved && inFirstTab(c)).length);

  /** Where a new message goes, in words, and its target. */
  const dest = $derived.by(() => {
    if (thread.draft) return { target: thread.draft.target, place: thread.draft.label, link: thread.draft.link, hint: "Message for this pin…" };
    if (thread.open) return { target: thread.open.target, place: thread.open.title, link: thread.link, hint: `Message about ${thread.open.title}…` };
    if (thread.view === "all" || !here) return { target: GENERAL, place: "The whole production", link: "", hint: "Message for the whole production…" };
    return { target: `general:${here}`, place: pageName(here), link: thread.link, hint: "Message about this page…" };
  });

  async function run(p: Promise<unknown>) {
    try {
      await p;
      error = "";
      await refreshCounts();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function send(e?: Event) {
    e?.preventDefault();
    if (!text.trim()) return;
    if (!presence.me) prefs.apply();
    const d = dest;
    await run(api.addComment({ target: d.target, author, text, place: d.place, link: d.link }));
    if (error) return;
    text = "";
    if (thread.draft) {
      thread.draft = null;
      thread.view = "here";
    }
    const mine = thread.list.filter((c) => !c.parent && c.target === d.target).at(-1);
    if (mine) thread.selected = mine.id;
  }

  async function reply(e: Event, c: Comment) {
    e.preventDefault();
    if (!replyText.trim()) return;
    if (!presence.me) prefs.apply();
    await run(api.addComment({ target: c.target, author, text: replyText, parent: c.id, place: c.place, link: c.link || thread.link }));
    if (!error) replyText = "";
  }

  async function setPicture(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    try {
      if (!presence.me) prefs.apply();
      thread.avatars = await api.setAvatar(author, await avatarData(file));
      error = "";
    } catch (err) {
      error = errorText(err);
    }
  }

  /** Brings a pin's spot into view, scrolling whatever holds its surface. */
  function revealPin(c: Comment) {
    const spot = parseSpot(c.target);
    const surface = spot ? document.querySelector<HTMLElement>(`[data-pin-surface="${CSS.escape(spot.surface)}"]`) : null;
    const el = surface ?? (legacyPinKey(c.target) ? document.querySelector<HTMLElement>(`[data-pin="${CSS.escape(legacyPinKey(c.target)!)}"]`) : null);
    if (!el) return;
    const r = el.getBoundingClientRect();
    const y = spot ? r.top + spot.y * r.height : r.top;
    if (y > 80 && y < innerHeight - 80) return;
    let p: HTMLElement | null = el.parentElement;
    while (p && !(p.scrollHeight > p.clientHeight + 4 && /auto|scroll/.test(getComputedStyle(p).overflowY))) p = p.parentElement;
    if (p) p.scrollBy({ top: y - (p.getBoundingClientRect().top + p.clientHeight / 2), behavior: "smooth" });
    else scrollBy({ top: y - innerHeight / 2, behavior: "smooth" });
  }

  function pick(c: Comment) {
    const again = thread.selected === c.id;
    thread.selected = again ? null : c.id;
    replyText = "";
    if (!again && onScreen(c)) revealPin(c);
  }

  // A pin clicked on the page opens its thread here.
  $effect(() => {
    const id = thread.selected;
    if (!id) return;
    tick().then(() => listEl?.querySelector(`[data-thread="${id}"]`)?.scrollIntoView({ block: "nearest", behavior: "smooth" }));
  });
  // A picked spot is ready for words.
  $effect(() => {
    if (thread.draft) tick().then(() => box?.focus());
  });

  function startPin() {
    thread.open = null;
    thread.draft = null;
    thread.pinning = true;
  }

  function close() {
    thread.panel = false;
    thread.pinning = false;
    thread.draft = null;
    thread.open = null;
  }

  // @mentions: typing @ suggests people as you go; picking one puts in
  // their full name, spaces and all.
  let names = $state<string[]>([]);
  $effect(() => {
    void remote.settled;
    api.mentionNames().then((n) => (names = n), () => {});
  });
  let mention = $state<{ which: "new" | "reply"; start: number; query: string; index: number } | null>(null);
  const norm = (n: string) => n.toLowerCase();
  const mentionMatches = $derived(
    mention
      ? names
          .filter((n) => n.trim() && n !== author && (!mention!.query || norm(n).split(/\s+/).some((w) => w.startsWith(norm(mention!.query))) || norm(n).startsWith(norm(mention!.query))))
          .slice(0, 6)
      : [],
  );

  /** Looks for "@words" right before the caret. */
  function findMention(which: "new" | "reply", el: HTMLTextAreaElement) {
    const before = el.value.slice(0, el.selectionStart ?? el.value.length);
    const m = /(^|\s)@([^@\n]{0,30})$/.exec(before);
    if (!m) {
      mention = null;
      return;
    }
    const query = m[2];
    // Two words past the @ that match nobody: it's just text.
    if (query.split(/\s+/).length > 3) {
      mention = null;
      return;
    }
    mention = { which, start: before.length - query.length - 1, query, index: 0 };
  }

  function pickMention(name: string) {
    if (!mention) return;
    const el = mention.which === "new" ? box : (listEl?.querySelector<HTMLTextAreaElement>(".reply-form textarea") ?? undefined);
    const value = mention.which === "new" ? text : replyText;
    const end = mention.start + 1 + mention.query.length;
    const next = `${value.slice(0, mention.start)}@${name} ${value.slice(end)}`;
    if (mention.which === "new") text = next;
    else replyText = next;
    const caret = mention.start + name.length + 2;
    mention = null;
    tick().then(() => {
      el?.focus();
      el?.setSelectionRange(caret, caret);
    });
  }

  /** Arrow keys, Enter, and Tab pick from the suggestions while they show. */
  function mentionKey(e: KeyboardEvent): boolean {
    if (!mention || !mentionMatches.length) return false;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const n = mentionMatches.length;
      mention.index = (mention.index + (e.key === "ArrowDown" ? 1 : n - 1)) % n;
      return true;
    }
    if ((e.key === "Enter" && !e.ctrlKey && !e.metaKey) || e.key === "Tab") {
      e.preventDefault();
      pickMention(mentionMatches[mention.index] ?? mentionMatches[0]);
      return true;
    }
    if (e.key === "Escape") {
      e.stopPropagation();
      mention = null;
      return true;
    }
    return false;
  }

  function onkey(e: KeyboardEvent) {
    if (mentionKey(e)) return;
    if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) send(e);
    if (e.key === "Escape" && thread.draft) {
      e.stopPropagation();
      thread.draft = null;
    }
  }

  function when(iso: string): string {
    const d = new Date(iso);
    return isNaN(d.getTime()) ? "" : d.toLocaleString([], { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
  }

  /** The text split so @mentions can be highlighted, without any HTML. */
  function parts(c: Comment): Array<{ t: string; at: boolean }> {
    if (!c.mentions.length) return [{ t: c.text, at: false }];
    const out: Array<{ t: string; at: boolean }> = [];
    let rest = c.text;
    while (rest) {
      const lower = rest.toLowerCase();
      let best = -1;
      let name = "";
      for (const m of c.mentions) {
        const i = lower.indexOf("@" + m.toLowerCase());
        if (i >= 0 && (best < 0 || i < best)) { best = i; name = m; }
      }
      if (best < 0) { out.push({ t: rest, at: false }); break; }
      if (best > 0) out.push({ t: rest.slice(0, best), at: false });
      out.push({ t: rest.slice(best, best + name.length + 1), at: true });
      rest = rest.slice(best + name.length + 1);
    }
    return out;
  }

  /** What a thread is about, for its little label. */
  function about(c: Comment): { pin: boolean; n?: number; text: string } | null {
    if (isPinTarget(c.target)) return { pin: true, n: thread.numbers[c.target], text: c.place || "Pinned spot" };
    // The production chat needs no label: it's the Production tab on Home.
    if (c.target === GENERAL) return null;
    if (c.target.startsWith("general:")) return { pin: false, text: `${c.place || pageName(c.target.slice(8))} page` };
    return { pin: false, text: c.place || "Comment" };
  }
</script>

{#snippet mentionList()}
  <ul class="mention-list" role="listbox" aria-label="Mention someone">
    {#each mentionMatches as n, i (n)}
      <li role="option" aria-selected={mention?.index === i}>
        <button type="button" class:on={mention?.index === i} onpointerdown={(e) => { e.preventDefault(); pickMention(n); }}>
          <Avatar name={n} size={20} /> {n}
        </button>
      </li>
    {/each}
  </ul>
{/snippet}

{#snippet text_of(c: Comment)}
  <p class="text">{#each parts(c) as p, i (i)}{#if p.at}<mark>{p.t}</mark>{:else}{p.t}{/if}{/each}</p>
{/snippet}

<aside class="chat-panel card" aria-label="Chat">
  <header>
    <MessagesSquare size={18} aria-hidden="true" />
    <h2>Chat</h2>
    <button class="btn ghost small icon-only" onclick={close} aria-label="Close chat" title="Close"><X size={16} /></button>
  </header>

  {#if thread.open}
    <div class="focus">
      <span class="chip">{thread.open.title}</span>
      <button class="btn ghost small" onclick={() => (thread.open = null)}>Show this page</button>
    </div>
  {:else}
    <div class="seg" role="tablist" aria-label="Which messages">
      <button role="tab" aria-selected={thread.view === "here"} class:on={thread.view === "here"} onclick={() => (thread.view = "here")}>
        {onHome ? "Production" : "This page"}{#if openHere}<span class="n">{openHere}</span>{/if}
      </button>
      <button role="tab" aria-selected={thread.view === "all"} class:on={thread.view === "all"} onclick={() => (thread.view = "all")}>
        Everything{#if openAll}<span class="n">{openAll}</span>{/if}
      </button>
    </div>
    {#if thread.view === "all"}
      <div class="filters" aria-label="Show">
        <button class="chip" class:on={filter === "all"} onclick={() => (filter = "all")}>All</button>
        <button class="chip" class:on={filter === "pinned"} onclick={() => (filter = "pinned")}><MapPin size={12} aria-hidden="true" /> Pinned</button>
        {#each papers as p (p.key)}
          <button class="chip" class:on={filter === p.key} style:--c={colorOf(p.key)} onclick={() => (filter = p.key)}>{p.title}</button>
        {/each}
      </div>
    {/if}
  {/if}

  <div class="list" bind:this={listEl}>
    {#if !shown.length}
      <div class="empty">
        <MessagesSquare size={26} aria-hidden="true" />
        <p class="small muted">
          {#if thread.open}No messages about this yet.
          {:else if thread.view === "here" && onHome}No production messages yet. Write below to message the whole team.
          {:else if thread.view === "here"}Nothing on this page yet. Write below, or click the pin to point at a spot.
          {:else}No messages yet.{/if}
          Type @ and a name to mention someone.
        </p>
      </div>
    {/if}
    {#each shown as c (c.id)}
      {@const rs = repliesOf(c.id)}
      {@const open = thread.selected === c.id}
      {@const a = about(c)}
      <article class="thread" class:open class:resolved={c.resolved} data-thread={c.id}>
        <button class="head" onclick={() => pick(c)} aria-expanded={open}>
          <span class="meta"><Avatar name={c.author} size={22} /><strong>{c.author}</strong><span class="muted small">{when(c.at)}</span></span>
          {#if a}<span class="chip about" class:pin={a.pin} style:--c={colorOf(paperOf(c).key)}>{#if a.pin}<MapPin size={11} aria-hidden="true" />{#if a.n}{a.n} ·{/if}{/if} {a.text}</span>{/if}
          {#if open}{@render text_of(c)}{:else}<span class="text clamp">{c.text}</span>{/if}
          {#if !open && (rs.length || c.resolved)}
            <span class="small muted">{rs.length ? `${rs.length} ${rs.length === 1 ? "reply" : "replies"}` : ""}{rs.length && c.resolved ? " · " : ""}{c.resolved ? "Resolved" : ""}</span>
          {/if}
        </button>
        {#if open}
          {#if rs.length}
            <div class="replies">
              {#each rs as r (r.id)}
                <div class="reply">
                  <span class="meta"><Avatar name={r.author} size={18} /><strong>{r.author}</strong><span class="muted small">{when(r.at)}</span></span>
                  {@render text_of(r)}
                </div>
              {/each}
            </div>
          {/if}
          <form class="reply-form" onsubmit={(e) => reply(e, c)}>
            <textarea class="field" rows="2" placeholder="Reply…" bind:value={replyText} aria-label="Reply to {c.author}"
              oninput={(e) => findMention("reply", e.currentTarget)} onclick={(e) => findMention("reply", e.currentTarget)}
              onkeydown={(e) => { if (mentionKey(e)) return; if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) reply(e, c); }}></textarea>
            {#if mention?.which === "reply" && mentionMatches.length}{@render mentionList()}{/if}
            <div class="acts">
              {#if c.link && !onScreen(c)}
                <button type="button" class="btn ghost small" onclick={() => { thread.view = "here"; ongo(c); }} title="Go to the page this was left on"><ArrowRight size={14} aria-hidden="true" /> Go there</button>
              {/if}
              <button type="button" class="btn ghost small" onclick={() => run(api.resolveComment(c.id, !c.resolved))}>
                {#if c.resolved}<RotateCcw size={14} aria-hidden="true" /> Reopen{:else}<Check size={14} aria-hidden="true" /> Resolve{/if}
              </button>
              <button type="button" class="btn ghost small icon-only" onclick={() => run(api.removeComment(c.id))} aria-label="Delete this thread" title="Delete"><Trash2 size={14} /></button>
              <span class="grow"></span>
              <button class="btn primary small" disabled={!replyText.trim()}><Reply size={14} aria-hidden="true" /> Reply</button>
            </div>
          </form>
        {/if}
      </article>
    {/each}
    {#if resolvedCount}
      <button class="btn ghost small more" onclick={() => (showResolved = !showResolved)}>{showResolved ? "Hide" : "Show"} {resolvedCount} resolved</button>
    {/if}
  </div>

  <form class="compose" onsubmit={send}>
    {#if thread.draft}
      <div class="draft"><span class="chip pin"><MapPin size={12} aria-hidden="true" /> New pin on {thread.draft.label}</span>
        <button type="button" class="btn ghost small icon-only" onclick={() => (thread.draft = null)} aria-label="Remove the pin" title="Remove the pin"><X size={14} /></button></div>
    {/if}
    {#if !presence.me}
      <input class="field" bind:value={prefs.myName} placeholder="Your name" aria-label="Your name" />
    {/if}
    {#if mention?.which === "new" && mentionMatches.length}{@render mentionList()}{/if}
    <textarea class="field" bind:this={box} bind:value={text} rows="2" placeholder={dest.hint} aria-label="New message" onkeydown={onkey}
      oninput={(e) => findMention("new", e.currentTarget)} onclick={(e) => findMention("new", e.currentTarget)}></textarea>
    <div class="tools">
      <button type="button" class="pic" onclick={() => picker?.click()} disabled={!author.trim()}
        title={hasPicture ? "Change your picture" : "Add your picture"} aria-label={hasPicture ? "Change your picture" : "Add your picture"}>
        <Avatar name={author || "?"} size={28} />
        <span class="cam"><Camera size={10} aria-hidden="true" /></span>
      </button>
      <input type="file" accept="image/*" hidden bind:this={picker} onchange={setPicture} />
      <button type="button" class="btn small icon-only" class:on={thread.pinning || !!thread.draft} onclick={startPin}
        title="Pin to a spot: click anywhere on the page or in a pop-up" aria-label="Pin to a spot"><MapPin size={16} /></button>
      <span class="grow"></span>
      <span class="small muted keys">Ctrl+Enter</span>
      <button class="btn primary small" disabled={!text.trim()}><Send size={14} aria-hidden="true" /> Send</button>
    </div>
    {#if error}<p class="error small" role="alert">{error}</p>{/if}
  </form>
</aside>

<style>
  .chat-panel {
    position: fixed; right: 0.75rem; top: 0.75rem; bottom: 0.75rem; width: min(23rem, calc(100vw - 1.5rem)); z-index: 96;
    display: flex; flex-direction: column; padding: 0; overflow: hidden; box-shadow: var(--shadow-lift);
  }
  header { display: flex; align-items: center; gap: 0.5rem; padding: 0.7rem 0.8rem 0.4rem 1rem; color: var(--ink); }
  h2 { font-size: 1.05rem; margin: 0; flex: 1; }
  .icon-only { padding: 0.3rem; display: grid; place-items: center; }
  .seg { display: flex; gap: 0.2rem; padding: 0.2rem; margin: 0.2rem 0.8rem 0.5rem; background: var(--surface-2); border-radius: 999px; }
  .seg button {
    flex: 1; display: inline-flex; justify-content: center; align-items: center; gap: 0.35rem; border: 0; background: none; font: inherit;
    font-size: 0.86rem; font-weight: 650; color: var(--ink-2, var(--muted)); padding: 0.35rem 0.6rem; border-radius: 999px; cursor: var(--cur-pointer, pointer);
  }
  .seg button.on { background: var(--surface); color: var(--ink); box-shadow: var(--shadow); }
  .n { font-size: 0.7rem; background: var(--accent); color: var(--accent-ink, #fff); border-radius: 999px; padding: 0 0.38rem; min-width: 1.1rem; text-align: center; }
  .filters { display: flex; flex-wrap: wrap; gap: 0.3rem; padding: 0 0.8rem 0.5rem; }
  .focus { display: flex; align-items: center; justify-content: space-between; gap: 0.4rem; padding: 0 0.8rem 0.5rem; }
  .chip {
    display: inline-flex; align-items: center; gap: 0.25rem; font: inherit; font-size: 0.76rem; font-weight: 700; border-radius: 999px;
    padding: 0.15rem 0.55rem; background: var(--surface-2); color: var(--ink-2, var(--muted)); border: 1px solid transparent; width: fit-content; max-width: 100%;
    overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
  }
  button.chip { cursor: var(--cur-pointer, pointer); }
  button.chip.on { background: var(--surface); color: var(--ink); border-color: var(--accent); }
  .chip.pin { color: var(--ink); }
  /* Labels and filters take their page's color (Home card colors). */
  .chip[style*="--c"] { color: var(--c); background: color-mix(in srgb, var(--c) 13%, var(--surface)); }
  button.chip.on[style*="--c"] { border-color: var(--c); }
  .list { flex: 1; overflow: auto; border-top: 1px solid var(--border); }
  .empty { display: grid; justify-items: center; gap: 0.4rem; text-align: center; color: var(--muted); padding: 2rem 1.2rem; }
  .thread { border-bottom: 1px solid var(--border); }
  .thread.open { background: color-mix(in srgb, var(--accent) 6%, var(--surface)); }
  .thread.resolved { opacity: 0.7; }
  .head {
    width: 100%; text-align: left; display: grid; gap: 0.3rem; font: inherit; color: inherit; cursor: var(--cur-pointer, pointer);
    background: none; border: 0; padding: 0.6rem 0.9rem;
  }
  .head:focus-visible { outline: none; box-shadow: inset var(--focus); }
  .meta { display: flex; align-items: center; gap: 0.4rem; flex-wrap: wrap; }
  .text { margin: 0; white-space: pre-wrap; overflow-wrap: anywhere; }
  .text.clamp { overflow: hidden; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; }
  mark { background: color-mix(in srgb, var(--accent) 18%, transparent); color: inherit; border-radius: 4px; padding: 0 2px; font-weight: 650; }
  .replies { margin: 0 0.9rem 0.3rem 1.6rem; padding-left: 0.7rem; border-left: 2px solid var(--border); display: grid; gap: 0.5rem; }
  .reply { display: grid; gap: 0.15rem; }
  .reply-form { display: grid; gap: 0.4rem; padding: 0.3rem 0.9rem 0.7rem; }
  .acts, .tools { display: flex; align-items: center; gap: 0.35rem; flex-wrap: wrap; }
  .acts .btn, .tools .btn { display: inline-flex; align-items: center; gap: 0.3rem; }
  .grow { flex: 1; }
  .more { margin: 0.5rem 0.9rem; }
  .mention-list {
    list-style: none; margin: 0; padding: 0.25rem; display: grid; gap: 0.1rem; border: 1px solid var(--border);
    border-radius: var(--radius-sm); background: var(--surface); box-shadow: var(--shadow-lift);
  }
  .mention-list button {
    width: 100%; display: flex; align-items: center; gap: 0.45rem; border: 0; background: none; font: inherit; color: inherit;
    padding: 0.3rem 0.45rem; border-radius: var(--radius-sm); cursor: var(--cur-pointer, pointer); text-align: left;
  }
  .mention-list button.on, .mention-list button:hover { background: var(--surface-2); }
  .keys { white-space: nowrap; }
  .compose { display: grid; gap: 0.45rem; padding: 0.7rem 0.8rem 0.8rem; border-top: 1px solid var(--border); background: var(--surface); }
  .draft { display: flex; align-items: center; justify-content: space-between; gap: 0.3rem; }
  textarea { resize: vertical; font: inherit; min-height: 2.6rem; }
  .tools .on { background: var(--accent); color: var(--accent-ink); border-color: transparent; }
  .pic { position: relative; border: 0; background: none; padding: 0; cursor: var(--cur-pointer, pointer); border-radius: 50%; display: inline-flex; }
  .pic:disabled { cursor: var(--cur-default, default); opacity: 0.6; }
  .cam {
    position: absolute; right: -3px; bottom: -3px; width: 14px; height: 14px; border-radius: 50%;
    display: grid; place-items: center; background: var(--surface); border: 1px solid var(--border); color: var(--muted);
  }
  .error { color: var(--danger); font-weight: 600; margin: 0; }
  /* The panel slides over the page (the page doesn't reflow under it). A
     pop-up that's open, like a storyboard drawing, moves aside so the chat
     never covers it. */
  @media (min-width: 900px) {
    :global(html.chat-open .modal:not(.beside)) { right: 24rem; max-width: calc(100vw - 26rem); }
  }
</style>
