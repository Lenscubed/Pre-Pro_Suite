<script lang="ts">
  import { X } from "@lucide/svelte";
  // A comment thread on one thing: a scene, a shoot day, a shot. Anyone on
  // the production can comment, even people who can only view.
  import { onMount } from "svelte";
  import { api, errorText } from "$lib/api";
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

  async function load() {
    try {
      list = await api.comments(target);
    } catch (e) {
      error = errorText(e);
    }
  }

  onMount(() => {
    load();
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
    await run(api.addComment(target, author, text));
    if (!error) text = "";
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

  const open = $derived(list.filter((c) => !c.resolved));
  const resolved = $derived(list.filter((c) => c.resolved));
</script>

<aside class="thread card" aria-label="Comments on {title}">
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
        <div class="meta"><strong>{c.author}</strong> <span class="muted small">{when(c.at)}</span></div>
        <p class="text">{#each parts(c) as p, i (i)}{#if p.at}<mark>{p.t}</mark>{:else}{p.t}{/if}{/each}</p>
        <div class="acts">
          <button class="btn ghost small" onclick={() => run(api.resolveComment(c.id, true))}>Resolve</button>
          <button class="btn ghost small" onclick={() => run(api.removeComment(c.id))} aria-label="Delete comment by {c.author}">Delete</button>
        </div>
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
            <div class="meta"><strong>{c.author}</strong> <span class="muted small">{when(c.at)}</span></div>
            <p class="text">{c.text}</p>
            <div class="acts"><button class="btn ghost small" onclick={() => run(api.resolveComment(c.id, false))}>Reopen</button></div>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}

  <form onsubmit={post}>
    {#if !presence.me}
      <input class="field" bind:value={prefs.myName} placeholder="Your name" aria-label="Your name" />
    {/if}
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
  .acts { display: flex; gap: 0.3rem; }
  form { display: grid; gap: 0.4rem; margin-top: auto; }
  textarea { resize: vertical; font: inherit; }
  .send { display: flex; justify-content: space-between; align-items: center; }
  .error { color: var(--danger); font-weight: 600; }
</style>
