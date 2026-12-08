<script lang="ts">
  import SaveStatus from "./SaveStatus.svelte";
  import BackButton from "./BackButton.svelte";
  import PageInfo from "./PageInfo.svelte";
  import SectionIcon from "./SectionIcon.svelte";
  // A department list: every accepted element of one category with the
  // scenes it appears in. Updates itself as tags are accepted in the script.
  import { remote } from "$lib/remote.svelte";
  import { api, errorText } from "$lib/api";
  import type { CategoryStyle, DepartmentItem, Shot } from "$lib/types";
  import { WandSparkles } from "@lucide/svelte";
  import { sceneNum } from "$lib/strips";
  import { shortSize } from "$lib/shotSizes";
  import Mark from "./Mark.svelte";
  import PdfButton from "./PdfButton.svelte";

  let { palette, category = "props", onback }: { palette: CategoryStyle[]; category?: string; onback: () => void } = $props();

  let selected = $state("");
  let items = $state<DepartmentItem[]>([]);
  let error = $state("");

  $effect(() => {
    if (!selected) selected = category;
  });

  // The visual effects list also gathers shots marked VFX, with their plate notes.
  let vfxShots = $state<Array<{ shot: Shot; scene: string }>>([]);
  const isVfx = $derived(selected === "visual_effects");

  function reload() {
    api
      .department(selected)
      .then((d) => (items = d))
      .catch((e) => (error = errorText(e)));
    if (selected === "visual_effects")
      api
        .shotList()
        .then((l) => (vfxShots = l.flatMap((s) => s.shots.filter((x) => x.vfx).map((shot) => ({ shot, scene: sceneNum(s.scene) })))))
        .catch(() => {});
  }

  $effect(() => {
    if (!selected) return;
    void remote.settled; // reload after changes from another computer
    reload();
  });

  async function setPost(id: string, inPost: boolean) {
    try {
      await api.updateElement(id, { in_post: inPost });
      reload();
    } catch (e) {
      error = errorText(e);
    }
  }

  /** On the visual effects list, each item keeps its own category's color. */
  const styleOf = (category: string) => palette.find((c) => c.id === category);
  const positionOf = (category: string) => palette.findIndex((c) => c.id === category);

  const cat = $derived(palette.find((c) => c.id === selected));
  const position = $derived(palette.findIndex((c) => c.id === selected));
</script>

<div class="dept">
  <header class="bar no-print">
    <BackButton {onback} />
    <SectionIcon page="department" />
    <h2>Department Lists</h2>
    <PageInfo page="departments" />
    <SaveStatus />
    <PdfButton
      name={`${cat?.label ?? "Department"} list`}
      write={(path, paper) => api.exportDepartmentPdf(selected, path, paper)}
    />
  </header>
  <nav class="tabs no-print" aria-label="Departments">
    {#each palette as c}
      <button class:on={c.id === selected} style:--c={c.color} onclick={() => (selected = c.id)}>{c.label}</button>
    {/each}
  </nav>
  {#if error}<p class="error">{error}</p>{/if}

  <article class="card list">
    <h1 style:color={cat ? `color-mix(in srgb, ${cat.color} 70%, var(--ink))` : undefined}>{cat?.label ?? selected}</h1>
    {#if items.length === 0}
      <p class="muted">Nothing here yet. Accept {cat?.label.toLowerCase() ?? "tags"} in the script, or add them by hand in the catalog on Home.</p>
    {:else}
      <table>
        <thead><tr><th>Item</th><th>Notes</th><th>Scenes</th><th title="One total for all its scenes, in eighths of a page: 1 3/8 is one and three-eighths pages">Total pages</th><th class="no-print"></th></tr></thead>
        <tbody>
          {#each items as it (it.element.id)}
            {@const own = styleOf(it.element.category)}
            <tr>
              <td>{#if own}<Mark category={own} position={positionOf(it.element.category)} text={it.element.name} />{/if}{#if isVfx && it.element.category !== "visual_effects"}<span class="from small">{own?.label}, done in post</span>{/if}</td>
              <td class="muted">{it.element.notes}</td>
              <td>{it.scenes.length ? it.scenes.join(", ") : "—"}</td>
              <td class="num">{it.eighths ? `${Math.floor(it.eighths / 8) || ""} ${it.eighths % 8 ? `${it.eighths % 8}/8` : ""}`.trim() : "—"}</td>
              <td class="no-print act">
                {#if isVfx && it.element.in_post}
                  <button class="btn ghost small" onclick={() => setPost(it.element.id, false)} title="Put it back on its on-set department list and call sheets">Back on set</button>
                {:else if !isVfx && selected !== "cast"}
                  <button class="btn ghost small post-btn" onclick={() => setPost(it.element.id, true)} title="Done in post: move it to the visual effects list, off on-set lists and call sheets" aria-label="{it.element.name} is done in post"><WandSparkles size={14} aria-hidden="true" /></button>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
    {#if isVfx}
      <h3>Shots with Visual Effects</h3>
      {#if vfxShots.length === 0}
        <p class="muted small">Mark shots as VFX on the shot list, with a plate note for what to film for the effects team.</p>
      {:else}
        <table>
          <thead><tr><th>Shot</th><th>Size</th><th>Description</th><th title="What to film for the effects team: a clean background, green screen…">Plate</th></tr></thead>
          <tbody>
            {#each vfxShots as v (v.shot.id)}
              <tr><td class="strong">{v.shot.number}</td><td>{shortSize(v.shot.size) || "—"}</td><td>{v.shot.description || "—"}</td><td>{v.shot.plate || "—"}</td></tr>
            {/each}
          </tbody>
        </table>
      {/if}
    {/if}
  </article>
</div>

<style>
  .tabs { display: flex; flex-wrap: wrap; gap: 0.35rem; padding: 1rem 1.2rem 0; max-width: var(--page); margin: 0 auto; }
  .tabs button {
    border: 1.5px solid var(--c); background: transparent; color: var(--ink); border-radius: 999px;
    padding: 0.2rem 0.7rem; font-weight: 600; font-size: 0.82rem; cursor: var(--cur-pointer, pointer);
  }
  .tabs button.on { background: color-mix(in srgb, var(--c) 22%, transparent); }
  .list { max-width: var(--page); margin: 1rem auto 3rem; padding: 1.5rem; display: grid; gap: 1rem; }
  table { width: 100%; border-collapse: collapse; }
  th { text-align: left; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.06em; color: var(--ink-3); padding: 0.4rem; border-bottom: 2px solid var(--border); }
  td { padding: 0.55rem 0.4rem; border-bottom: 1px solid var(--border); vertical-align: middle; }
  .num { font-variant-numeric: tabular-nums; white-space: nowrap; }
  .error { color: var(--danger); padding: 1rem; }
  .from { margin-left: 0.5rem; color: var(--ink-3); }
  .act { text-align: right; width: 1%; white-space: nowrap; }
  .post-btn { color: var(--ink-3); }
  .strong { font-weight: 700; }
  h3 { font-size: 0.95rem; margin: 0.6rem 0 0; }
  @media print { .no-print { display: none; } .list { box-shadow: none; border: 0; } }
</style>
