<script lang="ts">
  import SaveStatus from "./SaveStatus.svelte";
  import FilmTerm from "./FilmTerm.svelte";
  import { pageName } from "$lib/words";
  import BackButton from "./BackButton.svelte";
  import SectionIcon from "./SectionIcon.svelte";
  import PageInfo from "./PageInfo.svelte";
  import LinkedButton from "./LinkedButton.svelte";
  // Overheads: a top-down plan of each setup, where camera, lighting, grip,
  // and sound mark their gear. A plan starts from a shot's 3D blocking or an
  // empty floor; the app never places anything by itself.
  import { Box, Copy, Map as MapIcon, Pencil, Plus, Trash2, Wrench } from "@lucide/svelte";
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

  let { readOnly = false, frame: startFrame = null, onback, onstoryboards, onequipment }: {
    readOnly?: boolean;
    /** A storyboard frame to start a new overhead from (from Storyboards). */
    frame?: string | null;
    onback: () => void;
    onstoryboards: () => void;
    onequipment: () => void;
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

  const scenes = $derived(list);
  const shotOf = (id: string | null) => (id ? list.flatMap((s) => s.shots).find((s) => s.id === id) : undefined);
  const stagedIn = (sid: string) => {
    const shots = list.find((s) => s.scene.sid === sid)?.shots ?? [];
    return frames.filter((f) => f.stage && shots.some((s) => s.id === f.shot));
  };
  const framesById = $derived(new Map(frames.map((f) => [f.id, f])));

  function begin(sid: string, from = "") {
    const staged = stagedIn(sid);
    if (from) return open(sid, from);
    if (!staged.length) return open(sid, "");
    starting = { sid, from: staged[0].id };
  }

  function open(sid: string, from: string) {
    starting = null;
    const f = from ? framesById.get(from) : undefined;
    const shot = f ? shotOf(f.shot) : undefined;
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
    <h2>{pageName("overheads")}<FilmTerm page="overheads" /></h2>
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
      <p>No scenes yet. Import a script first: each scene can have overheads for its setups.</p>
    </article>
  {/if}

  {#each scenes as s (s.scene.sid)}
    {@const k = STRIP_KINDS[stripKind(s.scene.int_ext, s.scene.time)]}
    {@const mine = overheads.filter((o) => o.sid === s.scene.sid)}
    <section class="scene" data-scene={s.scene.sid}>
      <h3 style:--strip={k.color}><span>Scene {sceneNum(s.scene)}</span> {s.scene.heading} <LinkedButton sid={s.scene.sid} /></h3>
      <div class="plans">
        {#each mine as o (o.id)}
          {@const shot = shotOf(o.shot)}
          <figure class="plan" data-pin="overhead:{o.id}" data-pin-label="Overhead {o.title || (shot ? `shot ${shot.number}` : '')}">
            <button class="pic" onclick={() => edit(o)} aria-label="Open {o.title || 'overhead'}">
              {#if o.plan}{@html planSvg(readPlan(o.plan))}{:else}<span class="small muted">Empty</span>{/if}
            </button>
            <figcaption>
              <span class="what">
                <strong>{o.title || (shot ? `Shot ${shot.number}` : "Whole scene")}</strong>
                <span class="small muted">{o.title ? (shot ? `Shot ${shot.number} · ` : "Whole scene · ") : ""}{gearCount(o)} piece{gearCount(o) === 1 ? "" : "s"} of gear{o.frame ? " · linked to a storyboard frame" : ""}</span>
              </span>
              <span class="actions">
                <button class="btn icon-only" onclick={() => edit(o)} title={readOnly ? "Open" : "Edit"} aria-label="Edit overhead"><Pencil size={15} /></button>
                {#if !readOnly}
                  <button class="btn icon-only quiet" onclick={() => duplicate(o)} title="Make a copy, for the next setup" aria-label="Copy overhead"><Copy size={15} /></button>
                  <button class="btn icon-only quiet" onclick={() => (confirmDelete = o)} title="Delete" aria-label="Delete overhead"><Trash2 size={15} /></button>
                {/if}
              </span>
            </figcaption>
          </figure>
        {/each}
        {#if !readOnly}
          <div class="add" class:alone={mine.length === 0}>
            <button class="btn" onclick={() => begin(s.scene.sid)}><Plus size={16} aria-hidden="true" /> New overhead</button>
          </div>
        {/if}
      </div>
    </section>
  {/each}
</div>

{#if starting}
  {@const st = starting}
  {@const staged = stagedIn(st.sid)}
  <Modal title="New Overhead" icon={MapIcon} onclose={() => (starting = null)}>
    <div class="choose">
      <label class="pick">
        <input type="radio" name="oh-from" checked={st.from !== ""} onchange={() => (st.from = staged[0]?.id ?? "")} />
        <span>
          <strong>From a storyboard frame’s 3D blocking</strong>
          <Select label="Which blocking" value={st.from || staged[0]?.id} options={staged.map((f) => ({ value: f.id, label: `Shot ${shotOf(f.shot)?.number ?? ""}${f.caption ? `: ${f.caption}` : ""}` }))}
            onchange={(v) => (st.from = v)} />
          <span class="small muted">Pulls in the people, props, and camera from Storyboards → Block in 3D. Moving them here updates that frame.</span>
        </span>
      </label>
      <label class="pick">
        <input type="radio" name="oh-from" checked={st.from === ""} onchange={() => (st.from = "")} />
        <span><strong>Start from an empty floor</strong> <span class="small muted">Place the set and gear yourself.</span></span>
      </label>
    </div>
    <div class="modal-actions">
      <button class="btn primary" onclick={() => open(st.sid, st.from)}>Start</button>
      <button class="btn ghost" onclick={() => (starting = null)}>Cancel</button>
    </div>
  </Modal>
{/if}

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
  .add { aspect-ratio: 16 / 10; border: 2px dashed var(--border); border-radius: var(--radius-sm); display: grid; place-items: center; }
  .add.alone { aspect-ratio: auto; padding: 0; border: 0; justify-items: start; }
  .add .btn { display: inline-flex; align-items: center; gap: 0.4rem; }
  .choose { display: grid; gap: 0.6rem; margin-bottom: 0.9rem; }
  .pick { display: flex; gap: 0.6rem; align-items: flex-start; padding: 0.6rem 0.75rem; border: 1px solid var(--border); border-radius: var(--radius-sm); cursor: var(--cur-pointer, pointer); }
  .pick > span { display: grid; gap: 0.35rem; }
  .pick input { margin-top: 0.25rem; }
  .modal-actions { display: flex; justify-content: flex-end; gap: 0.5rem; }
</style>
