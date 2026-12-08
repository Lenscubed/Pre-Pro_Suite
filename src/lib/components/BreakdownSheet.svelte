<script lang="ts">
  import SaveStatus from "./SaveStatus.svelte";
  import FilmTerm from "./FilmTerm.svelte";
  import { pageName } from "$lib/words";
  import { tidyName } from "$lib/tidyName";
  import LinkedButton from "./LinkedButton.svelte";
  import BackButton from "./BackButton.svelte";
  import PageInfo from "./PageInfo.svelte";
  import Select from "./Select.svelte";
  import SectionIcon from "./SectionIcon.svelte";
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

  let { doc, palette, sid = null, onback, backTo = "Home" }: {
    doc: DocumentMeta;
    palette: CategoryStyle[];
    sid?: string | null;
    onback: () => void;
    backTo?: string;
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

  async function saveSynopsis(sid: string, text: string) {
    try {
      await api.setSynopsis(sid, text);
      const s = scenes.find((x) => x.sid === sid);
      if (s) s.synopsis = text.split(/\s+/).filter(Boolean).join(" ");
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }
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
    <BackButton {onback} label={backTo} />
    <SectionIcon page="breakdown" />
    <h2>{pageName("breakdown")} · {doc.title}<FilmTerm page="breakdown" /></h2>
    <PageInfo page="breakdown" />
    <label class="small muted"><input type="checkbox" bind:checked={showSuggested} /> Include unreviewed suggestions</label>
    <button class="btn" disabled={index <= 0} onclick={() => index--}>← Prev</button>
    <Select value={String(index)} label="Scene" options={scenes.map((s, i) => ({ value: String(i), label: `Scene ${s.number}: ${s.set}` }))} onchange={(v) => (index = Number(v))} />
    <button class="btn" disabled={index >= scenes.length - 1} onclick={() => index++}>Next →</button>
    {#if scene}<LinkedButton sid={scene.sid} small={false} />{/if}
    {#if scene}<CommentButton small={false} target="scene:{scene.sid}" title="Scene {scene.number}: {scene.set}" />{/if}
    <SaveStatus />
    <PdfButton
      sheet={{ table: "breakdown", name: "Breakdown" }}
      name={`${doc.title} - Breakdown sheets`}
      write={(path, paper) => api.exportBreakdownPdf(doc.id, path, showSuggested, paper)}
    />
  </header>
  {#if error}<p class="error">{error}</p>{/if}

  {#if scene}
    <article class="sheet card">
      <div class="title">
        <h1>Breakdown sheet</h1>
        <span class="muted">{doc.title} · <strong>Sheet {index + 1} of {scenes.length}</strong></span>
      </div>
      <dl class="facts">
        <div><dt>Scene</dt><dd class="big">{scene.number}</dd></div>
        <div><dt>Int / Ext</dt><dd>{scene.int_ext ?? "—"}</dd></div>
        <div class="wide"><dt>Set</dt><dd>{scene.set}</dd></div>
        <div><dt>Day / Night</dt><dd>{scene.time ?? "—"}</dd></div>
        <div><dt>Pages</dt><dd>{pages}</dd></div>
      </dl>
      <p class="heading">{scene.heading}</p>
      <label class="synopsis">
        <span>Synopsis</span>
        <input class="field" value={scene.synopsis} maxlength="160" placeholder="One line on what happens, in your words"
          title="A short description that shows on this sheet, the stripboard, and call sheets"
          onchange={(e) => saveSynopsis(scene.sid, e.currentTarget.value)}
          onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
      </label>

      <div class="boxes">
        {#each groups as g (g.c.id)}
          <section class="box" style:--c={g.c.color}>
            <h3>{g.c.label}</h3>
            {#if g.items.length}
              <ul>
                {#each g.items as t}
                  <li class:pending={t.status === "suggested"}><Mark category={g.c} position={g.position} text={tidyName(g.c.id, t.name)} /></li>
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
  .synopsis { display: grid; grid-template-columns: auto 1fr; align-items: center; gap: 0.6rem; }
  .synopsis span { font-size: 0.7rem; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-2); }
  @media print { .synopsis .field { border: none; padding: 0; } }
  .sheet-view { min-height: var(--pane-h, 100vh); }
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
