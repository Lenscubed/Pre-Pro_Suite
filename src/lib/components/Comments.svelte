<script lang="ts">
  import { X, Reply, Camera } from "@lucide/svelte";
  // Comments on one thing: a scene, a shoot day, a shot, a pinned spot.
  // Anyone on the production can comment, even people who can only view.
  // Replies hang under the first comment of a thread.
  import { onMount } from "svelte";
  import { api, errorText } from "$lib/api";
  import { avatarData, refreshAvatars, thread, GENERAL } from "$lib/comments.svelte";
  import Avatar from "./Avatar.svelte";
  import { prefs } from "$lib/prefs.svelte";
  import { presence, remote } from "$lib/remote.svelte";
  import type { Comment } from "$lib/types";

  let { target, title, onclose, onchange }: {
    target: string;
    title: string;
    onclose: () => void;
    onchange?: () => void;
  } = $props();

  let list = $state<Comment[]>([]);
  let text = $state("");
  let error = $state("");
  let showResolved = $state(false);
  let box = $state<HTMLTextAreaElement>();
  let replyTo = $state<string | null>(null);
  let replyText = $state("");
  let picker = $state<HTMLInputElement>();

  async function load() {
    try {
      list = await api.comments(target);
    } catch (e) {
      error = errorText(e);
    }
  }

  onMount(() => {
    load();
    void refreshAvatars();
    box?.focus();
  });
  $effect(() => {
    void remote.settled; // others' comments arrive while the thread is open
    void target;
    load();
  });

  // Signed with the name the sync server knows, or one typed here once.
  const author = $derived(presence.me || prefs.myName);

  async function run(p: Promise<Comment[]>) {
    try {
      list = await p;
      error = "";
      onchange?.();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function post(e: Event) {
    e.preventDefault();
    if (!text.trim()) return;
    if (!presence.me) prefs.apply();
    await run(api.addComment({ target, author, text, place: title, link: target === GENERAL ? "" : thread.link }));
    if (!error) text = "";
  }

  async function reply(e: Event, parent: string) {
    e.preventDefault();
    if (!replyText.trim()) return;
    if (!presence.me) prefs.apply();
    await run(api.addComment({ target, author, text: replyText, parent, place: title, link: target === GENERAL ? "" : thread.link }));
    if (!error) {
      replyText = "";
      replyTo = null;
    }
  }

  async function setPicture(e: Event) {
    const file = (e.currentTarget as HTMLInputElement).files?.[0];
    (e.currentTarget as HTMLInputElement).value = "";
    if (!file) return;
    try {
      if (!presence.me) prefs.apply();
      thread.avatars = await api.setAvatar(author, await avatarData(file));
      error = "";
    } catch (err) {
      error = errorText(err);
    }
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) post(e);
    if (e.key === "Escape") onclose();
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

  const open = $derived(list.filter((c) => !c.resolved && !c.parent));
  const resolved = $derived(list.filter((c) => c.resolved && !c.parent));
  const repliesTo = (id: string) => list.filter((c) => c.parent === id);
  const hasPicture = $derived(!!thread.avatars[author.trim().toLowerCase()]);
</script>

{#snippet note(c: Comment)}
  <div class="meta"><Avatar name={c.author} size={c.parent ? 22 : 28} /><strong>{c.author}</strong> <span class="muted small">{when(c.at)}</span></div>
  <p class="text">{#each parts(c) as p, i (i)}{#if p.at}<mark>{p.t}</mark>{:else}{p.t}{/if}{/each}</p>
{/snippet}

<aside class="thread card side-panel" aria-label="Comments on {title}">
  <header>
    <div>
      <p class="eyebrow">Comments</p>
      <h3>{title}</h3>
    </div>
    <button class="btn ghost small" onclick={onclose} aria-label="Close comments"><X size={15} /></button>
  </header>

  {#if !open.length && !resolved.length}
    <p class="small muted">No comments yet. Ask a question or leave a note for the crew. Type @ and a name to mention someone.</p>
  {/if}
  <ul>
    {#each open as c (c.id)}
      <li>
        {@render note(c)}
        {#each repliesTo(c.id) as r (r.id)}
          <div class="reply">{@render note(r)}</div>
        {/each}
        {#if replyTo === c.id}
          <form class="reply-form" onsubmit={(e) => reply(e, c.id)}>
            <!-- svelte-ignore a11y_autofocus -->
            <textarea class="field" bind:value={replyText} rows="2" placeholder="Reply…" aria-label="Reply to {c.author}" autofocus
              onkeydown={(e) => { if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) reply(e, c.id); if (e.key === "Escape") { e.stopPropagation(); replyTo = null; } }}></textarea>
            <div class="send">
              <button type="button" class="btn ghost small" onclick={() => (replyTo = null)}>Cancel</button>
              <button class="btn primary small" disabled={!replyText.trim()}>Reply</button>
            </div>
          </form>
        {:else}
        <div class="acts">
          <button class="btn ghost small" onclick={() => { replyTo = c.id; replyText = ""; }}><Reply size={14} aria-hidden="true" /> Reply</button>
          <button class="btn ghost small" onclick={() => run(api.resolveComment(c.id, true))}>Resolve</button>
          <button class="btn ghost small" onclick={() => run(api.removeComment(c.id))} aria-label="Delete comment by {c.author}">Delete</button>
        </div>
        {/if}
      </li>
    {/each}
  </ul>
  {#if resolved.length}
    <button class="btn ghost small" onclick={() => (showResolved = !showResolved)}>
      {showResolved ? "Hide" : "Show"} {resolved.length} resolved
    </button>
    {#if showResolved}
      <ul class="done">
        {#each resolved as c (c.id)}
          <li>
            {@render note(c)}
            {#each repliesTo(c.id) as r (r.id)}
              <div class="reply">{@render note(r)}</div>
            {/each}
            <div class="acts"><button class="btn ghost small" onclick={() => run(api.resolveComment(c.id, false))}>Reopen</button></div>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}

  <form onsubmit={post}>
    <div class="me">
      <button type="button" class="pic" onclick={() => picker?.click()} disabled={!author.trim()}
        title={hasPicture ? "Change your picture" : "Add your picture"} aria-label={hasPicture ? "Change your picture" : "Add your picture"}>
        <Avatar name={author || "?"} size={30} />
        <span class="cam"><Camera size={11} aria-hidden="true" /></span>
      </button>
      <input type="file" accept="image/*" hidden bind:this={picker} onchange={setPicture} />
      {#if presence.me}
        <span class="small"><strong>{presence.me}</strong></span>
      {:else}
        <input class="field" bind:value={prefs.myName} placeholder="Your name" aria-label="Your name" />
      {/if}
    </div>
    <textarea class="field" bind:this={box} bind:value={text} rows="3" placeholder="Write a comment…" aria-label="New comment" onkeydown={keydown}></textarea>
    <div class="send">
      <span class="small muted">Ctrl+Enter to send</span>
      <button class="btn primary small" disabled={!text.trim()}>Comment</button>
    </div>
  </form>
  {#if error}<p class="error small" role="alert">{error}</p>{/if}
</aside>

<style>
  .thread {
    position: fixed; right: 1rem; top: 4.5rem; bottom: 1rem; width: min(24rem, calc(100vw - 2rem)); z-index: 15;
    padding: 1rem; display: flex; flex-direction: column; gap: 0.6rem; overflow: auto; box-shadow: var(--shadow-lift);
  }
  header { display: flex; justify-content: space-between; align-items: start; gap: 0.5rem; }
  .eyebrow { text-transform: uppercase; letter-spacing: 0.08em; font-size: 0.7rem; font-weight: 700; color: var(--accent); margin: 0; }
  h3 { font-size: 1rem; margin: 0; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.6rem; }
  li { border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 0.55rem 0.7rem; }
  .done li { opacity: 0.7; }
  .text { margin: 0.25rem 0; white-space: pre-wrap; overflow-wrap: anywhere; }
  mark { background: color-mix(in srgb, var(--accent) 18%, transparent); color: inherit; border-radius: 4px; padding: 0 2px; font-weight: 600; }
  .acts { display: flex; gap: 0.3rem; flex-wrap: wrap; }
  .acts .btn { display: inline-flex; align-items: center; gap: 0.25rem; }
  .meta { display: flex; align-items: center; gap: 0.45rem; }
  .reply { margin: 0.4rem 0 0 1.2rem; padding-left: 0.6rem; border-left: 2px solid var(--border); }
  .reply-form { margin: 0.4rem 0 0.2rem 1.2rem; }
  .me { display: flex; align-items: center; gap: 0.5rem; }
  .me .field { flex: 1; }
  .pic { position: relative; border: 0; background: none; padding: 0; cursor: var(--cur-pointer, pointer); border-radius: 50%; display: inline-flex; }
  .pic:disabled { cursor: var(--cur-default, default); opacity: 0.6; }
  .cam {
    position: absolute; right: -3px; bottom: -3px; width: 15px; height: 15px; border-radius: 50%;
    display: grid; place-items: center; background: var(--surface); border: 1px solid var(--border); color: var(--muted);
  }
  form { display: grid; gap: 0.4rem; margin-top: auto; }
  textarea { resize: vertical; font: inherit; }
  .send { display: flex; justify-content: space-between; align-items: center; }
  .error { color: var(--danger); font-weight: 600; }
</style>
