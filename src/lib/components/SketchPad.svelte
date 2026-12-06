<script lang="ts">
  // A simple sketch pad for storyboard frames: a 16:9 page, a few pens, an
  // eraser, undo, and clear. Works with a mouse, a finger or a stylus (pen
  // pressure makes lines thicker). Saves a PNG; nothing is drawn for you.
  import { Brush, Eraser, Undo2, Trash2, Check } from "@lucide/svelte";
  import { onMount } from "svelte";
  import Modal from "./Modal.svelte";

  let { title, start = null, onsave, onclose }: {
    title: string;
    /** A picture to keep drawing on (a data URL). */
    start?: string | null;
    /** Base64 PNG, without the data: prefix. */
    onsave: (png: string) => Promise<void> | void;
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
  let last: { x: number; y: number } | null = null;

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
    last = point(e);
    stroke(e, last);
  }

  function move(e: PointerEvent) {
    if (!last) return;
    // Fill in the points the browser grouped together, for smooth lines.
    const events = e.getCoalescedEvents?.() ?? [e];
    for (const ev of events.length ? events : [e]) {
      const p = point(ev);
      stroke(ev, p);
      last = p;
    }
  }

  function stroke(e: PointerEvent, to: { x: number; y: number }) {
    const c = ctx();
    const pressure = e.pointerType === "pen" && e.pressure > 0 ? 0.4 + e.pressure : 1;
    c.lineCap = "round";
    c.lineJoin = "round";
    c.strokeStyle = erasing ? "#ffffff" : ink;
    c.lineWidth = (erasing ? size * 3 : size) * pressure;
    c.beginPath();
    c.moveTo(last!.x, last!.y);
    c.lineTo(to.x, to.y);
    c.stroke();
  }

  function up() {
    last = null;
  }

  function undo() {
    const prev = history.pop();
    if (prev) ctx().putImageData(prev, 0, 0);
    canUndo = history.length > 0;
  }

  function clear() {
    history.push(ctx().getImageData(0, 0, W, H));
    canUndo = true;
    blank();
  }

  async function save() {
    busy = true;
    try {
      await onsave(canvas!.toDataURL("image/png").split(",")[1]);
    } finally {
      busy = false;
    }
  }

  function keydown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
      e.preventDefault();
      undo();
    }
  }
</script>

<svelte:window onkeydown={keydown} />

<Modal {title} icon={Brush} {onclose} wide>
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
    <span class="grow"></span>
    <button class="btn primary" onclick={save} disabled={busy}><Check size={16} aria-hidden="true" /> Save frame</button>
  </div>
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
  <p class="small muted">Stick figures are fine. Draw where the camera sees, not how it looks.</p>
</Modal>

<style>
  .tools { display: flex; align-items: center; gap: 0.4rem; flex-wrap: wrap; margin-bottom: 0.6rem; }
  .swatch { width: 1.6rem; height: 1.6rem; border-radius: 50%; background: var(--c); border: 2px solid var(--surface); box-shadow: 0 0 0 1px var(--border); cursor: pointer; }
  .swatch.on { box-shadow: 0 0 0 2px var(--accent); }
  .size { width: 1.9rem; height: 1.9rem; display: grid; place-items: center; border: 1px solid var(--border); border-radius: 8px; background: var(--surface); cursor: pointer; }
  .size span { display: block; border-radius: 50%; background: var(--ink); }
  .size.on, .btn.on { border-color: var(--accent); box-shadow: var(--focus); }
  .sep { width: 1px; height: 1.4rem; background: var(--border); margin: 0 0.2rem; }
  .grow { flex: 1; }
  .btn.primary { display: inline-flex; align-items: center; gap: 0.3rem; }
  canvas { width: 100%; aspect-ratio: 16 / 9; border: 1px solid var(--border); border-radius: var(--radius-sm); background: #fff; touch-action: none; cursor: crosshair; display: block; }
  canvas.erasing { cursor: cell; }
</style>
