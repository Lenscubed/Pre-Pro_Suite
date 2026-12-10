<script lang="ts">
  // 3D blocking: place mannequins and simple props on a floor, put the
  // camera where it would go, and save what it sees as a storyboard frame.
  // Nothing is placed for you; the stage starts empty.
  import { onDestroy, onMount, untrack } from "svelte";
  import { Box, Camera, Car, DoorOpen, Armchair, PersonStanding, RectangleHorizontal, Table2, Trash2, Minus, Plus, Undo2 } from "@lucide/svelte";
  import Modal from "./Modal.svelte";
  import DiscardChanges from "./DiscardChanges.svelte";
  import Thirds from "./Thirds.svelte";
  import { UndoStack } from "$lib/undo.svelte";
  import Select from "./Select.svelte";
  import {
    ASPECTS, FOOTPRINT, KINDS, LENSES, POSES, SKIES, autoSky, fovs, lensText, makeThing, newStage, readStage, shotAngle, shotSize,
    aspectRatio, type Stage, type Thing, type ThingKind,
  } from "$lib/blocking";
  import { fullSize } from "$lib/shotSizes";
  import type { StageView } from "$lib/stage3d";

  let { title, shotNumber, start = "", cast = [], time = null, weather, pin = null, onsave, onclose }: {
    title: string;
    /** Lets chat pins sit on the picture: the pin surface's key and name. */
    pin?: { key: string; label: string } | null;
    shotNumber: string;
    /** The scene heading's time of day, such as "NIGHT", for the first sky. */
    time?: string | null;
    /** Looks up the shoot day's weather, if the call sheet has it. */
    weather?: () => Promise<string>;
    /** A saved stage (JSON) to keep working on. */
    start?: string;
    /** Names from the scene, offered as quick "add" buttons. */
    cast?: string[];
    /** Base64 PNG, the stage as JSON, and whether to fill in the shot's lens, size, and angle. */
    onsave: (png: string, stage: string, fill: { lens: string; size: string; angle: string } | null, stay?: boolean) => Promise<void> | void;
    onclose: () => void;
  } = $props();

  const ICONS: Record<ThingKind, typeof Box> = {
    person: PersonStanding, box: Box, chair: Armchair, table: Table2, door: DoorOpen, car: Car, wall: RectangleHorizontal,
  };

  // Read once: the stage is edited here, then saved back.
  const first = untrack(() => start);
  let stage = $state<Stage>(first ? readStage(first) : newStage());
  // A stage saved before skies existed (or a new one) starts with the
  // scene's time of day; the person can change it.
  const fresh = untrack(() => !first || !JSON.parse(first).sky);
  if (fresh) untrack(() => (stage.sky = autoSky(time)));
  let opened = $state(untrack(() => JSON.stringify($state.snapshot(stage))));
  let asking = $state(false);
  // Closing saves; "Discard changes" goes back to how it opened.
  const dirty = $derived(JSON.stringify($state.snapshot(stage)) !== opened);
  function tryClose() {
    if (dirty && !glError) void save();
    else onclose();
  }
  const history = new UndoStack(() => $state.snapshot(stage), (json) => (stage = readStage(json)));
  let selected = $state<string | null>(null);
  let fill = $state(true);
  let saving = $state(false);
  let glError = $state("");
  let canvas = $state<HTMLCanvasElement>();
  let viewBox = $state<HTMLDivElement>();
  let svg = $state<SVGSVGElement>();
  let view: StageView | null = null;
  let size = $state({ w: 640, h: 360 });
  let span = $state(11);
  /** The middle of the plan, in meters; drag the empty floor to move it. */
  let center = $state(untrack(() => ({ x: stage.camera.x, z: stage.camera.z - 3 })));

  const sel = $derived(stage.things.find((t) => t.id === selected) ?? null);
  const people = $derived(stage.things.filter((t) => t.kind === "person"));
  const unplaced = $derived(cast.filter((c) => !people.some((p) => p.label.toUpperCase() === c.toUpperCase())));
  const measured = $derived({ lens: lensText(stage.camera), size: shotSize(stage), angle: shotAngle(stage) });
  const ratio = $derived(aspectRatio(stage.camera.aspect));
  const hfov = $derived(fovs(stage.camera).h);

  function fit() {
    if (!viewBox) return;
    const W = viewBox.clientWidth;
    const H = viewBox.clientHeight;
    let w = W;
    let h = w / ratio;
    if (h > H) {
      h = H;
      w = h * ratio;
    }
    size = { w: Math.floor(w), h: Math.floor(h) };
  }

  onMount(() => {
    // Rain or clouds on the call sheet turn a day sky grey.
    if (fresh && weather) {
      const before = stage.sky;
      weather()
        .then((w) => {
          const next = autoSky(time, w);
          if (next !== before && stage.sky === before) {
            const untouched = JSON.stringify($state.snapshot(stage)) === opened;
            stage.sky = next;
            if (untouched) opened = JSON.stringify($state.snapshot(stage));
          }
        })
        .catch(() => {});
    }
    let ro: ResizeObserver | undefined;
    import("$lib/stage3d").then(({ StageView }) => {
      try {
        view = new StageView(canvas!);
        view.renderer.setPixelRatio(Math.min(2, window.devicePixelRatio || 1));
      } catch {
        glError = "3D needs graphics support (WebGL) that this computer doesn't offer right now. Drawing and pictures still work.";
        return;
      }
      ro = new ResizeObserver(fit);
      if (viewBox) ro.observe(viewBox);
      fit();
      draw();
    });
    return () => ro?.disconnect();
  });
  onDestroy(() => {
    cancelAnimationFrame(frame);
    view?.dispose();
  });

  // One redraw per screen frame, however many mouse moves come in.
  let frame = 0;
  function draw() {
    if (!view || frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      if (!view) return;
      view.update($state.snapshot(stage) as Stage);
      view.render(size.w, size.h);
    });
  }
  $effect(() => {
    void JSON.stringify(stage);
    void size.w;
    void size.h;
    void ratio;
    draw();
  });
  $effect(() => {
    void ratio;
    fit();
  });

  function add(kind: ThingKind, label = "") {
    // In front of the camera, a few steps away, at the first free spot.
    const c = stage.camera;
    const p = (c.pan * Math.PI) / 180;
    const big = kind === "car" ? 2.5 : 0;
    let at = { x: 0, z: 0 };
    search: for (const d of [3.5 + big, 5 + big, 6.5 + big, 8 + big]) {
      for (const off of [0, 1.2, -1.2, 2.4, -2.4]) {
        at = { x: c.x + Math.sin(p) * d + Math.cos(p) * off, z: c.z - Math.cos(p) * d + Math.sin(p) * off };
        if (stage.things.every((o) => Math.hypot(o.x - at.x, o.z - at.z) > (o.kind === "car" || kind === "car" ? 2.6 : 0.9))) break search;
      }
    }
    const t = makeThing(kind, stage, at, label);
    if (kind === "person") t.turn = (c.pan + 180) % 360;
    else t.turn = c.pan;
    stage.things.push(t);
    selected = t.id;
  }

  function remove(id: string) {
    stage.things = stage.things.filter((t) => t.id !== id);
    if (selected === id) selected = null;
  }

  // Plan view: drag things, the camera, and their turn handles.
  type Drag =
    | { what: "thing" | "turn"; id: string; dx: number; dz: number }
    | { what: "cam" | "aim"; dx: number; dz: number }
    | { what: "pan"; sx: number; sy: number; cx: number; cz: number }
    | null;
  let drag: Drag = null;

  function point(e: PointerEvent): { x: number; z: number } {
    const m = svg!.getScreenCTM();
    if (!m) return { x: 0, z: 0 };
    const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(m.inverse());
    return { x: p.x, z: p.y };
  }
  /** No snapping: positions keep to the centimeter. */
  const snap = (v: number) => Math.round(v * 100) / 100;
  const angleTo = (from: { x: number; z: number }, to: { x: number; z: number }) =>
    ((Math.atan2(to.x - from.x, -(to.z - from.z)) * 180) / Math.PI + 360) % 360;

  function down(e: PointerEvent, d: NonNullable<Drag>) {
    e.stopPropagation();
    const p = point(e);
    if (d.what === "pan") return;
    if (d.what === "thing") {
      const t = stage.things.find((x) => x.id === d.id)!;
      d.dx = t.x - p.x;
      d.dz = t.z - p.z;
      selected = d.id;
    } else if (d.what === "cam") {
      d.dx = stage.camera.x - p.x;
      d.dz = stage.camera.z - p.z;
    }
    drag = d;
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
    const p = point(e);
    if (drag.what === "thing") {
      const t = stage.things.find((x) => x.id === (drag as { id: string }).id);
      if (t) {
        t.x = snap(p.x + drag.dx);
        t.z = snap(p.z + drag.dz);
      }
    } else if (drag.what === "turn") {
      const t = stage.things.find((x) => x.id === (drag as { id: string }).id);
      if (t) t.turn = Math.round(angleTo(t, p)) % 360;
    } else if (drag.what === "cam") {
      stage.camera.x = snap(p.x + drag.dx);
      stage.camera.z = snap(p.z + drag.dz);
    } else {
      stage.camera.pan = Math.round(angleTo(stage.camera, p)) % 360;
    }
  }
  function up() {
    drag = null;
  }

  // The camera view moves like Blender's viewport: drag (or middle-drag)
  // to orbit, Shift+drag to pan, scroll or Ctrl+drag to move in and out,
  // and the number pad for front, side, and top views.
  type Look = { x: number; y: number; z: number };
  const r1 = (v: number) => Math.round(v * 100) / 100;
  function forward(pan: number, tilt: number): Look {
    const p = (pan * Math.PI) / 180;
    const t = (tilt * Math.PI) / 180;
    return { x: Math.sin(p) * Math.cos(t), y: Math.sin(t), z: -Math.cos(p) * Math.cos(t) };
  }
  /** How far ahead the camera turns around: the selected thing, or what's in front. */
  function pivotDistance(): number {
    const c = stage.camera;
    const f = forward(c.pan, c.tilt);
    const target = sel ?? stage.things
      .map((t) => ({ t, ahead: (t.x - c.x) * f.x + (t.z - c.z) * f.z }))
      .filter((o) => o.ahead > 0.5)
      .sort((a, b) => a.ahead - b.ahead)[0]?.t;
    if (!target) return 4;
    return Math.max(0.6, Math.hypot(target.x - c.x, 1 - c.height, target.z - c.z));
  }
  /** Moves the camera. While dragging nothing is rounded, so small moves add up smoothly; it's tidied when the drag ends. */
  function setCamera(pos: Look, pan: number, tilt: number, exact = !!nav) {
    const c = stage.camera;
    const r = exact ? (v: number) => v : r1;
    const a = exact ? (v: number) => v : (v: number) => Math.round(v * 10) / 10;
    c.x = r(pos.x);
    c.z = r(pos.z);
    c.height = r(Math.min(30, Math.max(0.05, pos.y)));
    c.pan = a(((pan % 360) + 360) % 360);
    c.tilt = a(Math.min(89, Math.max(-89, tilt)));
  }
  function orbit(dPan: number, dTilt: number, dist = pivotDistance()) {
    const c = stage.camera;
    const f = forward(c.pan, c.tilt);
    const p = { x: c.x + f.x * dist, y: c.height + f.y * dist, z: c.z + f.z * dist };
    const pan = c.pan + dPan;
    const tilt = Math.min(89, Math.max(-89, c.tilt + dTilt));
    const g = forward(pan, tilt);
    setCamera({ x: p.x - g.x * dist, y: p.y - g.y * dist, z: p.z - g.z * dist }, pan, tilt);
  }
  function lookFrom(pan: number, tilt: number) {
    orbit(pan - stage.camera.pan, tilt - stage.camera.tilt);
  }
  function dolly(by: number) {
    const c = stage.camera;
    const f = forward(c.pan, c.tilt);
    setCamera({ x: c.x + f.x * by, y: c.height + f.y * by, z: c.z + f.z * by }, c.pan, c.tilt);
  }
  let nav: { mode: "orbit" | "pan" | "dolly"; x: number; y: number; dist: number } | null = null;
  let moving = $state(false);
  function navDown(e: PointerEvent) {
    if (e.button !== 0 && e.button !== 1) return;
    e.preventDefault();
    const mode = e.shiftKey ? "pan" : e.ctrlKey || e.metaKey ? "dolly" : "orbit";
    nav = { mode, x: e.clientX, y: e.clientY, dist: pivotDistance() };
    moving = true;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function navMove(e: PointerEvent) {
    if (!nav) return;
    const dx = e.clientX - nav.x;
    const dy = e.clientY - nav.y;
    nav.x = e.clientX;
    nav.y = e.clientY;
    const c = stage.camera;
    if (nav.mode === "orbit") orbit(dx * 0.3, -dy * 0.3, nav.dist);
    else if (nav.mode === "dolly") dolly(-dy * 0.01 * nav.dist);
    else {
      // Slide sideways and up, at a speed that keeps the pivot under the mouse.
      const k = (nav.dist * 2 * Math.tan(fovs(c).v / 2)) / Math.max(1, size.h);
      const p = (c.pan * Math.PI) / 180;
      const t = (c.tilt * Math.PI) / 180;
      const right = { x: Math.cos(p), z: Math.sin(p) };
      const up = { x: -Math.sin(p) * Math.sin(t), y: Math.cos(t), z: Math.cos(p) * Math.sin(t) };
      setCamera({ x: c.x - right.x * dx * k + up.x * dy * k, y: c.height + up.y * dy * k, z: c.z - right.z * dx * k + up.z * dy * k }, c.pan, c.tilt);
    }
  }
  function navUp() {
    if (!nav) return;
    nav = null;
    moving = false;
    const c = stage.camera;
    setCamera({ x: c.x, y: c.height, z: c.z }, c.pan, c.tilt, false);
  }
  function onwheel(e: WheelEvent) {
    e.preventDefault();
    dolly(-Math.sign(e.deltaY) * Math.min(1.5, pivotDistance() * 0.12));
  }
  function viewKey(e: KeyboardEvent): boolean {
    const ctrl = e.ctrlKey || e.metaKey;
    const c = stage.camera;
    switch (e.code) {
      case "Numpad1": lookFrom(ctrl ? 180 : 0, 0); break;
      case "Numpad3": lookFrom(ctrl ? 90 : 270, 0); break;
      case "Numpad7": lookFrom(c.pan, ctrl ? 89 : -89); break;
      case "Numpad4": orbit(15, 0); break;
      case "Numpad6": orbit(-15, 0); break;
      case "Numpad8": orbit(0, 15); break;
      case "Numpad2": orbit(0, -15); break;
      case "NumpadAdd": dolly(0.5); break;
      case "NumpadSubtract": dolly(-0.5); break;
      default: return false;
    }
    e.preventDefault();
    return true;
  }

  function onkey(e: KeyboardEvent) {
    const el = e.target as HTMLElement;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      if (!glError) void save(true);
      return;
    }
    if (el.closest("input, textarea, [role=listbox]")) return;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
      e.preventDefault();
      history.undo();
      return;
    }
    if (viewKey(e) || !sel) return;
    const step = e.shiftKey ? 0.5 : 0.1;
    const k = e.key;
    if (k === "Delete" || k === "Backspace") remove(sel.id);
    else if (k === "ArrowLeft") sel.x = snap(sel.x - step);
    else if (k === "ArrowRight") sel.x = snap(sel.x + step);
    else if (k === "ArrowUp") sel.z = snap(sel.z - step);
    else if (k === "ArrowDown") sel.z = snap(sel.z + step);
    else if (k === "q" || k === "Q") sel.turn = (sel.turn + 345) % 360;
    else if (k === "e" || k === "E") sel.turn = (sel.turn + 15) % 360;
    else return;
    e.preventDefault();
  }

  async function save(stay = false) {
    if (!view) return;
    saving = true;
    try {
      const snapshot = $state.snapshot(stage) as Stage;
      view.update(snapshot);
      const png = view.picture(snapshot);
      draw();
      await onsave(png, JSON.stringify(snapshot), fill ? measured : null, stay);
      if (stay) opened = JSON.stringify(snapshot);
    } finally {
      saving = false;
    }
  }

  const wedge = $derived.by(() => {
    const L = span * 1.5;
    const s = Math.tan(hfov / 2) * L;
    return `M0,0 L${-s},${-L} L${s},${-L} Z`;
  });
  const fillText = $derived([measured.lens, measured.size && fullSize(measured.size).toLowerCase(), measured.angle.toLowerCase()].filter(Boolean).join(", "));
</script>

<svelte:window onkeydown={onkey} />

<Modal {title} icon={Camera} onclose={tryClose} huge>
  <div class="blocking">
    <div class="shot-col">
      <div class="view" bind:this={viewBox}>
        {#if glError}
          <p class="muted gl">{glError}</p>
        {:else}
          <div class="frame" data-pin-surface={pin?.key} data-pin-label={pin?.label} style:width="{size.w}px" style:height="{size.h}px">
            <canvas bind:this={canvas} style:width="{size.w}px" style:height="{size.h}px" aria-label="What the camera sees. Drag to orbit, Shift+drag to pan, scroll to move in."
              class:moving onpointerdown={navDown} onpointermove={navMove} onpointerup={navUp} onpointercancel={navUp} onwheel={onwheel}
              onauxclick={(e) => e.preventDefault()}></canvas>
            <Thirds />
          </div>
          <span class="nav-tip" title="Number pad: 1 front, 3 side, 7 top (Ctrl for the other side), 2 4 6 8 turn around, + and − move in and out">
            Drag to orbit · Shift+drag to pan · Scroll to move in
          </span>
          {#if !stage.things.length}
            <p class="hint">Add people and props on the right, then move the camera to frame the shot.</p>
          {/if}
        {/if}
      </div>
      <div class="readout">
        <span class="chip">{measured.lens}</span>
        <span class="chip">{measured.size ? fullSize(measured.size) : "Nobody in frame"}</span>
        <span class="chip">{measured.angle}</span>
        <label class="fill" title="Sets shot {shotNumber} to {fillText}"><input type="checkbox" bind:checked={fill} /> Fill these in on shot {shotNumber}</label>
        <span class="grow"></span>
<Thirds button />
        <button class="btn icon-only" onclick={() => history.undo()} disabled={!history.canUndo} title="Undo (Ctrl+Z)" aria-label="Undo"><Undo2 size={16} /></button>
        {#if dirty}<button class="btn ghost" onclick={() => (asking = true)}>Discard changes</button>{/if}
        <button class="btn primary" onclick={tryClose} disabled={saving}>{saving ? "Saving…" : "Done"}</button>
      </div>
    </div>

    <aside class="side">
      <div class="plan-head">
        <h3>From Above</h3>
        <span class="small muted">Drag things and the camera; the round handles turn them. Drag the floor to look around.</span>
        <span class="zoom">
          <button class="btn icon-only small" onclick={() => (span = Math.min(60, span * 1.4))} aria-label="Show more of the floor"><Minus size={14} /></button>
          <button class="btn icon-only small" onclick={() => (span = Math.max(6, span / 1.4))} aria-label="Show less of the floor"><Plus size={14} /></button>
        </span>
      </div>
      <svg
        bind:this={svg}
        class="plan"
        viewBox="{center.x - span / 2} {center.z - span / 2} {span} {span}"
        onpointermove={move}
        onpointerup={up}
        onpointercancel={up}
        onpointerdown={panStart}
        role="application"
        aria-label="The floor seen from above"
      >
        <defs>
          <pattern id="grid" width="1" height="1" patternUnits="userSpaceOnUse">
            <path d="M1 0H0V1" fill="none" stroke="var(--border)" stroke-width="0.02" />
          </pattern>
        </defs>
        <rect x={center.x - span * 2} y={center.z - span * 2} width={span * 4} height={span * 4} fill="url(#grid)" />
        <g transform="translate({stage.camera.x} {stage.camera.z}) rotate({stage.camera.pan})">
          <path d={wedge} class="wedge" />
        </g>
        {#each stage.things as t (t.id)}
          {@const [w, d] = FOOTPRINT[t.kind]}
          <g transform="translate({t.x} {t.z}) rotate({t.turn})" class="thing" class:on={t.id === selected}
            onpointerdown={(e) => down(e, { what: "thing", id: t.id, dx: 0, dz: 0 })} role="button" tabindex="-1" aria-label={t.label || t.kind}>
            {#if t.kind === "person"}
              <ellipse rx={0.27 * t.scale} ry={0.16 * t.scale} fill={t.color} />
              <circle r={0.11 * t.scale} fill={t.color} stroke="var(--surface)" stroke-width="0.03" />
              <path d="M-0.06,{-0.1 * t.scale} L0,{-0.22 * t.scale} L0.06,{-0.1 * t.scale} Z" fill="var(--ink)" />
            {:else}
              <rect x={(-w * t.scale) / 2} y={(-d * t.scale) / 2} width={w * t.scale} height={d * t.scale} rx="0.04" fill={t.color} />
              <line x1={(-w * t.scale) / 2} x2={(w * t.scale) / 2} y1={(-d * t.scale) / 2} y2={(-d * t.scale) / 2} stroke="var(--ink)" stroke-width="0.05" />
            {/if}
            {#if t.id === selected}
              <line y2={-0.75 * Math.max(1, t.scale) - (t.kind === "car" ? 2 : 0)} class="arm" />
              <circle cy={-0.75 * Math.max(1, t.scale) - (t.kind === "car" ? 2 : 0)} r="0.14" class="handle" role="slider" aria-label="Turn" aria-valuenow={t.turn} tabindex="-1"
                onpointerdown={(e) => down(e, { what: "turn", id: t.id, dx: 0, dz: 0 })} />
            {/if}
          </g>
          {#if t.label}
            <text x={t.x} y={t.z + 0.55 * Math.max(1, t.scale) + (t.kind === "car" ? 2 : 0)} class="name">{t.label}</text>
          {/if}
        {/each}
        <g transform="translate({stage.camera.x} {stage.camera.z}) rotate({stage.camera.pan})" class="cam">
          <line y2="-1.4" class="arm" />
          <rect x="-0.28" y="-0.05" width="0.56" height="0.4" rx="0.06" role="button" tabindex="-1" aria-label="Camera" onpointerdown={(e) => down(e, { what: "cam", dx: 0, dz: 0 })} />
          <path d="M-0.16,-0.05 L-0.24,-0.3 L0.24,-0.3 L0.16,-0.05 Z" role="button" tabindex="-1" aria-label="Camera" onpointerdown={(e) => down(e, { what: "cam", dx: 0, dz: 0 })} />
          <circle cy="-1.4" r="0.16" class="handle" role="slider" aria-label="Aim the camera" aria-valuenow={stage.camera.pan} tabindex="-1" onpointerdown={(e) => down(e, { what: "aim", dx: 0, dz: 0 })} />
        </g>
      </svg>

      <div class="adds">
        {#each KINDS as k (k.kind)}
          {@const I = ICONS[k.kind]}
          <button class="btn small" onclick={() => add(k.kind)}><I size={15} aria-hidden="true" /> {k.label}</button>
        {/each}
      </div>
      {#if unplaced.length}
        <div class="adds cast">
          <span class="small muted">In this scene:</span>
          {#each unplaced as name (name)}
            <button class="btn small ghost" onclick={() => add("person", name)}><Plus size={13} aria-hidden="true" /> {name}</button>
          {/each}
        </div>
      {/if}

      {#if sel}
        <section class="box">
          <div class="row">
            <input class="field" value={sel.label} maxlength="60" placeholder={sel.kind === "person" ? "Name (optional)" : "Label (optional)"}
              aria-label="Name" oninput={(e) => (sel.label = e.currentTarget.value)} />
            <button class="btn icon-only" onclick={() => remove(sel.id)} aria-label="Remove" title="Remove (Delete)"><Trash2 size={15} /></button>
          </div>
          {#if sel.kind === "person"}
            <span class="lbl">Pose</span>
            <Select label="Pose" value={sel.pose} options={POSES} onchange={(v) => (sel.pose = v as Thing["pose"])} />
            <label>Head turn <input type="range" min="-80" max="80" step="5" bind:value={sel.head} /></label>
            <label>Left arm <input type="range" min="-60" max="180" step="5" bind:value={sel.leftArm} /></label>
            <label>Right arm <input type="range" min="-60" max="180" step="5" bind:value={sel.rightArm} /></label>
          {/if}
          <label>Facing <input type="range" min="0" max="355" step="5" bind:value={sel.turn} /></label>
          <label>{sel.kind === "person" ? "Height" : "Size"} <input type="range" min="0.4" max="2.5" step="0.05" bind:value={sel.scale} /></label>
          <p class="small muted">Arrow keys move it, Q and E turn it.</p>
        </section>
      {/if}

      <section class="box">
        <h3><Camera size={15} aria-hidden="true" /> Camera</h3>
        <div class="two">
          <span class="lbl">Lens</span><span class="lbl">Aspect ratio</span>
          <Select label="Lens" value={String(stage.camera.lens)} options={LENSES.map((l) => ({ value: String(l), label: `${l}mm` }))}
            onchange={(v) => (stage.camera.lens = Number(v))} />
          <Select label="Aspect ratio" value={stage.camera.aspect} options={ASPECTS.map((a) => ({ value: a.value, label: a.label }))}
            onchange={(v) => (stage.camera.aspect = v)} />
        </div>
        <label>Height <span class="small muted">{stage.camera.height.toFixed(1)} m</span>
          <input type="range" min="0.1" max="8" step="0.05" bind:value={stage.camera.height} /></label>
        <label>Tilt <span class="small muted">{stage.camera.tilt}°</span>
          <input type="range" min="-90" max="60" step="1" bind:value={stage.camera.tilt} /></label>
        <label>Lean (Dutch) <span class="small muted">{stage.camera.roll}°</span>
          <input type="range" min="-30" max="30" step="1" bind:value={stage.camera.roll} /></label>
        <span class="lbl">Sky</span>
        <div class="skies" role="radiogroup" aria-label="Sky">
          {#each SKIES as k (k.value)}
            <button class="sky" class:on={stage.sky === k.value} role="radio" aria-checked={stage.sky === k.value} title={k.label}
              style:--top={k.top} style:--hz={k.horizon} onclick={() => (stage.sky = k.value)}>
              <i></i><span>{k.label}</span>
            </button>
          {/each}
        </div>
        <label class="check"><input type="checkbox" bind:checked={stage.names} /> Show names in the frame</label>
      </section>
    </aside>
  </div>
</Modal>

{#if asking}
  <DiscardChanges onkeep={() => (asking = false)} ondiscard={onclose} />
{/if}

<style>
  .blocking { display: grid; grid-template-columns: minmax(0, 1fr) clamp(19rem, 22vw, 24rem); gap: 1rem; height: calc(96vh - 10.5rem); min-height: 26rem; }
  .shot-col { display: grid; grid-template-rows: minmax(0, 1fr) auto; gap: 0.7rem; min-width: 0; min-height: 0; }
  .view { position: relative; display: grid; place-items: center; min-height: 0; background: #1d1d1f; border-radius: var(--radius-sm); overflow: hidden; }
  .frame { position: relative; }
  .view canvas { display: block; cursor: var(--cur-grab, grab); touch-action: none; }
  .view canvas.moving { cursor: var(--cur-grabbing, grabbing); }
  .nav-tip {
    position: absolute; left: 0.6rem; bottom: 0.6rem; padding: 0.2rem 0.6rem; border-radius: 999px; font-size: 0.75rem;
    background: rgb(0 0 0 / 0.45); color: #fff; pointer-events: auto; cursor: var(--cur-help, help); max-width: calc(100% - 1.2rem);
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .skies { display: flex; flex-wrap: wrap; gap: 0.3rem; }
  .sky { display: inline-flex; align-items: center; gap: 0.3rem; padding: 0.2rem 0.5rem 0.2rem 0.25rem; border: 1px solid var(--btn-edge); border-radius: 999px; background: var(--surface); color: var(--ink); font-size: 0.8rem; cursor: var(--cur-pointer, pointer); }
  .sky i { width: 1.1rem; height: 1.1rem; border-radius: 50%; background: linear-gradient(var(--top), var(--hz)); box-shadow: inset 0 0 0 1px rgb(0 0 0 / 0.15); }
  .sky.on { border-color: var(--accent); box-shadow: var(--focus); }
  .gl { padding: 2rem; color: #ddd; text-align: center; }
  .hint {
    position: absolute; left: 50%; top: 50%; transform: translate(-50%, -50%); margin: 0; padding: 0.6rem 1rem; border-radius: 999px;
    background: rgb(255 255 255 / 0.88); color: #333; font-size: 0.9rem; pointer-events: none; text-align: center;
  }
  .readout { display: flex; align-items: center; gap: 0.45rem; flex-wrap: wrap; }
  .chip { font-weight: 700; font-size: 0.85rem; padding: 0.2rem 0.65rem; border-radius: 999px; background: var(--surface-2); }
  .fill { display: flex; align-items: center; gap: 0.35rem; font-size: 0.85rem; margin-left: 0.4rem; }
  .grow { flex: 1; }
  .readout .btn { display: inline-flex; align-items: center; gap: 0.4rem; }
  .side { display: flex; flex-direction: column; gap: 0.7rem; overflow: auto; min-height: 0; padding-right: 0.2rem; }
  .plan-head { display: flex; align-items: baseline; gap: 0.5rem; flex-wrap: wrap; }
  .plan-head h3, .box h3 { margin: 0; font-size: 0.95rem; display: flex; align-items: center; gap: 0.35rem; }
  .zoom { margin-left: auto; display: inline-flex; gap: 0.25rem; }
  .plan { width: 100%; aspect-ratio: 1; flex: none; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius-sm); touch-action: none; user-select: none; }
  .wedge { fill: color-mix(in srgb, var(--accent) 12%, transparent); stroke: color-mix(in srgb, var(--accent) 45%, transparent); stroke-width: 0.03; }
  .thing { cursor: var(--cur-grab, grab); }
  .thing.on :is(rect, ellipse) { stroke: var(--accent); stroke-width: 0.07; }
  .arm { stroke: var(--accent); stroke-width: 0.04; stroke-dasharray: 0.1 0.08; }
  .handle { fill: var(--surface); stroke: var(--accent); stroke-width: 0.06; cursor: var(--cur-pointer, alias); }
  .cam rect, .cam path { fill: var(--ink); cursor: var(--cur-grab, grab); }
  .name { font: 700 0.36px system-ui, sans-serif; text-anchor: middle; fill: var(--ink); pointer-events: none; paint-order: stroke; stroke: var(--surface); stroke-width: 0.08; }
  .adds { display: flex; flex-wrap: wrap; gap: 0.35rem; align-items: center; }
  .adds .btn { display: inline-flex; align-items: center; gap: 0.3rem; }
  .box { display: grid; gap: 0.5rem; padding: 0.75rem; border: 1px solid var(--border); border-radius: var(--radius-sm); }
  .box label { display: grid; grid-template-columns: 6.5rem minmax(0, 1fr); align-items: center; gap: 0.4rem; font-size: 0.85rem; font-weight: 600; }
  .box label:has(.muted) { grid-template-columns: 6.5rem 3rem minmax(0, 1fr); }
  .box label.check { display: flex; font-weight: 500; }
  .row { display: flex; gap: 0.4rem; align-items: center; }
  .row .field { flex: 1; min-width: 0; }
  .lbl { font-size: 0.8rem; font-weight: 600; margin-bottom: -0.3rem; }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 0.4rem; }
  @media (max-width: 900px) {
    .blocking { grid-template-columns: 1fr; height: auto; }
    .view { height: 50vh; }
  }
</style>
