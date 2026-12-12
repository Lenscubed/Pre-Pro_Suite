<script lang="ts">
  // An overhead: the set seen from above, where camera, lighting, grip, and
  // sound place their gear. Starts from a shot's 3D blocking or an empty
  // floor; people place everything, and each piece can be linked to the
  // equipment list.
  import { onMount, untrack } from "svelte";
  import { Armchair, Box, Car, DoorOpen, Eye, EyeOff, Magnet, Map as MapIcon, Minus, PersonStanding, Plus, RectangleHorizontal, RefreshCw, Table2, Trash2, Undo2 } from "@lucide/svelte";
  import Modal from "./Modal.svelte";
  import DiscardChanges from "./DiscardChanges.svelte";
  import { UndoStack } from "$lib/undo.svelte";
  import Select from "./Select.svelte";
  import { FOOTPRINT, KINDS, LENSES, type Thing, type ThingKind } from "$lib/blocking";
  import {
    DEPTS, GEAR, badgeAt, deptOf, fromStage, gearInfo, gearSvg, isLight, makeGear, makeSetPiece, planSvg, readPlan, setPieceSvg, wedgeSvg,
    type Dept, type Gear, type GearKind, type Plan,
  } from "$lib/overhead";
  import type { EquipmentItem, Frame, OverheadPatch, Shot } from "$lib/types";

  let {
    heading,
    title: firstTitle = "",
    shot: firstShot = null,
    frame = null,
    start = "",
    shots,
    cast = [],
    equipment,
    readOnly = false,
    fresh = false,
    mine = null,
    pin = null,
    onaddequipment,
    onsave,
    onclose,
  }: {
    /** "Scene 3: INT. KITCHEN - NIGHT" */
    heading: string;
    /** Lets chat pins sit on the picture: the pin surface's key and name. */
    pin?: { key: string; label: string } | null;
    title?: string;
    shot?: string | null;
    /** The storyboard frame it came from, if its blocking can be read again. */
    frame?: Frame | null;
    /** A saved plan (JSON) to keep working on. */
    start?: string;
    /** This scene's shots. */
    shots: Shot[];
    cast?: string[];
    equipment: EquipmentItem[];
    readOnly?: boolean;
    /** Not saved yet but already filled in (from a storyboard's 3D blocking):
     *  Done saves it even with no changes. */
    fresh?: boolean;
    /** Departments whose gear this person places; null = all. */
    mine?: string[] | null;
    /** Adds a row to the equipment list and returns its id. */
    onaddequipment: (department: string, name: string) => Promise<string | null>;
    onsave: (patch: OverheadPatch, stay?: boolean) => Promise<void> | void;
    onclose: () => void;
  } = $props();

  const SET_ICONS: Record<ThingKind, typeof Box> = {
    person: PersonStanding, box: Box, chair: Armchair, table: Table2, door: DoorOpen, car: Car, wall: RectangleHorizontal,
  };

  let plan = $state<Plan>(untrack(() => readPlan(start)));
  let title = $state(untrack(() => firstTitle));
  let shot = $state<string>(untrack(() => firstShot ?? ""));
  // Closing saves. What was there when it opened is kept, so "Discard
  // changes" can be offered, and each change can be undone.
  let opened = $state(untrack(() => JSON.stringify([title, shot, $state.snapshot(plan)])));
  const dirty = $derived(!readOnly && JSON.stringify([title, shot, $state.snapshot(plan)]) !== opened);
  let asking = $state(false);
  function tryClose() {
    if (dirty || (fresh && !readOnly)) void save();
    else onclose();
  }
  const history = new UndoStack(
    () => [title, shot, $state.snapshot(plan)],
    (json) => {
      const [t, s, p] = JSON.parse(json);
      title = t;
      shot = s;
      plan = readPlan(JSON.stringify(p));
    },
  );
  let selected = $state<string | null>(null);
  let hidden = $state<Dept[]>([]);
  let saving = $state(false);
  let error = $state("");
  let svg = $state<SVGSVGElement>();
  let box = $state({ w: 800, h: 560 });
  let span = $state(12);
  const first = untrack(() => plan);
  const firstCenter = () => {
    const pts = [...first.set, ...first.gear];
    if (!pts.length) return { x: 0, z: 0 };
    return { x: pts.reduce((a, p) => a + p.x, 0) / pts.length, z: pts.reduce((a, p) => a + p.z, 0) / pts.length };
  };
  let center = $state(firstCenter());

  const selGear = $derived(plan.gear.find((g) => g.id === selected) ?? null);
  const selSet = $derived(plan.set.find((t) => t.id === selected) ?? null);
  const people = $derived(plan.set.filter((t) => t.kind === "person"));
  const unplaced = $derived(cast.filter((c) => !people.some((p) => p.label.toUpperCase() === c.toUpperCase())));
  const viewH = $derived((span * box.h) / Math.max(1, box.w));
  const linked = $derived(new Map(equipment.map((e) => [e.id, e])));

  onMount(() => {
    if (!svg) return;
    const ro = new ResizeObserver(() => {
      if (svg) box = { w: svg.clientWidth, h: svg.clientHeight };
    });
    ro.observe(svg);
    if (!first.set.length && !first.gear.length) span = 12;
    else {
      const xs = [...first.set, ...first.gear].map((p) => p.x);
      const zs = [...first.set, ...first.gear].map((p) => p.z);
      span = Math.min(60, Math.max(8, Math.max(...xs) - Math.min(...xs) + 5, (Math.max(...zs) - Math.min(...zs) + 5) * 1.4));
    }
    return () => ro.disconnect();
  });

  function freeSpot(): { x: number; z: number } {
    for (const r of [0, 1.2, 2.4, 3.6])
      for (const a of [0, 90, 180, 270, 45, 135, 225, 315]) {
        const at = { x: Math.round((center.x + Math.sin((a * Math.PI) / 180) * r) * 10) / 10, z: Math.round((center.z - Math.cos((a * Math.PI) / 180) * r) * 10) / 10 };
        if ([...plan.set, ...plan.gear].every((o) => Math.hypot(o.x - at.x, o.z - at.z) > 0.9)) return at;
      }
    return { x: center.x, z: center.z };
  }

  function addGear(kind: GearKind, at = freeSpot()) {
    const g = makeGear(kind, { x: snap(at.x), z: snap(at.z) }, plan);
    plan.gear.push(g);
    hidden = hidden.filter((d) => d !== g.dept);
    selected = g.id;
  }
  function addSet(kind: ThingKind, label = "", at = freeSpot()) {
    const t = makeSetPiece(kind, { x: snap(at.x), z: snap(at.z) }, plan, label);
    plan.set.push(t);
    selected = t.id;
  }
  function remove(id: string) {
    plan.gear = plan.gear.filter((g) => g.id !== id);
    plan.set = plan.set.filter((t) => t.id !== id);
    if (selected === id) selected = null;
  }
  function refresh() {
    if (!frame?.stage) return;
    plan = fromStage(frame.stage, $state.snapshot(plan) as Plan);
  }

  // Dragging things, their turn handles, and the floor.
  type Drag =
    | { what: "move" | "turn"; id: string; dx: number; dz: number }
    | { what: "pan"; sx: number; sy: number; cx: number; cz: number }
    | null;
  let drag: Drag = null;
  const item = (id: string): Gear | Thing | undefined => plan.gear.find((g) => g.id === id) ?? plan.set.find((t) => t.id === id);

  function point(e: PointerEvent): { x: number; z: number } {
    const m = svg!.getScreenCTM();
    if (!m) return { x: 0, z: 0 };
    const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(m.inverse());
    return { x: p.x, z: p.y };
  }
  /** On: positions land on a 25 cm grid and turns on 15° steps. */
  let snapping = $state(false);
  const snap = (v: number) => (snapping ? Math.round(v * 4) / 4 : Math.round(v * 100) / 100);
  const snapTurn = (a: number) => ((snapping ? Math.round(a / 15) * 15 : Math.round(a)) + 360) % 360;
  const angleTo = (from: { x: number; z: number }, to: { x: number; z: number }) =>
    ((Math.atan2(to.x - from.x, -(to.z - from.z)) * 180) / Math.PI + 360) % 360;

  function down(e: PointerEvent, what: "move" | "turn", id: string) {
    e.stopPropagation();
    selected = id;
    const g = plan.gear.find((x) => x.id === id);
    if (readOnly || (g ? !canGear(g) : !canSet)) return;
    const p = point(e);
    const it = item(id)!;
    drag = { what, id, dx: it.x - p.x, dz: it.z - p.z };
    svg?.setPointerCapture(e.pointerId);
  }
  function panStart(e: PointerEvent) {
    selected = null;
    drag = { what: "pan", sx: e.clientX, sy: e.clientY, cx: center.x, cz: center.z };
    svg?.setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    if (drag.what === "pan") {
      const k = span / (svg?.clientWidth || 1);
      center = { x: drag.cx - (e.clientX - drag.sx) * k, z: drag.cz - (e.clientY - drag.sy) * k };
      return;
    }
    const it = item(drag.id);
    if (!it) return;
    const p = point(e);
    if (drag.what === "move") {
      it.x = snap(p.x + drag.dx);
      it.z = snap(p.z + drag.dz);
    } else {
      it.turn = snapTurn(angleTo(it, p));
    }
  }
  function up() {
    drag = null;
  }
  // Drag a button from the side straight onto the floor.
  const DND = "application/x-prepro-overhead";
  function dragStart(e: DragEvent, what: string) {
    e.dataTransfer?.setData(DND, what);
    e.dataTransfer?.setData("text/plain", what);
    if (e.dataTransfer) e.dataTransfer.effectAllowed = "copy";
  }
  function dragOver(e: DragEvent) {
    if (readOnly || !e.dataTransfer?.types.includes(DND)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = "copy";
  }
  function drop(e: DragEvent) {
    const what = e.dataTransfer?.getData(DND);
    if (!what || readOnly) return;
    e.preventDefault();
    const m = svg!.getScreenCTM();
    if (!m) return;
    const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(m.inverse());
    const [type, kind, ...rest] = what.split(":");
    if (type === "set" && canSet) addSet(kind as ThingKind, rest.join(":"), { x: p.x, z: p.y });
    else if (canAdd(gearInfo(kind as GearKind).dept)) addGear(kind as GearKind, { x: p.x, z: p.y });
  }

  function wheel(e: WheelEvent) {
    e.preventDefault();
    span = Math.min(60, Math.max(4, span * (e.deltaY > 0 ? 1.12 : 1 / 1.12)));
  }

  function onkey(e: KeyboardEvent) {
    const el = e.target as HTMLElement;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      if (!readOnly) void save(true);
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z" && !readOnly && !el.closest("input, textarea")) {
      e.preventDefault();
      history.undo();
      return;
    }
    const it = selected ? item(selected) : undefined;
    if (readOnly || el.closest("input, textarea, [role=listbox]") || !it) return;
    if ("dept" in it ? !canGear(it as Gear) : !canSet) return;
    const step = e.shiftKey ? 0.5 : snapping ? 0.25 : 0.05;
    const k = e.key;
    if (k === "Delete" || k === "Backspace") remove(it.id);
    else if (k === "ArrowLeft") it.x = snap(it.x - step);
    else if (k === "ArrowRight") it.x = snap(it.x + step);
    else if (k === "ArrowUp") it.z = snap(it.z - step);
    else if (k === "ArrowDown") it.z = snap(it.z + step);
    else if (k === "q" || k === "Q") it.turn = snapTurn(it.turn - 15);
    else if (k === "e" || k === "E") it.turn = snapTurn(it.turn + 15);
    else return;
    e.preventDefault();
  }

  async function linkNew(g: Gear) {
    const name = g.label.trim() || gearInfo(g.kind).label;
    const id = await onaddequipment(deptOf(g.dept).equipment, name);
    if (id) g.equipment = id;
  }

  async function save(stay = false) {
    saving = true;
    error = "";
    try {
      const snapshot = $state.snapshot(plan) as Plan;
      await onsave({ title: title.trim(), shot, plan: JSON.stringify(snapshot), picture: planSvg(snapshot) }, stay);
      if (stay) opened = JSON.stringify([title, shot, snapshot]);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }

  const shotOptions = $derived([{ value: "", label: "Whole scene" }, ...shots.map((s) => ({ value: s.id, label: [s.number, s.size, s.description].filter(Boolean).join(" · ") }))]);
  const fromShot = $derived(frame ? shots.find((s) => s.id === frame.shot) : undefined);
  const equipmentOptions = (g: Gear) => {
    const dept = deptOf(g.dept).equipment.toLowerCase();
    const sorted = [...equipment].sort((a, b) => Number(b.department.toLowerCase() === dept) - Number(a.department.toLowerCase() === dept) || a.name.localeCompare(b.name));
    return [{ value: "", label: "Not linked" }, ...sorted.map((e) => ({ value: e.id, label: e.department ? `${e.name} (${e.department})` : e.name }))];
  };
  /** Gear this person may move or change: their own department's. */
  const canGear = (g: Gear) => !readOnly && (mine === null || mine.includes(g.dept));
  const canAdd = (d: Dept) => !readOnly && (mine === null || mine.includes(d));
  const canSet = $derived(!readOnly && mine === null);
  const reach = (t: Thing) => -0.75 * Math.max(1, t.scale) - (t.kind === "car" ? 2 : 0);
</script>

<svelte:window onkeydown={onkey} />

<Modal title="Overhead · {heading}" icon={MapIcon} onclose={tryClose} huge>
  <div class="overhead">
    <div class="main">
      <div class="floor-wrap" data-pin-surface={pin?.key} data-pin-label={pin?.label}>
        <svg
          bind:this={svg}
          class="floor"
          viewBox="{center.x - span / 2} {center.z - viewH / 2} {span} {viewH}"
          onpointermove={move}
          onpointerup={up}
          onpointercancel={up}
          onpointerdown={panStart}
          onwheel={wheel}
          ondragover={dragOver}
          ondrop={drop}
          role="application"
          aria-label="The set seen from above"
        >
          <defs>
            <pattern id="oh-fine" width="0.25" height="0.25" patternUnits="userSpaceOnUse">
              <path d="M0.25 0H0V0.25" fill="none" stroke="#e8e8ed" stroke-width="0.012" />
            </pattern>
            <pattern id="oh-grid" width="1" height="1" patternUnits="userSpaceOnUse">
              <path d="M1 0H0V1" fill="none" stroke="#d6d6dc" stroke-width="0.02" />
            </pattern>
          </defs>
          {#if snapping}<rect x={center.x - span * 3} y={center.z - span * 3} width={span * 6} height={span * 6} fill="url(#oh-fine)" />{/if}
          <rect x={center.x - span * 3} y={center.z - span * 3} width={span * 6} height={span * 6} fill="url(#oh-grid)" />
          {#each plan.gear as g (g.id)}
            {#if !hidden.includes(g.dept)}
              <g transform="translate({g.x} {g.z}) rotate({g.turn})" class="under">{@html wedgeSvg(g)}</g>
            {/if}
          {/each}
          {#each plan.set as t (t.id)}
            <g transform="translate({t.x} {t.z}) rotate({t.turn})" class="it" class:on={t.id === selected}
              onpointerdown={(e) => down(e, "move", t.id)} role="button" tabindex="-1" aria-label={t.label || t.kind}>
              {@html setPieceSvg(t)}
              {#if t.id === selected && canSet}
                <line y2={reach(t)} class="arm" />
                <circle cy={reach(t)} r="0.14" class="handle" role="slider" aria-label="Turn" aria-valuenow={t.turn} tabindex="-1"
                  onpointerdown={(e) => down(e, "turn", t.id)} />
              {/if}
            </g>
            {#if t.label}
              <text x={t.x} y={t.z + 0.55 * Math.max(1, t.scale) + (t.kind === "car" ? 2 : 0)} class="name">{t.label}</text>
            {/if}
          {/each}
          {#each plan.gear as g, i (g.id)}
            {#if !hidden.includes(g.dept)}
              {@const b = badgeAt(g)}
              {@const r = g.kind === "track" || g.kind === "arrow" ? -g.size / 2 - 0.4 : -0.9}
              <g transform="translate({g.x} {g.z}) rotate({g.turn})" class="it" class:on={g.id === selected}
                onpointerdown={(e) => down(e, "move", g.id)} role="button" tabindex="-1" aria-label={g.label}>
                <circle r={g.kind === "track" || g.kind === "arrow" ? 0.35 : 0.45} class="hit" />
                {@html gearSvg(g)}
                {#if g.id === selected && canGear(g)}
                  <line y2={r} class="arm" />
                  <circle cy={r} r="0.14" class="handle" role="slider" aria-label="Turn" aria-valuenow={g.turn} tabindex="-1"
                    onpointerdown={(e) => down(e, "turn", g.id)} />
                {/if}
              </g>
              {#if g.kind === "note" && g.label}<text x={g.x} y={g.z + 0.42} class="name small">{g.label}</text>{/if}
              <g class="badge" style:--c={deptOf(g.dept).color}>
                <circle cx={b.x} cy={b.z} r="0.2" />
                <text x={b.x} y={b.z + 0.075}>{i + 1}</text>
              </g>
            {/if}
          {/each}
        </svg>
        {#if !plan.set.length && !plan.gear.length}
          <p class="hint">Add the set and gear on the right, then drag them into place.</p>
        {/if}
        <span class="layers" role="group" aria-label="Show or hide departments">
          {#each DEPTS as d (d.id)}
            {@const off = hidden.includes(d.id)}
            <button class="layer" class:off style:--c={d.color} aria-pressed={!off}
              onclick={() => (hidden = off ? hidden.filter((x) => x !== d.id) : [...hidden, d.id])}>
              {#if off}<EyeOff size={13} aria-hidden="true" />{:else}<Eye size={13} aria-hidden="true" />{/if} {d.label}
            </button>
          {/each}
        </span>
        <span class="tip small">Drag to move. The round handle turns. Drag the floor to look around.</span>
        <span class="zoom">
          <button class="btn small snap" class:on={snapping} aria-pressed={snapping} onclick={() => (snapping = !snapping)}
            title={snapping ? "Snapping: things land on a 25 cm grid and turn in 15° steps. Click to place freely." : "Placing freely. Click to snap to a 25 cm grid."}>
            <Magnet size={14} aria-hidden="true" /> Snap
          </button>
          <button class="btn icon-only small" onclick={() => (span = Math.min(60, span * 1.4))} aria-label="Show more of the floor"><Minus size={14} /></button>
          <button class="btn icon-only small" onclick={() => (span = Math.max(4, span / 1.4))} aria-label="Show less of the floor"><Plus size={14} /></button>
        </span>
      </div>
      <div class="foot">
        <span class="grow"></span>
        {#if error}<span class="error" role="alert">{error}</span>{/if}
        {#if !readOnly}
          <button class="btn icon-only" onclick={() => history.undo()} disabled={!history.canUndo} title="Undo (Ctrl+Z)" aria-label="Undo"><Undo2 size={16} /></button>
          {#if dirty}<button class="btn ghost" onclick={() => (asking = true)}>Discard changes</button>{/if}
        {/if}
        <button class="btn primary" onclick={tryClose} disabled={saving}>{saving ? "Saving…" : "Done"}</button>
      </div>
    </div>

    <aside class="side">
      <section class="box">
        <input class="field" bind:value={title} maxlength="120" placeholder="Name, such as “Wide, lamp side”" aria-label="Name" disabled={readOnly} />
        <span class="lbl">For</span>
        <Select label="Shot" value={shot} options={shotOptions} onchange={(v) => (shot = v)} disabled={readOnly} />
        {#if frame?.stage && canSet}
          <button class="btn small" onclick={refresh} title="Bring in the people, props, and camera from the 3D blocking again. Gear stays where it is.">
            <RefreshCw size={14} aria-hidden="true" /> Update from shot {fromShot?.number ?? ""} blocking
          </button>
        {/if}
      </section>

      {#if !readOnly}
        <section class="adds">
          {#if canSet}
          <h3>Set</h3>
          <div class="btns">
            {#each KINDS as k (k.kind)}
              {@const I = SET_ICONS[k.kind]}
              <button class="btn small" draggable="true" ondragstart={(e) => dragStart(e, `set:${k.kind}`)} onclick={() => addSet(k.kind)}><I size={14} aria-hidden="true" /> {k.label}</button>
            {/each}
            {#each unplaced as name (name)}
              <button class="btn small ghost" draggable="true" ondragstart={(e) => dragStart(e, `set:person:${name}`)} onclick={() => addSet("person", name)}><Plus size={13} aria-hidden="true" /> {name}</button>
            {/each}
          </div>
          {/if}
          {#each DEPTS.filter((d) => canAdd(d.id)) as d (d.id)}
            <h3 style:--c={d.color}><i class="dot"></i>{d.label}</h3>
            <div class="btns">
              {#each GEAR.filter((x) => x.dept === d.id) as g (g.kind)}
                <button class="btn small" draggable="true" ondragstart={(e) => dragStart(e, `gear:${g.kind}`)} onclick={() => addGear(g.kind)}>
                  <svg viewBox="-0.6 -0.6 1.2 1.2" width="16" height="16" aria-hidden="true">{@html gearSvg({ ...makeGear(g.kind, { x: 0, z: 0 }, { v: 1, set: [], gear: [] }), size: g.kind === "track" || g.kind === "arrow" ? 1 : 1 })}</svg>
                  {g.label}
                </button>
              {/each}
            </div>
          {/each}
        </section>
      {/if}

      {#if selGear}
        {@const g = selGear}
        <section class="box" style:--c={deptOf(g.dept).color}>
          <div class="row">
            <span class="num">{plan.gear.indexOf(g) + 1}</span>
            <input class="field" value={g.label} maxlength="60" aria-label="Name" disabled={!canGear(g)} oninput={(e) => (g.label = e.currentTarget.value)} />
            {#if canGear(g)}<button class="btn icon-only" onclick={() => remove(g.id)} aria-label="Remove" title="Remove (Delete)"><Trash2 size={15} /></button>{/if}
          </div>
          <label>Facing <input type="range" min="0" max="355" step="5" bind:value={g.turn} disabled={!canGear(g)} /></label>
          {#if g.kind === "track" || g.kind === "arrow"}
            <label>Length <span class="small muted">{g.size.toFixed(1)} m</span><input type="range" min="1" max="15" step="0.5" bind:value={g.size} disabled={!canGear(g)} /></label>
          {:else}
            <label>Size <input type="range" min="0.5" max="2.5" step="0.1" bind:value={g.size} disabled={!canGear(g)} /></label>
          {/if}
          {#if isLight(g.kind)}
            <label>Beam <span class="small muted">{g.spread}°</span><input type="range" min="10" max="150" step="5" bind:value={g.spread} disabled={!canGear(g)} /></label>
          {/if}
          {#if g.kind === "camera"}
            <span class="lbl">Lens</span>
            <Select label="Lens" value={String(g.lens ?? 35)} options={LENSES.map((l) => ({ value: String(l), label: `${l}mm` }))} onchange={(v) => (g.lens = Number(v))} disabled={!canGear(g)} />
          {/if}
          {#if g.dept !== "notes"}
            <span class="lbl">On the equipment list</span>
            <Select label="Equipment list row" value={g.equipment ?? ""} options={equipmentOptions(g)} onchange={(v) => (g.equipment = v || undefined)} disabled={!canGear(g)} />
            {#if !g.equipment && canGear(g)}
              <button class="btn small" onclick={() => linkNew(g)}><Plus size={13} aria-hidden="true" /> Add “{g.label || gearInfo(g.kind).label}” to the equipment list</button>
            {/if}
          {/if}
        </section>
      {:else if selSet}
        {@const t = selSet}
        <section class="box">
          <div class="row">
            <input class="field" value={t.label} maxlength="60" placeholder={t.kind === "person" ? "Name (optional)" : "Label (optional)"} aria-label="Name" disabled={!canSet}
              oninput={(e) => (t.label = e.currentTarget.value)} />
            {#if canSet}<button class="btn icon-only" onclick={() => remove(t.id)} aria-label="Remove" title="Remove (Delete)"><Trash2 size={15} /></button>{/if}
          </div>
          <label>Facing <input type="range" min="0" max="355" step="5" bind:value={t.turn} disabled={!canSet} /></label>
          <label>Size <input type="range" min="0.4" max="{FOOTPRINT[t.kind][0] > 2 ? 4 : 2.5}" step="0.05" bind:value={t.scale} disabled={!canSet} /></label>
        </section>
      {/if}

      {#if plan.gear.length}
        <section class="key">
          <h3>Key</h3>
          <ol>
            {#each plan.gear as g, i (g.id)}
              {@const e = g.equipment ? linked.get(g.equipment) : undefined}
              <li>
                <button class:on={g.id === selected} onclick={() => (selected = g.id)} style:--c={deptOf(g.dept).color}>
                  <span class="num">{i + 1}</span>
                  <span class="what">{g.label || gearInfo(g.kind).label}{#if e}<span class="small muted"> · {e.name}</span>{/if}</span>
                </button>
              </li>
            {/each}
          </ol>
        </section>
      {/if}
    </aside>
  </div>
</Modal>

{#if asking}
  <DiscardChanges onkeep={() => (asking = false)} ondiscard={onclose} />
{/if}

<style>
  .overhead { display: grid; grid-template-columns: minmax(0, 1fr) clamp(19rem, 22vw, 24rem); gap: 1rem; height: calc(96vh - 10.5rem); min-height: 26rem; }
  .main { display: grid; grid-template-rows: minmax(0, 1fr) auto; gap: 0.6rem; min-width: 0; min-height: 0; }
  .floor-wrap { position: relative; min-height: 0; border: 1px solid var(--border); border-radius: var(--radius-sm); overflow: hidden; background: #fff; }
  .floor { display: block; width: 100%; height: 100%; touch-action: none; user-select: none; }
  .hint {
    position: absolute; left: 50%; top: 50%; transform: translate(-50%, -50%); margin: 0; padding: 0.6rem 1rem; border-radius: 999px;
    background: rgb(0 0 0 / 0.06); color: #333; font-size: 0.9rem; pointer-events: none; text-align: center;
  }
  .tip { position: absolute; left: 0.6rem; top: 0.55rem; color: #666; pointer-events: none; background: rgb(255 255 255 / 0.85); padding: 0.1rem 0.35rem; border-radius: 4px; }
  .zoom { position: absolute; right: 0.5rem; top: 0.5rem; display: inline-flex; gap: 0.25rem; }
  .it { cursor: var(--cur-grab, grab); }
  .snap.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 14%, var(--surface)); }
  /* A filter here draws as a big dark blob in some engines, so outline instead. */
  .it.on :global(:is(rect, ellipse)) { stroke: var(--accent); stroke-width: 0.04; }
  .it.on .hit { fill: color-mix(in srgb, var(--accent) 18%, transparent); stroke: var(--accent); stroke-width: 0.03; }
  .hit { fill: transparent; }
  .under { pointer-events: none; }
  .arm { stroke: var(--accent); stroke-width: 0.04; stroke-dasharray: 0.1 0.08; }
  .handle { fill: #fff; stroke: var(--accent); stroke-width: 0.06; cursor: var(--cur-pointer, alias); }
  .name { font: 700 0.3px "Atkinson Hyperlegible", system-ui, sans-serif; text-anchor: middle; fill: #222; pointer-events: none; paint-order: stroke; stroke: #fff; stroke-width: 0.07; }
  .name.small { font-size: 0.26px; }
  .badge { pointer-events: none; }
  .badge circle { fill: #fff; stroke: var(--c); stroke-width: 0.04; }
  .badge text { font: 700 0.21px "Atkinson Hyperlegible", system-ui, sans-serif; text-anchor: middle; fill: #222; }
  .foot { display: flex; align-items: center; gap: 0.5rem; flex-wrap: wrap; }
  .foot .btn { display: inline-flex; align-items: center; gap: 0.4rem; }
  .grow { flex: 1; }
  .layers { position: absolute; left: 0.5rem; bottom: 0.5rem; display: inline-flex; gap: 0.25rem; flex-wrap: wrap; }
  .layer {
    display: inline-flex; align-items: center; gap: 0.25rem; font: inherit; font-size: 0.8rem; font-weight: 600; padding: 0.15rem 0.55rem;
    border-radius: 999px; border: 1px solid color-mix(in srgb, var(--c) 50%, transparent); background: color-mix(in srgb, var(--c) 14%, #fff); color: #222; cursor: var(--cur-pointer, pointer);
  }
  .layer.off { opacity: 0.6; background: #fff; }
  .error { color: var(--danger); font-weight: 600; font-size: 0.85rem; }
  .side { display: flex; flex-direction: column; gap: 0.7rem; overflow: auto; min-height: 0; padding-right: 0.2rem; }
  .box { display: grid; gap: 0.45rem; padding: 0.75rem; border: 1px solid var(--border); border-radius: var(--radius-sm); }
  .box label { display: grid; grid-template-columns: 4.5rem minmax(0, 1fr); align-items: center; gap: 0.4rem; font-size: 0.85rem; font-weight: 600; }
  .box label:has(.muted) { grid-template-columns: 4.5rem 3rem minmax(0, 1fr); }
  .box .btn { display: inline-flex; align-items: center; gap: 0.3rem; justify-self: start; }
  .lbl { font-size: 0.8rem; font-weight: 600; margin-bottom: -0.25rem; }
  .row { display: flex; gap: 0.4rem; align-items: center; }
  .row .field { flex: 1; min-width: 0; }
  .adds h3, .key h3 { margin: 0.4rem 0 0.3rem; font-size: 0.85rem; display: flex; align-items: center; gap: 0.35rem; }
  .adds h3:first-child { margin-top: 0; }
  .dot { width: 0.6rem; height: 0.6rem; border-radius: 50%; background: var(--c); display: inline-block; }
  .btns { display: flex; flex-wrap: wrap; gap: 0.3rem; }
  .btns .btn { display: inline-flex; align-items: center; gap: 0.3rem; }
  .num {
    display: inline-grid; place-items: center; min-width: 1.3rem; height: 1.3rem; border-radius: 50%; font-size: 0.75rem; font-weight: 700;
    border: 2px solid var(--c, var(--accent)); background: var(--surface);
  }
  .key ol { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.15rem; }
  .key button { display: flex; align-items: center; gap: 0.45rem; width: 100%; text-align: left; font: inherit; font-size: 0.85rem; padding: 0.2rem 0.35rem; border: 0; border-radius: var(--radius-sm); background: none; color: var(--text); cursor: var(--cur-pointer, pointer); }
  .key button.on, .key button:hover { background: var(--surface-2); }
  @media (max-width: 900px) {
    .overhead { grid-template-columns: 1fr; height: auto; }
    .floor-wrap { height: 55vh; }
  }
</style>
