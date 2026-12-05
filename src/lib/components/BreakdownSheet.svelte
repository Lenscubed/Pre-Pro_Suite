<script lang="ts">
  // A breakdown sheet: one page per scene listing everything it needs, in the
  // industry layout with a colored box per category. Built entirely from the
  // tags people accepted in the script; nothing here is typed twice.
  import { untrack } from "svelte";
  import { remote } from "$lib/remote.svelte";
  import { api, errorText } from "$lib/api";
  import type { CategoryStyle, DocumentMeta, Scene } from "$lib/types";
  import Mark from "./Mark.svelte";
  import PdfButton from "./PdfButton.svelte";
  import CommentButton from "./CommentButton.svelte";

  let { doc, palette, sid = null, onback }: {
    doc: DocumentMeta;
    palette: CategoryStyle[];
    sid?: string | null;
    onback: () => void;
  } = $props();

  let scenes = $state<Scene[]>([]);
  let index = $state(0);
  let error = $state("");
  let showSuggested = $state(false);

  $effect(() => {
    void remote.settled; // reload after changes from another computer
    // Stay on the scene being looked at when reloading.
    const keep = untrack(() => scenes[index]?.sid) ?? sid;
    api
      .scenes(doc.id)
      .then((s) => {
        scenes = s;
        const i = s.findIndex((x) => x.sid === keep);
        index = i >= 0 ? i : 0;
      })
      .catch((e) => (error = errorText(e)));
  });

  const scene = $derived(scenes[index] ?? null);
  const pages = $derived(scene ? `${Math.floor(scene.eighths / 8) || ""} ${scene.eighths % 8 ? `${scene.eighths % 8}/8` : ""}`.trim() : "");
  const groups = $derived(
    scene
      ? palette
          .map((c, position) => ({
            c,
            position,
            items: scene.tags.filter((t) => t.category === c.id && (showSuggested || t.status === "accepted")),
          }))
      : [],
  );
</script>

<div class="sheet-view">
  <header class="bar no-print">
    <button class="btn ghost" onclick={onback}>← Back</button>
    <h2>Breakdown sheets · {doc.title}</h2>
    <label class="small muted"><input type="checkbox" bind:checked={showSuggested} /> Include unreviewed suggestions</label>
    <button class="btn" disabled={index <= 0} onclick={() => index--}>← Prev</button>
    <select class="field" bind:value={index} aria-label="Scene">
      {#each scenes as s, i}<option value={i}>Scene {s.number}: {s.set}</option>{/each}
    </select>
    <button class="btn" disabled={index >= scenes.length - 1} onclick={() => index++}>Next →</button>
    {#if scene}<CommentButton small={false} target="scene:{scene.sid}" title="Scene {scene.number}: {scene.set}" />{/if}
    <PdfButton
      name={`${doc.title} - Breakdown sheets`}
      write={(path, paper) => api.exportBreakdownPdf(doc.id, path, showSuggested, paper)}
    />
  </header>
  {#if error}<p class="error">{error}</p>{/if}

  {#if scene}
    <article class="sheet card">
      <div class="title">
        <h1>Breakdown sheet</h1>
        <span class="muted">{doc.title}</span>
      </div>
      <dl class="facts">
        <div><dt>Scene</dt><dd class="big">{scene.number}</dd></div>
        <div><dt>Int / Ext</dt><dd>{scene.int_ext ?? "—"}</dd></div>
        <div class="wide"><dt>Set</dt><dd>{scene.set}</dd></div>
        <div><dt>Day / Night</dt><dd>{scene.time ?? "—"}</dd></div>
        <div><dt>Pages</dt><dd>{pages}</dd></div>
      </dl>
      <p class="heading">{scene.heading}</p>

      <div class="boxes">
        {#each groups as g (g.c.id)}
          <section class="box" style:--c={g.c.color}>
            <h3>{g.c.label}</h3>
            {#if g.items.length}
              <ul>
                {#each g.items as t}
                  <li class:pending={t.status === "suggested"}><Mark category={g.c} position={g.position} text={t.name} /></li>
                {/each}
              </ul>
            {:else}
              <p class="none">—</p>
            {/if}
          </section>
        {/each}
      </div>
      {#if scene.speaking.length}
        <p class="small muted">Speaking in this scene: {scene.speaking.join(", ")}</p>
      {/if}
    </article>
  {:else if !error}
    <p class="empty muted">This script has no scenes yet. Scenes start at each scene heading, like “INT. KITCHEN - NIGHT”.</p>
  {/if}
</div>

<style>
  .sheet-view { min-height: 100vh; }
  .bar { display: flex; align-items: center; gap: 0.6rem; padding: 0.7rem 1.2rem; border-bottom: 1px solid var(--border); background: var(--surface); flex-wrap: wrap; }
  .bar h2 { flex: 1; font-size: 1.05rem; }
  .sheet { max-width: 60rem; margin: 2rem auto; padding: 2rem; display: grid; gap: 1rem; }
  .title { display: flex; justify-content: space-between; align-items: baseline; border-bottom: 3px solid var(--ink); padding-bottom: 0.5rem; }
  .title h1 { font-size: 1.4rem; text-transform: uppercase; letter-spacing: 0.06em; }
  .facts { display: grid; grid-template-columns: 6rem 7rem 1fr 8rem 6rem; gap: 0; margin: 0; border: 1px solid var(--border); border-radius: var(--radius-sm); overflow: hidden; }
  .facts div { padding: 0.5rem 0.75rem; border-right: 1px solid var(--border); }
  .facts div:last-child { border-right: 0; }
  dt { font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.06em; color: var(--ink-3); font-weight: 700; }
  dd { margin: 0; font-weight: 650; }
  dd.big { font-size: 1.5rem; color: var(--accent); }
  .heading { font-family: var(--font-script); font-weight: 700; }
  .boxes { display: grid; grid-template-columns: repeat(3, 1fr); gap: 0.75rem; }
  .box { border: 2px solid var(--c); border-radius: var(--radius-sm); min-height: 6.5rem; overflow: hidden; }
  .box h3 {
    font-size: 0.75rem; text-transform: uppercase; letter-spacing: 0.06em; padding: 0.3rem 0.6rem;
    background: color-mix(in srgb, var(--c) 18%, transparent);
  }
  .box ul { list-style: none; margin: 0; padding: 0.5rem 0.6rem; display: grid; gap: 0.3rem; }
  .box li.pending { opacity: 0.55; }
  .none { padding: 0.5rem 0.6rem; color: var(--ink-3); }
  .empty { text-align: center; padding: 4rem; }
  .error { color: var(--danger); padding: 1rem; }
  @media print {
    .no-print { display: none; }
    .sheet { box-shadow: none; border: 0; margin: 0; max-width: none; }
    .box { break-inside: avoid; }
  }
</style>
