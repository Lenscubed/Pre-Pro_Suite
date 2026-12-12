<script lang="ts">
  import { recall, remember } from "$lib/lastSeen";
  import { keep } from "$lib/keep";
  import { offerUndo } from "$lib/saveStatus.svelte";
  import SaveStatus from "./SaveStatus.svelte";
  import LinkedButton from "./LinkedButton.svelte";
  import BackButton from "./BackButton.svelte";
  import SectionIcon from "./SectionIcon.svelte";
  import { Box, FileX2, Trash2, WandSparkles, X } from "@lucide/svelte";
  import { proOn } from "$lib/pro";
  import { proState } from "$lib/proState.svelte";
  import PageInfo from "./PageInfo.svelte";
  // The shot list: the shots you plan for each scene. You type every shot;
  // the app only numbers them (1A, 1B…) and keeps them with their scene.
  import { remote } from "$lib/remote.svelte";
  import { api, errorText } from "$lib/api";
  import { STRIP_KINDS, sceneNum, stripKind } from "$lib/strips";
  import type { SceneShots, Shot, ShotPatch } from "$lib/types";
  import Select from "./Select.svelte";
  import { fullSize, shortSize, sizeOptions } from "$lib/shotSizes";
  import Cell from "./Cell.svelte";
  import PdfButton from "./PdfButton.svelte";
  import CommentButton from "./CommentButton.svelte";
  import PictureButton from "./PictureButton.svelte";

  let { onback, onstoryboards }: { onback: () => void; onstoryboards?: () => void } = $props();
  // A one-time tip that blocking a shot in 3D can fill in its details.
  let tipSeen = $state(localStorage.getItem("prepro.tip3d") === "1");
  function hideTip() {
    tipSeen = true;
    localStorage.setItem("prepro.tip3d", "1");
  }

  let list = $state<SceneShots[]>(recall("shots.list", []));
  $effect(() => remember("shots.list", $state.snapshot(list)));
  let error = $state("");
  let onlyPlanned = $state(false);

  // Shots whose scene was cut from the script, kept for review.
  let orphans = $state<Shot[]>([]);

  /** Deletes a shot, with Undo in the Saved note. */
  async function removeShot(id: string, number = "") {
    await run(api.removeShot(id));
    if (!error) offerUndo(number ? `shot ${number}` : "the shot", () => run(api.shotList()));
  }

  async function run(p: Promise<SceneShots[]>) {
    try {
      list = keep(list, await p);
      orphans = keep(orphans, await api.orphanShots());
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
  const ANGLES = ["Eye level", "Low angle", "High angle", "Overhead", "Dutch angle", "Point of view"];
  const MOVES = ["Static", "Pan", "Tilt", "Dolly", "Tracking", "Handheld", "Gimbal", "Crane", "Zoom"];

  function save(s: Shot, patch: ShotPatch) {
    void run(api.updateShot(s.id, patch));
  }
  // Effects shots and plate notes are an advanced tool (on for Indie and Union shoots).
  const vfxOn = $derived(proOn(proState.pro, "visual_effects"));
</script>

<div class="view">
  <header class="bar">
    <BackButton {onback} />
    <SectionIcon page="shot_list" />
    <h2>Shot List</h2>
    <PageInfo page="shot_list" />
    <span class="small muted">{total} shot{total === 1 ? "" : "s"} planned{total ? ` · ${done} filmed` : ""}</span>
    <label class="small"><input type="checkbox" bind:checked={onlyPlanned} /> Only scenes with shots</label>
    {#if onstoryboards}<button class="btn" onclick={onstoryboards} title="Place people and props in 3D on the Storyboards page and frame each shot. It can fill in the lens, size, and angle here."><Box size={16} aria-hidden="true" /> Block shots in 3D</button>{/if}
    <SaveStatus />
    <PdfButton sheet={{ table: "shots", name: "Shot list" }} name="Shot list" title="Save the shot list as a PDF for the camera team" write={(path, paper) => api.exportShotListPdf(path, paper)} />
  </header>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if onstoryboards && !tipSeen && total > 0}
    <p class="tip small" role="note"><Box size={15} aria-hidden="true" /> Tip: you can also plan a shot by blocking it in 3D on Storyboards. The lens, size, and angle come back here.
      <button class="btn ghost small icon-only" onclick={hideTip} aria-label="Hide this tip"><X size={14} /></button></p>
  {/if}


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
            <button class="btn ghost small" aria-label="Remove this shot" onclick={() => removeShot(x.id)}><Trash2 size={15} /></button>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  {#each shown as s (s.scene.sid)}
    <section class="card scene" data-scene={s.scene.sid}>
      <h3 style:--strip={STRIP_KINDS[stripKind(s.scene.int_ext, s.scene.time)].color}>
        <span class="num">{sceneNum(s.scene)}</span><span class="heading">{s.scene.heading}</span>
        <span class="cmt"><LinkedButton sid={s.scene.sid} /><CommentButton target="scene:{s.scene.sid}" title="Scene {sceneNum(s.scene)}: {s.scene.set}" /></span>
      </h3>
      {#if s.shots.length}
        <div class="table-scroll">
        <table>
          <thead>
            <tr><th class="c">Done</th><th class="num-col">Shot</th><th>Size</th><th>Angle</th><th>Movement</th><th class="lens">Lens</th><th class="wide">Description</th><th>Notes</th><th class="tools-col"></th></tr>
          </thead>
          <tbody>
            {#each s.shots as x, i (x.id)}
              <tr class:filmed={x.done} data-pin="shot:{x.id}" data-pin-label="Shot {x.number}">
                <td class="c"><input type="checkbox" checked={x.done} aria-label="Shot {x.number} filmed" onchange={(e) => save(x, { done: (e.currentTarget as HTMLInputElement).checked })} /></td>
                <td class="strong">{x.number}</td>
                <td title={x.size ? fullSize(x.size) : ""}><Select class="size-pick" value={shortSize(x.size)} placeholder="Size" label="Size of shot {x.number}" options={sizeOptions(x.size)} onchange={(v) => save(x, { size: v })} /></td>
                <td><Cell value={x.angle} placeholder="Angle" label="Angle of shot {x.number}" options={ANGLES} onsave={(v) => save(x, { angle: v })} /></td>
                <td><Cell value={x.movement} placeholder="Movement" label="Movement of shot {x.number}" options={MOVES} onsave={(v) => save(x, { movement: v })} /></td>
                <td><Cell value={x.lens} placeholder="e.g. 35mm" label="Lens of shot {x.number}" width="5.5rem" onsave={(v) => save(x, { lens: v })} /></td>
                <td class="wide"><Cell value={x.description} placeholder="What we see" label="Description of shot {x.number}" onsave={(v) => save(x, { description: v })} />
                  {#if x.vfx}<div class="plate" title="What to film for the effects team: a clean background, green screen, tracking markers…"><span>VFX plate</span><Cell value={x.plate ?? ""} placeholder="e.g. clean plate, green screen" label="Plate note for shot {x.number}" onsave={(v) => save(x, { plate: v })} /></div>{/if}</td>
                <td><Cell value={x.notes} placeholder="Notes" label="Notes for shot {x.number}" onsave={(v) => save(x, { notes: v })} /></td>
                <td class="tools">
                  {#if vfxOn || x.vfx}<button class="btn ghost small vfx" class:on={x.vfx} aria-pressed={!!x.vfx} aria-label="Shot {x.number} has visual effects" title={x.vfx ? "Has visual effects (on the Visual effects list)" : "Mark as a visual effects shot"} onclick={() => save(x, { vfx: !x.vfx })}><WandSparkles size={15} aria-hidden="true" /></button>{/if}
                  <PictureButton target="shot:{x.id}" title="Shot {x.number}" />
                  <button class="btn ghost small quiet" disabled={i === 0} aria-label="Move shot {x.number} up" onclick={() => run(api.moveShot(x.id, i - 1))}>↑</button>
                  <button class="btn ghost small quiet" disabled={i === s.shots.length - 1} aria-label="Move shot {x.number} down" onclick={() => run(api.moveShot(x.id, i + 1))}>↓</button>
                  <button class="btn ghost small quiet" aria-label="Remove shot {x.number}" onclick={() => removeShot(x.id, x.number)}><Trash2 size={15} /></button>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
        </div>
      {/if}
      <button class="btn ghost small add" onclick={() => run(api.addShot(s.scene.sid, {}))}>+ Add shot to scene {sceneNum(s.scene)}</button>
    </section>
  {/each}
</div>

<style>
  .bar .btn { display: inline-flex; align-items: center; gap: 0.35rem; }
  .tip { max-width: var(--page); margin: 0.8rem auto 0; padding: 0.5rem 0.8rem; display: flex; align-items: center; gap: 0.5rem; border-radius: var(--radius-sm); background: var(--surface); border: 1px solid var(--border); }
  .tip :global(.btn) { margin-left: auto; }
  .view { min-height: var(--pane-h, 100vh); padding-bottom: 3rem; }
  .error { color: var(--danger); max-width: var(--page); margin: 0.5rem auto; padding: 0 1.2rem; }
  .empty { max-width: 64rem; margin: 1rem auto; padding: 1.2rem; }
  .scene { max-width: var(--page); margin: 1rem auto 0; padding: var(--pad-tight); display: grid; gap: 0.4rem; }
  h3 { display: flex; gap: 0.7rem; align-items: center; background: var(--strip); color: #1c2024; border: 1px solid rgb(0 0 0 / 0.15); border-radius: 6px; padding: 0.4rem 0.6rem; font-size: 0.92rem; }
  .heading { font-family: var(--font-script); font-weight: 700; }
  h3 .cmt { margin-left: auto; }
  h3 .cmt :global(.btn) { color: #1c2024; }
  .num { font-weight: 800; }
  /* Fixed layout keeps the table inside its card on wide windows; narrow
     ones scroll it sideways instead of squashing the columns together. */
  /* Only scrolls when the table really is wider; overflow-y hidden stops a one-pixel
     spill (a focus ring) from showing scrollbars on every row in some web views. */
  .table-scroll { overflow-x: auto; overflow-y: hidden; scrollbar-width: thin; }
  table { width: 100%; min-width: 54rem; border-collapse: collapse; font-size: 0.88rem; table-layout: fixed; }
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
