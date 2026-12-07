<script lang="ts">
  import { back } from "$lib/nav.svelte";
  import SectionIcon from "./SectionIcon.svelte";
  import SheetButton from "./SheetButton.svelte";
  import { FileX2, Trash2, WandSparkles } from "@lucide/svelte";
  import PageInfo from "./PageInfo.svelte";
  // The shot list: the shots you plan for each scene. You type every shot;
  // the app only numbers them (1A, 1B…) and keeps them with their scene.
  import { remote } from "$lib/remote.svelte";
  import { api, errorText } from "$lib/api";
  import { STRIP_KINDS, sceneNum, stripKind } from "$lib/strips";
  import type { SceneShots, Shot, ShotPatch } from "$lib/types";
  import Select from "./Select.svelte";
  import { SHOT_SIZES, fullSize, shortSize } from "$lib/shotSizes";
  import Cell from "./Cell.svelte";
  import PdfButton from "./PdfButton.svelte";
  import CommentButton from "./CommentButton.svelte";
  import PictureButton from "./PictureButton.svelte";

  let { onback }: { onback: () => void } = $props();

  let list = $state<SceneShots[]>([]);
  let error = $state("");
  let onlyPlanned = $state(false);

  // Shots whose scene was cut from the script, kept for review.
  let orphans = $state<Shot[]>([]);

  async function run(p: Promise<SceneShots[]>) {
    try {
      list = await p;
      orphans = await api.orphanShots();
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  $effect(() => {
    void remote.settled; // reload after changes from another computer
    void run(api.shotList());
  });

  const total = $derived(list.reduce((n, s) => n + s.shots.length, 0));
  const done = $derived(list.reduce((n, s) => n + s.shots.filter((x) => x.done).length, 0));
  const shown = $derived(onlyPlanned ? list.filter((s) => s.shots.length) : list);

  // Common choices; any text can be typed instead.
  /** Full names in the menu, short forms in the box; a size typed in an older version stays as a choice. */
  function sizeOptions(current: string) {
    const opts = SHOT_SIZES.map(([s, f]) => ({ value: s, label: `${f} (${s})`, short: s }));
    const v = shortSize(current);
    const extra = v && !SHOT_SIZES.some(([s]) => s === v) ? [{ value: v, label: v }] : [];
    return [{ value: "", label: "No size", short: "—" }, ...opts, ...extra];
  }
  const ANGLES = ["Eye level", "Low angle", "High angle", "Overhead", "Dutch angle", "Point of view"];
  const MOVES = ["Static", "Pan", "Tilt", "Dolly", "Tracking", "Handheld", "Gimbal", "Crane", "Zoom"];

  function save(s: Shot, patch: ShotPatch) {
    void run(api.updateShot(s.id, patch));
  }
</script>

<div class="view">
  <header class="bar">
    <button class="btn ghost" onclick={onback}>← {back.label}</button>
    <SectionIcon page="shot_list" />
    <h2>Shot List</h2>
    <PageInfo title="What is a shot list?"><p>Every camera setup you plan to film, scene by scene.</p><p><b>Size</b> is how much of the frame the subject fills, <b>angle</b> is where the camera looks from, and <b>movement</b> is how it moves. Pick a suggestion or type your own.</p></PageInfo>
    <span class="small muted">{total} shot{total === 1 ? "" : "s"} planned{total ? ` · ${done} filmed` : ""}</span>
    <label class="small"><input type="checkbox" bind:checked={onlyPlanned} /> Only scenes with shots</label>
    <SheetButton table="shots" name="Shot list" />
    <PdfButton name="Shot list" title="Save the shot list as a PDF for the camera team" write={(path, paper) => api.exportShotListPdf(path, paper)} />
  </header>
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <datalist id="shot-angles">{#each ANGLES as v}<option value={v}></option>{/each}</datalist>
  <datalist id="shot-moves">{#each MOVES as v}<option value={v}></option>{/each}</datalist>

  {#if list.length === 0}
    <div class="card empty"><p>Import a script first; each scene gets its own shot list.</p></div>
  {/if}

  {#if orphans.length}
    <section class="card scene orphans" aria-label="Shots whose scene is gone">
      <h3><FileX2 size={16} aria-hidden="true" /> Scene no longer in the script</h3>
      <p class="small muted">These shots belonged to a scene that was cut or whose heading was deleted. Remove the ones you don't need.</p>
      <ul>
        {#each orphans as x (x.id)}
          <li>
            <span class="strong">{[shortSize(x.size), x.angle, x.movement].filter(Boolean).join(", ") || "Shot"}</span>
            {#if x.description}<span class="muted">· {x.description}</span>{/if}
            <button class="btn ghost small" aria-label="Remove this shot" onclick={() => run(api.removeShot(x.id))}><Trash2 size={15} /></button>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  {#each shown as s (s.scene.sid)}
    <section class="card scene">
      <h3 style:--strip={STRIP_KINDS[stripKind(s.scene.int_ext, s.scene.time)].color}>
        <span class="num">{sceneNum(s.scene)}</span><span class="heading">{s.scene.heading}</span>
        <span class="cmt"><CommentButton target="scene:{s.scene.sid}" title="Scene {sceneNum(s.scene)}: {s.scene.set}" /></span>
      </h3>
      {#if s.shots.length}
        <table>
          <thead>
            <tr><th class="c">Done</th><th class="num-col">Shot</th><th>Size</th><th>Angle</th><th>Movement</th><th class="lens">Lens</th><th class="wide">Description</th><th>Notes</th><th class="tools-col"></th></tr>
          </thead>
          <tbody>
            {#each s.shots as x, i (x.id)}
              <tr class:filmed={x.done}>
                <td class="c"><input type="checkbox" checked={x.done} aria-label="Shot {x.number} filmed" onchange={(e) => save(x, { done: (e.currentTarget as HTMLInputElement).checked })} /></td>
                <td class="strong">{x.number}</td>
                <td title={x.size ? fullSize(x.size) : ""}><Select class="size-pick" value={shortSize(x.size)} placeholder="Size" label="Size of shot {x.number}" options={sizeOptions(x.size)} onchange={(v) => save(x, { size: v })} /></td>
                <td><Cell value={x.angle} placeholder="Angle" label="Angle of shot {x.number}" list="shot-angles" onsave={(v) => save(x, { angle: v })} /></td>
                <td><Cell value={x.movement} placeholder="Movement" label="Movement of shot {x.number}" list="shot-moves" onsave={(v) => save(x, { movement: v })} /></td>
                <td><Cell value={x.lens} placeholder="e.g. 35mm" label="Lens of shot {x.number}" width="5.5rem" onsave={(v) => save(x, { lens: v })} /></td>
                <td class="wide"><Cell value={x.description} placeholder="What we see" label="Description of shot {x.number}" onsave={(v) => save(x, { description: v })} />
                  {#if x.vfx}<div class="plate" title="What to film for the effects team: a clean background, green screen, tracking markers…"><span>VFX plate</span><Cell value={x.plate ?? ""} placeholder="e.g. clean plate, green screen" label="Plate note for shot {x.number}" onsave={(v) => save(x, { plate: v })} /></div>{/if}</td>
                <td><Cell value={x.notes} placeholder="Notes" label="Notes for shot {x.number}" onsave={(v) => save(x, { notes: v })} /></td>
                <td class="tools">
                  <button class="btn ghost small vfx" class:on={x.vfx} aria-pressed={!!x.vfx} aria-label="Shot {x.number} has visual effects" title={x.vfx ? "Has visual effects (on the Visual effects list)" : "Mark as a visual effects shot"} onclick={() => save(x, { vfx: !x.vfx })}><WandSparkles size={15} aria-hidden="true" /></button>
                  <PictureButton target="shot:{x.id}" title="Shot {x.number}" />
                  <button class="btn ghost small" disabled={i === 0} aria-label="Move shot {x.number} up" onclick={() => run(api.moveShot(x.id, i - 1))}>↑</button>
                  <button class="btn ghost small" disabled={i === s.shots.length - 1} aria-label="Move shot {x.number} down" onclick={() => run(api.moveShot(x.id, i + 1))}>↓</button>
                  <button class="btn ghost small" aria-label="Remove shot {x.number}" onclick={() => run(api.removeShot(x.id))}><Trash2 size={15} /></button>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
      <button class="btn ghost small add" onclick={() => run(api.addShot(s.scene.sid, {}))}>+ Add shot to scene {sceneNum(s.scene)}</button>
    </section>
  {/each}
</div>

<style>
  .view { min-height: 100vh; padding-bottom: 3rem; }
  .error { color: var(--danger); max-width: var(--page); margin: 0.5rem auto; padding: 0 1.2rem; }
  .empty { max-width: 64rem; margin: 1rem auto; padding: 1.2rem; }
  .scene { max-width: var(--page); margin: 1rem auto 0; padding: 0.9rem; display: grid; gap: 0.4rem; }
  h3 { display: flex; gap: 0.7rem; align-items: center; background: var(--strip); color: #1c2024; border: 1px solid rgb(0 0 0 / 0.15); border-radius: 6px; padding: 0.4rem 0.6rem; font-size: 0.92rem; }
  .heading { font-family: var(--font-script); font-weight: 700; }
  h3 .cmt { margin-left: auto; }
  h3 .cmt :global(.btn) { color: #1c2024; }
  .num { font-weight: 800; }
  /* Fixed layout keeps the table inside its card, so no sideways scroll bar. */
  table { width: 100%; border-collapse: collapse; font-size: 0.88rem; table-layout: fixed; }
  .num-col { width: 3.4rem; }
  .lens { width: 6rem; }
  .tools-col { width: 11.5rem; }
  .vfx { color: var(--ink-3); }
  .vfx.on { color: #00829f; }
  .plate { display: flex; align-items: center; gap: 0.3rem; margin-top: 0.15rem; }
  .plate span { font-size: 0.68rem; font-weight: 700; letter-spacing: 0.05em; text-transform: uppercase; color: #00829f; white-space: nowrap; }
  .plate > :global(:last-child) { flex: 1; }
  th { text-align: left; font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.06em; color: var(--ink-3); padding: 0.35rem; border-bottom: 2px solid var(--border); }
  td { padding: 0.1rem 0.15rem; border-bottom: 1px solid var(--border); vertical-align: middle; }
  .c { text-align: center; width: 3rem; }
  .strong { font-weight: 800; padding-left: 0.4rem; }
  .wide { width: 30%; }
  .tools { white-space: nowrap; }
  tr.filmed td { opacity: 0.55; }
  .add { justify-self: start; }
  .small { font-size: 0.8rem; }
  .btn.small { padding: 0.2rem 0.5rem; font-size: 0.8rem; }
  .orphans { border-color: #d18700; }
  .orphans h3 { display: flex; align-items: center; gap: 0.4rem; color: color-mix(in srgb, #d18700 70%, var(--ink)); }
  .orphans ul { list-style: none; margin: 0.4rem 0 0; padding: 0; display: grid; gap: 0.3rem; }
  .orphans li { display: flex; align-items: center; gap: 0.4rem; }
</style>
