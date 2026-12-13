<script lang="ts">
  // A simple sketch pad for storyboard frames: a 16:9 page, a few pens, an
  // eraser, undo, and clear. Works with a mouse, a finger or a stylus (pen
  // pressure makes lines thicker). Saves a PNG; nothing is drawn for you.
  import { Brush, Eraser, Undo2, Trash2, Check } from "@lucide/svelte";
  import { onMount } from "svelte";
  import Modal from "./Modal.svelte";
  import DiscardChanges from "./DiscardChanges.svelte";
  import Thirds from "./Thirds.svelte";

  let { title, start = null, pin = null, onsave, onclose }: {
    title: string;
    /** Lets chat pins sit on the picture: the pin surface's key and name. */
    pin?: { key: string; label: string } | null;
    /** A picture to keep drawing on (a data URL). */
    start?: string | null;
    /** Base64 PNG, without the data: prefix. */
    /** `stay`: Ctrl+S saved it and the pad stays open. */
    onsave: (png: string, stay?: boolean) => Promise<void> | void;
    onclose: () => void;
  } = $props();

  const W = 1280;
  const H = 720;
  const INKS = ["#1c1c1c", "#6f6f6f", "#d93636", "#1f6feb"];
  const SIZES = [3, 7, 16];

  let canvas = $state<HTMLCanvasElement>();
  let ink = $state(INKS[0]);
  let size = $state(SIZES[0]);
  let erasing = $state(false);
  let busy = $state(false);
  let history: ImageData[] = [];
  let canUndo = $state(false);
  type Pt = { x: number; y: number };
  // The last two points of the stroke: lines are drawn as curves through
  // the middles between points, so circles come out round, not cornered.
  let last: Pt | null = null;
  let prev: Pt | null = null;
  let changed = $state(false);
  let asking = $state(false);
  // Closing saves; "Discard changes" goes back to how it opened.
  function tryClose() {
    if (changed) void save();
    else onclose();
  }

  const ctx = () => canvas!.getContext("2d", { willReadFrequently: true })!;

  function blank() {
    const c = ctx();
    c.fillStyle = "#ffffff";
    c.fillRect(0, 0, W, H);
  }

  onMount(() => {
    blank();
    if (start) {
      const img = new Image();
      img.onload = () => {
        const c = ctx();
        const scale = Math.min(W / img.width, H / img.height);
        const w = img.width * scale;
        const h = img.height * scale;
        c.drawImage(img, (W - w) / 2, (H - h) / 2, w, h);
      };
      img.src = start;
    }
  });

  function point(e: PointerEvent) {
    const r = canvas!.getBoundingClientRect();
    return { x: ((e.clientX - r.left) / r.width) * W, y: ((e.clientY - r.top) / r.height) * H };
  }

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    canvas!.setPointerCapture(e.pointerId);
    history.push(ctx().getImageData(0, 0, W, H));
    if (history.length > 30) history.shift();
    canUndo = true;
    changed = true;
    last = point(e);
    prev = null;
    dot(e, last);
  }

  function move(e: PointerEvent) {
    if (!last) return;
    // Fill in the points the browser grouped together, for smooth lines.
    const events = e.getCoalescedEvents?.() ?? [e];
    for (const ev of events.length ? events : [e]) {
      const p = point(ev);
      if (Math.hypot(p.x - last.x, p.y - last.y) < 1.5) continue;
      stroke(ev, p);
      last = p;
    }
  }

  const mid = (a: Pt, b: Pt): Pt => ({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });

  function pen(e: PointerEvent) {
    const c = ctx();
    const pressure = e.pointerType === "pen" && e.pressure > 0 ? 0.4 + e.pressure : 1;
    c.lineCap = "round";
    c.lineJoin = "round";
    c.strokeStyle = erasing ? "#ffffff" : ink;
    c.fillStyle = c.strokeStyle;
    c.lineWidth = (erasing ? size * 3 : size) * pressure;
    return c;
  }

  function dot(e: PointerEvent, at: Pt) {
    const c = pen(e);
    c.beginPath();
    c.arc(at.x, at.y, c.lineWidth / 2, 0, Math.PI * 2);
    c.fill();
  }

  function stroke(e: PointerEvent, to: Pt) {
    const l = last!;
    if (Math.hypot(to.x - l.x, to.y - l.y) < 1.5) return;
    const c = pen(e);
    c.beginPath();
    // From the middle of the previous segment, bend through the last point
    // to the middle of this one.
    const from = prev ? mid(prev, l) : l;
    c.moveTo(from.x, from.y);
    const end = mid(l, to);
    c.quadraticCurveTo(l.x, l.y, end.x, end.y);
    c.stroke();
    prev = l;
  }

  function up(e: PointerEvent) {
    if (last && prev) {
      const c = pen(e);
      const m = mid(prev, last);
      c.beginPath();
      c.moveTo(m.x, m.y);
      c.lineTo(last.x, last.y);
      c.stroke();
    }
    last = null;
    prev = null;
  }

  function undo() {
    const prev = history.pop();
    if (prev) ctx().putImageData(prev, 0, 0);
    canUndo = history.length > 0;
    changed = true;
  }

  function clear() {
    history.push(ctx().getImageData(0, 0, W, H));
    canUndo = true;
    changed = true;
    blank();
  }

  async function save(stay = false) {
    busy = true;
    try {
      await onsave(canvas!.toDataURL("image/png").split(",")[1], stay);
      if (stay) changed = false;
    } finally {
      busy = false;
    }
  }

  function keydown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      void save(true);
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
      e.preventDefault();
      undo();
    }
  }
</script>

<svelte:window onkeydown={keydown} />

<Modal {title} icon={Brush} onclose={tryClose} huge>
  <div class="tools" role="toolbar" aria-label="Drawing tools">
    {#each INKS as c}
      <button class="swatch" class:on={!erasing && ink === c} style:--c={c} aria-label="Pen color {c}" onclick={() => { ink = c; erasing = false; }}></button>
    {/each}
    <span class="sep"></span>
    {#each SIZES as s, i}
      <button class="size" class:on={size === s} aria-label={["Thin", "Medium", "Thick"][i] + " line"} title={["Thin", "Medium", "Thick"][i]} onclick={() => (size = s)}>
        <span style:width="{s + 2}px" style:height="{s + 2}px"></span>
      </button>
    {/each}
    <span class="sep"></span>
    <button class="btn icon-only" class:on={erasing} onclick={() => (erasing = !erasing)} title="Eraser" aria-label="Eraser" aria-pressed={erasing}><Eraser size={17} /></button>
    <button class="btn icon-only" onclick={undo} disabled={!canUndo} title="Undo (Ctrl+Z)" aria-label="Undo"><Undo2 size={17} /></button>
    <button class="btn icon-only" onclick={clear} title="Start over" aria-label="Start over"><Trash2 size={17} /></button>
    <span class="sep"></span>
    <Thirds button />
    <span class="grow"></span>
    {#if changed}<button class="btn ghost" onclick={() => (asking = true)}>Discard changes</button>{/if}
    <button class="btn primary" onclick={tryClose} disabled={busy}><Check size={16} aria-hidden="true" /> Done</button>
  </div>
  <div class="frame" data-pin-surface={pin?.key} data-pin-label={pin?.label}>
  <canvas
    bind:this={canvas}
    width={W}
    height={H}
    class:erasing
    aria-label="Drawing area"
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
  ></canvas>
  <Thirds />
  </div>
  <p class="small muted">Stick figures are fine. Draw where the camera sees, not how it looks.</p>
</Modal>

{#if asking}
  <DiscardChanges onkeep={() => (asking = false)} ondiscard={onclose} />
{/if}

<style>
  .tools { display: flex; align-items: center; gap: 0.4rem; flex-wrap: wrap; margin-bottom: 0.6rem; }
  .swatch { width: 1.6rem; height: 1.6rem; border-radius: 50%; background: var(--c); border: 2px solid var(--surface); box-shadow: 0 0 0 1px var(--border); cursor: var(--cur-pointer, pointer); }
  .swatch.on { box-shadow: 0 0 0 2px var(--accent); }
  .size { width: 1.9rem; height: 1.9rem; display: grid; place-items: center; border: 1px solid var(--border); border-radius: 8px; background: var(--surface); cursor: var(--cur-pointer, pointer); }
  .size span { display: block; border-radius: 50%; background: var(--ink); }
  .size.on, .btn.on { border-color: var(--accent); box-shadow: var(--focus); }
  .sep { width: 1px; height: 1.4rem; background: var(--border); margin: 0 0.2rem; }
  .grow { flex: 1; }
  .btn.primary { display: inline-flex; align-items: center; gap: 0.3rem; }
  .frame { position: relative; width: min(100%, calc((96vh - 12rem) * 16 / 9)); margin: 0 auto; }
  canvas { width: 100%; aspect-ratio: 16 / 9; border: 1px solid var(--border); border-radius: var(--radius-sm); background: #fff; touch-action: none; cursor: var(--cur-crosshair, crosshair); display: block; }
  canvas.erasing { cursor: var(--cur-crosshair, cell); }
</style>
