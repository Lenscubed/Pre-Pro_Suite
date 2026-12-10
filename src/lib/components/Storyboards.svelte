<script lang="ts">
  import SaveStatus from "./SaveStatus.svelte";
  import LinkedButton from "./LinkedButton.svelte";
  import BackButton from "./BackButton.svelte";
  import SectionIcon from "./SectionIcon.svelte";
  // Storyboards: a picture of each planned shot, so everyone sees the same
  // frame. Draw it here or add a picture (a sketch, a photo, a phone snap of
  // a paper drawing). Every frame belongs to a shot on the shot list; the app
  // never draws or suggests one.
  import { Brush, ImagePlus, Pencil, Trash2, ChevronLeft, ChevronRight, Clapperboard, Box, Map as MapIcon } from "@lucide/svelte";
  import { remote } from "$lib/remote.svelte";
  import { pushStageToOverheads } from "$lib/stageSync";
  import { api, errorText } from "$lib/api";
  import { pictureUrl, shrink } from "$lib/pictures.svelte";
  import { STRIP_KINDS, sceneNum, stripKind } from "$lib/strips";
  import type { Frame, SceneShots, Shot } from "$lib/types";
  import Cell from "./Cell.svelte";
  import Modal from "./Modal.svelte";
  import PageInfo from "./PageInfo.svelte";
  import PdfButton from "./PdfButton.svelte";
  import SketchPad from "./SketchPad.svelte";

  let { onback, onshotlist, onoverhead }: {
    onback: () => void;
    onshotlist: () => void;
    /** Opens Overheads to start one from this frame's 3D blocking. */
    onoverhead?: (frame: Frame) => void;
  } = $props();

  let list = $state<SceneShots[]>([]);
  let frames = $state<Frame[]>([]);
  let urls = $state<Record<string, string>>({});
  let error = $state("");
  let input = $state<HTMLInputElement>();
  /** Where a chosen file goes: a new frame for a shot, or over a frame. */
  let picking: { shot: string } | { frame: string } | null = null;
  let drawing = $state<{ shot: Shot; frame?: Frame; start?: string | null } | null>(null);
  let confirmDelete = $state<Frame | null>(null);
  /** The 3D blocking stage, open for a shot (and the frame it remakes). */
  let blocking = $state<{ shot: Shot; frame?: Frame; cast: string[]; sid: string; time: string | null } | null>(null);
  /** The weather typed on the call sheet of the day this scene shoots. */
  async function weatherFor(sid: string): Promise<string> {
    const day = (await api.board()).days.find((d) => d.strips.some((x) => x.kind === "scene" && x.scene.sid === sid));
    return day ? (await api.callSheet(day.id)).times.weather : "";
  }
  // three.js is big, so it loads the first time someone opens the stage.
  const Blocking = $derived(blocking ? import("./Blocking.svelte").then((m) => m.default) : null);

  async function saveBlocking(png: string, stage: string, fill: { lens: string; size: string; angle: string } | null, stay = false) {
    if (!blocking) return;
    const b = blocking;
    const { shot, frame } = b;
    try {
      let id = frame?.id;
      if (frame) await api.replaceFrame(frame.id, png, false);
      else {
        const before = new Set(framesOf(shot.id).map((f) => f.id));
        id = (await api.addFrame(shot.id, png, false)).find((f) => !before.has(f.id))?.id;
      }
      if (id) await run(api.setFrameStage(id, stage), shot.id);
      // Overheads made from this frame follow the new positions.
      if (id && frame) await pushStageToOverheads(id, stage);
      if (fill) {
        const patch = { lens: fill.lens, angle: fill.angle, ...(fill.size ? { size: fill.size } : {}) };
        list = await api.updateShot(shot.id, patch);
      }
      if (stay) b.frame = frames.find((f) => f.id === id) ?? b.frame;
      else if (!error) blocking = null;
    } catch (e) {
      error = errorText(e);
    }
  }

  async function load() {
    try {
      [list, frames] = await Promise.all([api.shotList(), api.frames()]);
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  $effect(() => {
    void remote.settled; // frames and pictures arrive from other computers
    void load();
  });

  $effect(() => {
    for (const f of frames) {
      if (f.available && !urls[f.blob]) pictureUrl(f.blob).then((u) => (urls[f.blob] = u), () => {});
    }
  });

  const scenes = $derived(list.filter((s) => s.shots.length));
  const count = $derived(frames.filter((f) => scenes.some((s) => s.shots.some((x) => x.id === f.shot))).length);

  function framesOf(shot: string) {
    return frames.filter((f) => f.shot === shot);
  }

  /** One shot's frames changed; keep everyone else's. */
  async function run(p: Promise<Frame[]>, shot: string) {
    try {
      const mine = await p;
      frames = [...frames.filter((f) => f.shot !== shot), ...mine];
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  function pick(target: { shot: string } | { frame: string }) {
    picking = target;
    input?.click();
  }

  async function picked(files: FileList | null) {
    const target = picking;
    picking = null;
    if (!files?.length || !target) return;
    const { data } = await shrink(files[0]);
    if ("shot" in target) await run(api.addFrame(target.shot, data, false), target.shot);
    else {
      const f = frames.find((x) => x.id === target.frame);
      if (f) await run(api.replaceFrame(f.id, data, false), f.shot);
    }
    if (input) input.value = "";
  }

  /** `stay`: Ctrl+S, saved with the drawing still open. */
  async function saveDrawing(png: string, stay = false) {
    if (!drawing) return;
    const d = drawing;
    const { shot, frame } = d;
    if (frame) await run(api.replaceFrame(frame.id, png, true), shot.id);
    else {
      const before = new Set(framesOf(shot.id).map((f) => f.id));
      await run(api.addFrame(shot.id, png, true), shot.id);
      if (stay) d.frame = framesOf(shot.id).find((f) => !before.has(f.id));
    }
    if (!stay && !error) drawing = null;
  }

  function shotLabel(s: Shot) {
    return [s.size, s.angle, s.movement].filter(Boolean).join(" · ");
  }
</script>

<input bind:this={input} type="file" accept="image/png,image/jpeg,image/webp,image/gif" hidden onchange={(e) => picked(e.currentTarget.files)} />

<div class="view">
  <header class="bar">
    <BackButton {onback} />
    <SectionIcon page="storyboards" />
    <h2>Storyboards</h2>
    <PageInfo page="storyboards" />
    <span class="small muted">{count} frame{count === 1 ? "" : "s"}</span>
    <button class="btn" onclick={onshotlist}><Clapperboard size={16} aria-hidden="true" /> Shot List</button>
    <SaveStatus />
    <PdfButton name="Storyboards" title="Save the storyboards as a PDF, three frames across" write={(path, paper) => api.exportStoryboardPdf(path, paper)} />
  </header>
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if scenes.length === 0}
    <article class="card empty">
      <p>No shots yet. Storyboards show a picture for each shot on the shot list.</p>
      <button class="btn primary" onclick={onshotlist}>Plan shots</button>
    </article>
  {/if}

  {#each scenes as s (s.scene.sid)}
    {@const k = STRIP_KINDS[stripKind(s.scene.int_ext, s.scene.time)]}
    <section class="scene" data-scene={s.scene.sid}>
      <h3 style:--strip={k.color}><span>Scene {sceneNum(s.scene)}</span> {s.scene.heading} <LinkedButton sid={s.scene.sid} /></h3>
      {#each s.shots as shot (shot.id)}
        {@const mine = framesOf(shot.id)}
        <div class="shot">
          <p class="label"><strong>{shot.number}</strong> {shotLabel(shot)}{#if shot.description}<span class="muted">&nbsp;— {shot.description}</span>{/if}</p>
          <div class="frames">
            {#each mine as f, i (f.id)}
              <figure class="frame" data-pin="frame:{f.id}" data-pin-label="Shot {shot.number}, frame {i + 1}">
                <div class="pic">
                  {#if urls[f.blob]}<img src={urls[f.blob]} alt="Frame {i + 1} of shot {shot.number}" />{:else}<span class="small muted">{f.available ? "Loading…" : "Still copying from another computer"}</span>{/if}
                </div>
                <figcaption>
                  <Cell value={f.caption} placeholder="What happens in this frame" label="Caption for frame {i + 1} of shot {shot.number}" onsave={(v) => run(api.setFrameCaption(f.id, v), shot.id)} />
                  <div class="actions">
                    <button class="btn icon-only" disabled={i === 0} onclick={() => run(api.moveFrame(f.id, i - 1), shot.id)} title="Move earlier" aria-label="Move frame earlier"><ChevronLeft size={15} /></button>
                    <button class="btn icon-only" disabled={i === mine.length - 1} onclick={() => run(api.moveFrame(f.id, i + 1), shot.id)} title="Move later" aria-label="Move frame later"><ChevronRight size={15} /></button>
                    {#if f.stage}
                      <button class="btn icon-only" onclick={() => (blocking = { shot, frame: f, cast: s.scene.cast, sid: s.scene.sid, time: s.scene.time })} title="Change the 3D blocking" aria-label="Edit 3D blocking"><Box size={15} /></button>
                      {#if onoverhead}<button class="btn icon-only" onclick={() => onoverhead(f)} title="Make an overhead from this blocking, for camera, lighting, grip, and sound" aria-label="Make an overhead"><MapIcon size={15} /></button>{/if}
                    {:else if f.drawn}
                      <button class="btn icon-only" onclick={() => (drawing = { shot, frame: f, start: urls[f.blob] ?? null })} title="Keep drawing" aria-label="Edit drawing"><Pencil size={15} /></button>
                    {:else}
                      <button class="btn icon-only" onclick={() => pick({ frame: f.id })} title="Use another picture" aria-label="Replace picture"><ImagePlus size={15} /></button>
                    {/if}
                    <button class="btn icon-only quiet" onclick={() => (confirmDelete = f)} title="Delete frame" aria-label="Delete frame"><Trash2 size={15} /></button>
                  </div>
                </figcaption>
              </figure>
            {/each}
            <div class="add" class:alone={mine.length === 0}>
              <button class="btn small" onclick={() => (drawing = { shot })}><Brush size={16} aria-hidden="true" /> Draw</button>
              <button class="btn small" onclick={() => pick({ shot: shot.id })}><ImagePlus size={16} aria-hidden="true" /> Add picture</button>
              <button class="btn small" onclick={() => (blocking = { shot, cast: s.scene.cast, sid: s.scene.sid, time: s.scene.time })} title="Place people and props in 3D and frame the shot"><Box size={16} aria-hidden="true" /> Block in 3D</button>
            </div>
          </div>
        </div>
      {/each}
    </section>
  {/each}
</div>

{#if drawing}
  <SketchPad title="Shot {drawing.shot.number}" start={drawing.start ?? null} pin={drawing.frame ? { key: `frame:${drawing.frame.id}`, label: `Shot ${drawing.shot.number} frame` } : null} onsave={saveDrawing} onclose={() => (drawing = null)} />
{/if}

{#if blocking && Blocking}
  {#await Blocking then B}
    <B title="Shot {blocking.shot.number}: 3D Blocking" shotNumber={blocking.shot.number} start={blocking.frame?.stage ?? ""} cast={blocking.cast}
      pin={blocking.frame ? { key: `frame:${blocking.frame.id}:3d`, label: `Shot ${blocking.shot.number} 3D blocking` } : null}
      time={blocking.time} weather={() => weatherFor(blocking!.sid)}
      onsave={saveBlocking} onclose={() => (blocking = null)} />
  {/await}
{/if}

{#if confirmDelete}
  <Modal title="Delete this frame?" icon={Trash2} onclose={() => (confirmDelete = null)}>
    <p>The shot stays on the shot list.</p>
    <div class="row">
      <button class="btn danger" onclick={() => { const f = confirmDelete!; confirmDelete = null; void run(api.removeFrame(f.id), f.shot); }}>Delete</button>
      <button class="btn ghost" onclick={() => (confirmDelete = null)}>Keep it</button>
    </div>
  </Modal>
{/if}

<style>
  .view { min-height: var(--pane-h, 100vh); }
  .bar .btn { display: inline-flex; align-items: center; gap: 0.35rem; }
  .empty { max-width: 40rem; margin: 2rem auto; padding: 1.5rem; display: grid; gap: 0.75rem; justify-items: start; }
  .scene { max-width: var(--page); margin: 1.2rem auto; padding: 0 1.2rem; }
  .scene h3 { font-size: 0.95rem; padding: 0.45rem 0.75rem; border-radius: var(--radius-sm); background: var(--strip); color: #1c1c1c; border: 1px solid color-mix(in srgb, #000 12%, var(--strip)); }
  .scene h3 span { font-weight: 800; margin-right: 0.5rem; }
  .shot { margin: 0.8rem 0 1.2rem; }
  .label { margin: 0 0 0.4rem; font-size: 0.9rem; }
  .frames { display: grid; grid-template-columns: repeat(auto-fill, minmax(15rem, 1fr)); gap: 0.8rem; }
  .frame { margin: 0; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius-sm); overflow: hidden; }
  .pic { aspect-ratio: 16 / 9; background: #fff; display: grid; place-items: center; border-bottom: 1px solid var(--border); }
  .pic img { width: 100%; height: 100%; object-fit: contain; }
  figcaption { padding: 0.3rem; display: grid; gap: 0.2rem; }
  .actions { display: flex; gap: 0.2rem; justify-content: flex-end; }
  .add { aspect-ratio: 16 / 9; border: 2px dashed var(--border); border-radius: var(--radius-sm); display: flex; flex-direction: column; gap: 0.4rem; align-items: center; justify-content: center; }
  .add { padding: 0.6rem; min-height: fit-content; }
  .add .btn { display: inline-flex; align-items: center; justify-content: center; gap: 0.35rem; width: min(100%, 11rem); white-space: nowrap; }
  .row { display: flex; gap: 0.5rem; margin-top: 0.75rem; }
  .error { color: var(--danger); max-width: var(--page); margin: 0.5rem auto; padding: 0 1.2rem; }
</style>
