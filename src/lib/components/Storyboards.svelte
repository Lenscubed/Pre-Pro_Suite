<script lang="ts">
  import { recall, remember } from "$lib/lastSeen";
  import SaveStatus from "./SaveStatus.svelte";
  import LinkedButton from "./LinkedButton.svelte";
  import BackButton from "./BackButton.svelte";
  import SectionIcon from "./SectionIcon.svelte";
  // Storyboards: a picture of each planned shot, so everyone sees the same
  // frame. Draw it here or add a picture (a sketch, a photo, a phone snap of
  // a paper drawing). Every frame belongs to a shot on the shot list; the app
  // never draws or suggests one.
  import { Brush, ImagePlus, Pencil, Trash2, ChevronLeft, ChevronRight, Clapperboard, Box, Plus, Copy } from "@lucide/svelte";
  import { remote } from "$lib/remote.svelte";
  import { pushStageToOverheads } from "$lib/stageSync";
  import { api, errorText } from "$lib/api";
  import { pictureUrl, shrink } from "$lib/pictures.svelte";
  import { STRIP_KINDS, sceneNum, stripKind } from "$lib/strips";
  import type { Frame, ProductionInfo, SceneShots, Shot } from "$lib/types";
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

  let list = $state<SceneShots[]>(recall("storyboards.list", []));
  let frames = $state<Frame[]>(recall("storyboards.frames", []));
  $effect(() => {
    remember("storyboards.list", $state.snapshot(list));
    remember("storyboards.frames", $state.snapshot(frames));
  });
  let urls = $state<Record<string, string>>({});
  let error = $state("");
  let input = $state<HTMLInputElement>();
  /** Where a chosen file goes: a new frame for a shot, or over a frame. */
  let picking: { shot: string } | { frame: string } | null = null;
  let drawing = $state<{ shot: Shot; frame?: Frame; start?: string | null } | null>(null);
  let confirmDelete = $state<Frame | null>(null);
  /** The 3D blocking stage, open for a shot (and the frame it remakes). */
  let blocking = $state<{ shot: Shot; frame?: Frame; cast: string[]; sid: string; time: string | null; start?: string } | null>(null);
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

  /** How this production boards its shots; asked the first time. */
  let style = $state<ProductionInfo["board_style"] | null>(null);
  async function setStyle(v: ProductionInfo["board_style"]) {
    try {
      style = (await api.updateProductionInfo({ board_style: v })).board_style;
    } catch (e) {
      error = errorText(e);
    }
  }
  const STYLES = [
    { value: "pictures", label: "Pictures", icon: ImagePlus, explains: "Photos, phone snaps of paper drawings, or images from anywhere. The quickest way." },
    { value: "drawings", label: "Drawings", icon: Brush, explains: "Sketch each frame right here with a mouse, pen, or finger." },
    { value: "blocking", label: "3D blocking", icon: Box, explains: "Place people and props in a simple 3D set and frame the shot. It can fill in the lens and shot size for you." },
  ] as const;
  /** Which way to start a frame, the production's style first. */
  const order = $derived(style ? [STYLES.find((x) => x.value === style)!, ...STYLES.filter((x) => x.value !== style)] : STYLES);
  let otherWays = $state<string | null>(null);

  /** The shot before this one in the same scene, and its last frame of a kind, to start from. */
  function previous(s: SceneShots, shot: Shot, kind: "drawings" | "blocking"): { shot: Shot; frame: Frame } | null {
    const i = s.shots.findIndex((x) => x.id === shot.id);
    for (let j = i - 1; j >= 0; j--) {
      const f = framesOf(s.shots[j].id).filter((x) => (kind === "blocking" ? !!x.stage : x.drawn && !x.stage)).at(-1);
      if (f) return { shot: s.shots[j], frame: f };
    }
    return null;
  }
  function startWith(s: SceneShots, shot: Shot, kind: string, from: Frame | null) {
    otherWays = null;
    if (kind === "pictures") pick({ shot: shot.id });
    else if (kind === "drawings") drawing = { shot, start: from ? (urls[from.blob] ?? null) : null };
    else blocking = { shot, cast: s.scene.cast, sid: s.scene.sid, time: s.scene.time, start: from?.stage ?? "" };
  }
  async function addShot(sid: string) {
    try {
      list = await api.addShot(sid, {});
    } catch (e) {
      error = errorText(e);
    }
  }

  async function load() {
    try {
      let info: ProductionInfo;
      [list, frames, info] = await Promise.all([api.shotList(), api.frames(), api.productionInfo()]);
      style = info.board_style;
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

  {#if scenes.length && style === ""}
    <article class="card choose">
      <h3>How Do You Want to Board?</h3>
      <p class="small muted">New shots will start this way. You can still use the others for any shot, and change this later.</p>
      <div class="styles">
        {#each STYLES as st (st.value)}
          {@const Icon = st.icon}
          <button class="style" onclick={() => setStyle(st.value)}><Icon size={26} aria-hidden="true" /><strong>{st.label}</strong><span class="small muted">{st.explains}</span></button>
        {/each}
      </div>
    </article>
  {/if}

  {#each scenes as s (s.scene.sid)}
    {@const k = STRIP_KINDS[stripKind(s.scene.int_ext, s.scene.time)]}
    <section class="scene" data-scene={s.scene.sid}>
      <h3 style:--strip={k.color}><span>Scene {sceneNum(s.scene)}</span> {s.scene.heading} <LinkedButton sid={s.scene.sid} /></h3>
      {#each s.shots as shot (shot.id)}
        {@const mine = framesOf(shot.id)}
        <div class="shot">
          <div class="label"><strong>{shot.number}</strong> <span>{shotLabel(shot)}</span>
            <span class="desc"><Cell value={shot.description} placeholder="What happens in this shot" label="What happens in shot {shot.number} (same as the shot list)"
              onsave={(v) => api.updateShot(shot.id, { description: v }).then((l) => (list = l), (e) => (error = errorText(e)))} /></span>
          </div>
          <div class="frames">
            {#each mine as f, i (f.id)}
              <figure class="frame" data-pin="frame:{f.id}" data-pin-label="Shot {shot.number}, frame {i + 1}">
                <div class="pic">
                  {#if urls[f.blob]}<img src={urls[f.blob]} alt="Frame {i + 1} of shot {shot.number}" />{:else}<span class="small muted">{f.available ? "Loading…" : "Still copying from another computer"}</span>{/if}
                </div>
                <figcaption>
                  {#if mine.length > 1}<Cell value={f.caption} placeholder="This frame" label="Caption for frame {i + 1} of shot {shot.number}" onsave={(v) => run(api.setFrameCaption(f.id, v), shot.id)} />{/if}
                  <div class="actions">
                    <button class="btn icon-only" disabled={i === 0} onclick={() => run(api.moveFrame(f.id, i - 1), shot.id)} title="Move earlier" aria-label="Move frame earlier"><ChevronLeft size={15} /></button>
                    <button class="btn icon-only" disabled={i === mine.length - 1} onclick={() => run(api.moveFrame(f.id, i + 1), shot.id)} title="Move later" aria-label="Move frame later"><ChevronRight size={15} /></button>
                    {#if f.stage}
                      <button class="btn icon-only" onclick={() => (blocking = { shot, frame: f, cast: s.scene.cast, sid: s.scene.sid, time: s.scene.time })} title="Change the 3D blocking" aria-label="Edit 3D blocking"><Pencil size={15} /></button>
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
              {#if style && otherWays !== shot.id}
                {@const main = order[0]}
                {@const Icon = main.icon}
                {@const from = main.value === "pictures" ? null : previous(s, shot, main.value)}
                {#if from}
                  <button class="btn small primary" onclick={() => startWith(s, shot, main.value, from.frame)} title="Same set, people, and camera as shot {from.shot.number}, ready to change">
                    <Copy size={15} aria-hidden="true" /> Start from shot {from.shot.number}</button>
                  <button class="btn small" onclick={() => startWith(s, shot, main.value, null)}><Icon size={15} aria-hidden="true" /> Start empty</button>
                {:else}
                  <button class="btn small primary" onclick={() => startWith(s, shot, main.value, null)}><Icon size={15} aria-hidden="true" />
                    {main.value === "pictures" ? "Add a picture" : main.value === "drawings" ? "Draw" : "Block in 3D"}</button>
                {/if}
                <button class="btn ghost small" onclick={() => (otherWays = shot.id)}>Other ways</button>
              {:else}
                {#each order as st (st.value)}
                  {@const Icon = st.icon}
                  <button class="btn small" onclick={() => startWith(s, shot, st.value, null)} title={st.explains}><Icon size={16} aria-hidden="true" />
                    {st.value === "pictures" ? "Add a picture" : st.value === "drawings" ? "Draw" : "Block in 3D"}</button>
                {/each}
              {/if}
            </div>
          </div>
        </div>
      {/each}
      <button class="btn ghost small add-shot" onclick={() => addShot(s.scene.sid)} title="Adds a shot to this scene on the shot list too"><Plus size={15} aria-hidden="true" /> Add shot</button>
    </section>
  {/each}
  {#if scenes.length}
    <p class="small muted more-scenes">Scenes without shots aren't shown. <button class="link" onclick={onshotlist}>Plan shots in the Shot List</button></p>
  {/if}
</div>

{#if drawing}
  <SketchPad title="Shot {drawing.shot.number}" start={drawing.start ?? null} pin={drawing.frame ? { key: `frame:${drawing.frame.id}`, label: `Shot ${drawing.shot.number} frame` } : null} onsave={saveDrawing} onclose={() => (drawing = null)} />
{/if}

{#if blocking && Blocking}
  {#await Blocking then B}
    <B title="Shot {blocking.shot.number}: 3D Blocking" shotNumber={blocking.shot.number} start={blocking.frame?.stage ?? blocking.start ?? ""} cast={blocking.cast}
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
  .label { margin: 0 0 0.4rem; font-size: 0.9rem; display: flex; gap: 0.4rem; align-items: center; flex-wrap: wrap; }
  .label .desc { flex: 1; min-width: 12rem; }
  .add-shot { display: inline-flex; align-items: center; gap: 0.3rem; }
  .more-scenes { max-width: var(--page); margin: 1rem auto 2rem; padding: 0 1.2rem; }
  .link { background: none; border: 0; padding: 0; font: inherit; color: var(--accent); text-decoration: underline; cursor: var(--cur-pointer, pointer); }
  .choose { max-width: var(--page); margin: 1.2rem auto; padding: var(--pad-card); }
  .choose h3 { margin: 0 0 0.2rem; }
  .styles { display: grid; grid-template-columns: repeat(auto-fit, minmax(12rem, 1fr)); gap: 0.7rem; margin-top: 0.8rem; }
  .style {
    display: grid; justify-items: start; gap: 0.35rem; text-align: left; padding: 1rem; border-radius: var(--radius);
    background: var(--surface-2); border: 1.5px solid var(--border); color: var(--ink); font: inherit; cursor: var(--cur-pointer, pointer);
  }
  .style:hover, .style:focus-visible { border-color: var(--accent); }
  .frames { display: grid; grid-template-columns: repeat(auto-fill, minmax(15rem, 1fr)); gap: 0.8rem; }
  .frame { margin: 0; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius-sm); overflow: hidden; }
  .pic { aspect-ratio: 16 / 9; background: #fff; display: grid; place-items: center; border-bottom: 1px solid var(--border); }
  .pic img { width: 100%; height: 100%; object-fit: contain; }
  figcaption { padding: 0.45rem 0.5rem; display: grid; gap: 0.2rem; }
  .actions { display: flex; gap: 0.2rem; justify-content: flex-end; }
  .add { aspect-ratio: 16 / 9; border: 2px dashed var(--border); border-radius: var(--radius-sm); display: flex; flex-direction: column; gap: 0.4rem; align-items: center; justify-content: center; }
  .add { padding: 0.6rem; min-height: fit-content; }
  .add .btn { display: inline-flex; align-items: center; justify-content: center; gap: 0.35rem; width: min(100%, 11rem); white-space: nowrap; }
  .row { display: flex; gap: 0.5rem; margin-top: 0.75rem; }
  .error { color: var(--danger); max-width: var(--page); margin: 0.5rem auto; padding: 0 1.2rem; }
</style>
