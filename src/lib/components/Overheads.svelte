<script lang="ts">
  import SaveStatus from "./SaveStatus.svelte";
  import { pageName } from "$lib/words";
  import BackButton from "./BackButton.svelte";
  import SectionIcon from "./SectionIcon.svelte";
  import PageInfo from "./PageInfo.svelte";
  import LinkedButton from "./LinkedButton.svelte";
  // Overheads: a top-down plan of each setup, where camera, lighting, grip,
  // and sound mark their gear. A plan starts from a shot's 3D blocking or an
  // empty floor; the app never places anything by itself.
  import { Box, Copy, Map as MapIcon, Pencil, Plus, Trash2, Unlink, Wrench } from "@lucide/svelte";
  import { untrack } from "svelte";
  import { remote } from "$lib/remote.svelte";
  import { api, errorText } from "$lib/api";
  import { pushPlanToFrame } from "$lib/stageSync";
  import { STRIP_KINDS, sceneNum, stripKind } from "$lib/strips";
  import { fromStage, planSvg, readPlan } from "$lib/overhead";
  import type { EquipmentItem, Frame, Overhead, OverheadPatch, SceneShots } from "$lib/types";
  import Modal from "./Modal.svelte";
  import PdfButton from "./PdfButton.svelte";
  import Select from "./Select.svelte";
  import OverheadEditor from "./OverheadEditor.svelte";

  let { readOnly = false, frame: startFrame = null, onback, onstoryboards, onequipment, onshotlist }: {
    readOnly?: boolean;
    /** A storyboard frame to start a new overhead from (from Storyboards). */
    frame?: string | null;
    onback: () => void;
    onstoryboards: () => void;
    onequipment: () => void;
    onshotlist: () => void;
  } = $props();

  let list = $state<SceneShots[]>([]);
  let overheads = $state<Overhead[]>([]);
  let frames = $state<Frame[]>([]);
  let equipment = $state<EquipmentItem[]>([]);
  let error = $state("");
  let notice = $state("");
  let loaded = $state(false);
  /** The "New overhead" pop-up for a scene. */
  let starting = $state<{ sid: string; from: string } | null>(null);
  /** The plan open in the editor: a saved one, or a new one not saved yet. */
  let editing = $state<{ sid: string; overhead?: Overhead; plan: string; frame: string | null; shot: string | null; title: string } | null>(null);
  let confirmDelete = $state<Overhead | null>(null);
  let offered = false;
  // Departments whose gear this person may change (null = all of it).
  let myDepts = $state<string[] | null>(null);

  async function load() {
    try {
      [list, overheads, frames, equipment, myDepts] = await Promise.all([api.shotList(), api.overheads(), api.frames(), api.equipment(), api.myGearDepartments()]);
      error = "";
      loaded = true;
    } catch (e) {
      error = errorText(e);
    }
  }
  $effect(() => {
    void remote.settled;
    untrack(() => void load());
  });

  // Came from a storyboard frame: start its overhead right away.
  $effect(() => {
    if (!loaded || offered || !startFrame) return;
    offered = true;
    untrack(() => {
      const linked = overheads.find((o) => o.frame === startFrame);
      if (linked) return edit(linked);
      const f = frames.find((x) => x.id === startFrame);
      const s = f && list.find((x) => x.shots.some((sh) => sh.id === f.shot));
      if (f && s) begin(s.scene.sid, f.id);
    });
  });

  // Like Storyboards: scenes with shots, each shot with its own tiles.
  const scenes = $derived(list.filter((s) => s.shots.length));
  const shotOf = (id: string | null) => (id ? list.flatMap((s) => s.shots).find((s) => s.id === id) : undefined);
  const stagedIn = (sid: string) => {
    const shots = list.find((s) => s.scene.sid === sid)?.shots ?? [];
    return frames.filter((f) => f.stage && shots.some((s) => s.id === f.shot));
  };
  const framesById = $derived(new Map(frames.map((f) => [f.id, f])));

  function begin(sid: string, from = "") {
    open(sid, from);
  }

  /** The shot's latest 3D blocking, to start its overhead from. */
  const blockingOf = (shot: string) => frames.filter((f) => f.shot === shot && f.stage).at(-1);

  function open(sid: string, from: string, shotId: string | null = null) {
    starting = null;
    const f = from ? framesById.get(from) : undefined;
    const shot = f ? shotOf(f.shot) : shotId ? shotOf(shotId) : undefined;
    editing = {
      sid,
      plan: f ? JSON.stringify(fromStage(f.stage)) : "",
      frame: f?.id ?? null,
      shot: shot?.id ?? null,
      title: "",
    };
  }

  function edit(o: Overhead) {
    editing = { sid: o.sid, overhead: o, plan: o.plan, frame: o.frame, shot: o.shot, title: o.title };
  }

  async function duplicate(o: Overhead) {
    try {
      await api.addOverhead(o.sid, { title: o.title ? `${o.title} (copy)` : "Copy", shot: o.shot ?? "", frame: o.frame ?? "", plan: o.plan, picture: o.picture });
      await load();
    } catch (e) {
      error = errorText(e);
    }
  }

  /** `stay`: Ctrl+S, saved with the editor still open. */
  async function save(patch: OverheadPatch, stay = false) {
    if (!editing) return;
    const e = editing;
    const saved = e.overhead ? await api.updateOverhead(e.overhead.id, patch) : await api.addOverhead(e.sid, { ...patch, frame: e.frame ?? "" });
    if (stay) e.overhead = saved;
    else editing = null;
    // Moving the set or camera here redraws the linked storyboard frame.
    const f = e.frame ? framesById.get(e.frame) : undefined;
    if (f?.stage && patch.plan) {
      try {
        if (await pushPlanToFrame(patch.plan, f.id, f.stage)) notice = "Storyboard frame redrawn to match.";
      } catch (err) {
        error = `Saved, but the storyboard frame didn't update: ${errorText(err)}`;
      }
    }
    await load();
  }

  async function addEquipment(department: string, name: string): Promise<string | null> {
    try {
      const before = new Set(equipment.map((x) => x.id));
      equipment = await api.addEquipment({ department, name, quantity: "1" });
      return equipment.find((x) => !before.has(x.id))?.id ?? null;
    } catch (e) {
      error = errorText(e);
      return null;
    }
  }

  /** Stops an overhead following its storyboard frame's 3D blocking. */
  async function unlink(o: Overhead) {
    try {
      await api.updateOverhead(o.id, { frame: "" });
      notice = "This overhead no longer follows the 3D blocking.";
      await load();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function remove(o: Overhead) {
    confirmDelete = null;
    try {
      await api.removeOverhead(o.id);
      await load();
    } catch (e) {
      error = errorText(e);
    }
  }

  function gearCount(o: Overhead): number {
    try {
      return (JSON.parse(o.plan)?.gear ?? []).length;
    } catch {
      return 0;
    }
  }
  const editScene = $derived(editing ? list.find((s) => s.scene.sid === editing!.sid) : undefined);
</script>

<div class="view">
  <header class="bar">
    <BackButton {onback} />
    <SectionIcon page="overheads" />
    <h2>{pageName("overheads")}</h2>
    <PageInfo page="overheads" />
    <span class="small muted">{overheads.length} plan{overheads.length === 1 ? "" : "s"}</span>
    <button class="btn" onclick={onstoryboards}><Box size={16} aria-hidden="true" /> Storyboards</button>
    <button class="btn" onclick={onequipment}><Wrench size={16} aria-hidden="true" /> Equipment</button>
    <SaveStatus />
    <PdfButton name="Overheads" title="Save the overheads as a PDF, one plan per page with its key" write={(path, paper) => api.exportOverheadsPdf(path, paper)} />
  </header>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if notice}<p class="notice small muted" role="status">{notice}</p>{/if}

  {#if loaded && scenes.length === 0}
    <article class="card empty">
      <p>No shots yet. Overheads show each shot's setup from above, so plan your shots first.</p>
      <button class="btn primary" onclick={onshotlist}>Plan shots</button>
    </article>
  {/if}

  {#snippet tile(o: Overhead)}
    {@const shot = shotOf(o.shot)}
    <figure class="plan" data-pin="overhead:{o.id}" data-pin-label="Overhead {o.title || (shot ? `shot ${shot.number}` : '')}">
      <button class="pic" onclick={() => edit(o)} aria-label="Open {o.title || 'overhead'}">
        {#if o.plan}{@html planSvg(readPlan(o.plan))}{:else}<span class="small muted">Empty</span>{/if}
      </button>
      <figcaption>
        <span class="what">
          <strong>{o.title || (shot ? `Shot ${shot.number}` : "Whole scene")}</strong>
          <span class="small muted">{gearCount(o)} piece{gearCount(o) === 1 ? "" : "s"} of gear{o.frame ? " · follows its 3D blocking" : ""}</span>
        </span>
        <span class="actions">
          <button class="btn icon-only" onclick={() => edit(o)} title={readOnly ? "Open" : "Edit"} aria-label="Edit overhead"><Pencil size={15} /></button>
          {#if !readOnly}
            {#if o.frame}<button class="btn icon-only quiet" onclick={() => unlink(o)} title="Unlink from 3D: stop following the shot's 3D blocking" aria-label="Unlink from 3D"><Unlink size={15} /></button>{/if}
            <button class="btn icon-only quiet" onclick={() => duplicate(o)} title="Make a copy, for the next setup" aria-label="Copy overhead"><Copy size={15} /></button>
            <button class="btn icon-only quiet" onclick={() => (confirmDelete = o)} title="Delete" aria-label="Delete overhead"><Trash2 size={15} /></button>
          {/if}
        </span>
      </figcaption>
    </figure>
  {/snippet}

  {#each scenes as s (s.scene.sid)}
    {@const k = STRIP_KINDS[stripKind(s.scene.int_ext, s.scene.time)]}
    {@const whole = overheads.filter((o) => o.sid === s.scene.sid && !s.shots.some((x) => x.id === o.shot))}
    <section class="scene" data-scene={s.scene.sid}>
      <h3 style:--strip={k.color}><span>Scene {sceneNum(s.scene)}</span> {s.scene.heading} <LinkedButton sid={s.scene.sid} /></h3>
      {#each s.shots as shot (shot.id)}
        {@const mine = overheads.filter((o) => o.shot === shot.id)}
        {@const staged = blockingOf(shot.id)}
        <div class="shot">
          <p class="label"><strong>{shot.number}</strong> {[shot.size, shot.angle].filter(Boolean).join(" · ")}{#if shot.description}<span class="muted">&nbsp;— {shot.description}</span>{/if}</p>
          <div class="plans">
            {#each mine as o (o.id)}{@render tile(o)}{/each}
            {#if !readOnly}
              <div class="add">
                {#if staged}
                  <button class="btn small primary" onclick={() => open(s.scene.sid, staged.id)} title="Pulls in the people, props, and camera from this shot's 3D blocking. They stay linked both ways.">
                    <Box size={15} aria-hidden="true" /> Start from the 3D blocking</button>
                {/if}
                <button class="btn small" onclick={() => open(s.scene.sid, "", shot.id)}><Plus size={15} aria-hidden="true" /> Start empty</button>
              </div>
            {/if}
          </div>
        </div>
      {/each}
      {#if whole.length}
        <div class="shot">
          <p class="label"><strong>Whole scene</strong></p>
          <div class="plans">{#each whole as o (o.id)}{@render tile(o)}{/each}</div>
        </div>
      {/if}
    </section>
  {/each}
  {#if scenes.length}
    <p class="small muted more-scenes">Scenes without shots aren't shown. <button class="link" onclick={onshotlist}>Plan shots in the Shot List</button></p>
  {/if}
</div>

{#if editing && editScene}
  <OverheadEditor
    heading="Scene {sceneNum(editScene.scene)}"
    title={editing.title}
    shot={editing.shot}
    frame={editing.frame ? (framesById.get(editing.frame) ?? null) : null}
    start={editing.plan}
    shots={editScene.shots}
    cast={editScene.scene.cast}
    {equipment}
    {readOnly}
    fresh={!editing.overhead && !!editing.frame}
    mine={myDepts}
    pin={editing.overhead ? { key: `overhead:${editing.overhead.id}`, label: `Overhead · ${editing.overhead.title || "Scene " + sceneNum(editScene.scene)}` } : null}
    onaddequipment={addEquipment}
    onsave={save}
    onclose={() => (editing = null)}
  />
{/if}

{#if confirmDelete}
  {@const o = confirmDelete}
  <Modal title="Delete This Overhead?" icon={Trash2} onclose={() => (confirmDelete = null)}>
    <p>“{o.title || "Overhead"}” and the gear placed on it go away. The equipment list keeps its rows.</p>
    <div class="modal-actions">
      <button class="btn" onclick={() => (confirmDelete = null)}>Keep it</button>
      <button class="btn primary" onclick={() => remove(o)}>Delete</button>
    </div>
  </Modal>
{/if}

<style>
  .view { min-height: var(--pane-h, 100vh); }
  .bar .btn { display: inline-flex; align-items: center; gap: 0.35rem; }
  .error { color: var(--danger); font-weight: 600; max-width: var(--page); margin: 0.5rem auto; padding: 0 1.2rem; }
  .notice { max-width: var(--page); margin: 0.5rem auto; padding: 0 1.2rem; }
  .empty { max-width: 40rem; margin: 2rem auto; padding: 1.5rem; display: grid; gap: 0.75rem; justify-items: start; }
  .empty p { margin: 0; }
  .scene { max-width: var(--page); margin: 1.2rem auto; padding: 0 1.2rem; }
  .scene h3 {
    display: flex; align-items: center; gap: 0.5rem; margin: 0 0 0.8rem; font-size: 0.95rem; padding: 0.45rem 0.75rem; border-radius: var(--radius-sm);
    background: var(--strip); color: #1c1c1c; border: 1px solid color-mix(in srgb, #000 12%, var(--strip));
  }
  .scene h3 span { font-weight: 800; }
  .plans { display: grid; grid-template-columns: repeat(auto-fill, minmax(17rem, 1fr)); gap: 0.8rem; }
  .plan { margin: 0; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius-sm); overflow: hidden; }
  .pic {
    display: grid; place-items: center; width: 100%; aspect-ratio: 16 / 10; padding: 0; overflow: hidden; cursor: var(--cur-pointer, pointer);
    border: 0; border-bottom: 1px solid var(--border); background: #fff;
  }
  .pic :global(svg) { width: 100%; height: 100%; display: block; }
  .pic:focus-visible { outline: none; box-shadow: var(--focus); }
  figcaption { display: flex; align-items: flex-start; gap: 0.5rem; padding: 0.45rem 0.5rem; }
  .what { display: grid; gap: 0.1rem; flex: 1; min-width: 0; }
  .actions { display: flex; gap: 0.2rem; }
  .add {
    aspect-ratio: 16 / 10; border: 2px dashed var(--border); border-radius: var(--radius-sm);
    display: flex; flex-direction: column; gap: 0.4rem; align-items: center; justify-content: center; padding: 0.6rem; min-height: fit-content;
  }
  .add .btn { width: min(100%, 15rem); justify-content: center; }
  .shot { margin: 0.8rem 0 1.2rem; }
  .label { margin: 0 0 0.4rem; font-size: 0.9rem; }
  .more-scenes { max-width: var(--page); margin: 1rem auto 2rem; padding: 0 1.2rem; }
  .link { background: none; border: 0; padding: 0; font: inherit; color: var(--accent); text-decoration: underline; cursor: var(--cur-pointer, pointer); }
  .add .btn { display: inline-flex; align-items: center; gap: 0.4rem; }
  .modal-actions { display: flex; justify-content: flex-end; gap: 0.5rem; }
</style>
