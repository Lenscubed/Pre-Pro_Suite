<script lang="ts">
  // Pins on the page: every open pinned thread shows as a numbered pin at its
  // spot, on a page or inside a pop-up. Anything marked `data-pin-surface`
  // can take a pin: each page, and pop-ups such as the storyboard frame
  // editor. In pin mode, a click anywhere on a surface picks the spot for the
  // next chat message. The numbers match the ones in the chat panel.
  import { MapPin } from "@lucide/svelte";
  import { onDestroy, onMount } from "svelte";
  import { showThread, thread } from "$lib/comments.svelte";
  import { anchorFor, legacyPinKey, numberPins, parseSpot, resolveAnchor, spotIn, spotTarget } from "$lib/pins";
  import { personColor } from "$lib/personColor";
  import { presence } from "$lib/remote.svelte";
  import { prefs } from "$lib/prefs.svelte";
  import Avatar from "./Avatar.svelte";

  type Shown = { key: string; id: string; n: number; x: number; y: number; z: number; author: string; label: string };
  let pins = $state<Shown[]>([]);
  let draftAt = $state<{ x: number; y: number; z: number } | null>(null);

  /** Who's writing the next message, for the draft pin. */
  const me = $derived(presence.me || prefs.myName || "?");

  /** Pop-ups stack above the page: a pin sits just above its own layer. */
  function layer(el: Element): number {
    const modal = el.closest<HTMLElement>(".modal");
    return modal ? (Number(getComputedStyle(modal).zIndex) || 30) + 1 : 14;
  }

  function surfaces(): Map<string, HTMLElement> {
    const out = new Map<string, HTMLElement>();
    for (const el of document.querySelectorAll<HTMLElement>("[data-pin-surface]")) {
      const k = el.dataset.pinSurface;
      if (k && !out.has(k) && el.getClientRects().length) out.set(k, el);
    }
    return out;
  }

  /** Where a pin sits on screen now, or null when its surface isn't shown. */
  function placeOf(target: string, found: Map<string, HTMLElement>): { x: number; y: number; z: number } | null {
    const spot = parseSpot(target);
    if (spot) {
      const el = found.get(spot.surface);
      if (!el) return null;
      // On a page, follow the thing it was pinned to through reflows.
      const on = spot.anchor ? resolveAnchor(el, spot.anchor) : null;
      const box = on?.getClientRects().length ? on.getBoundingClientRect() : null;
      if (box && spot.anchor) return { x: box.left + spot.anchor.x * box.width, y: box.top + spot.anchor.y * box.height, z: layer(el) };
      const r = el.getBoundingClientRect();
      return { x: r.left + spot.x * r.width, y: r.top + spot.y * r.height, z: layer(el) };
    }
    const key = legacyPinKey(target);
    const el = key ? document.querySelector<HTMLElement>(`[data-pin="${CSS.escape(key)}"]`) : null;
    if (!el || !el.getClientRects().length) return null;
    const r = el.getBoundingClientRect();
    return { x: r.right - 8, y: r.top + 4, z: layer(el) };
  }

  function place() {
    const found = surfaces();
    const keys = [...found.keys()];
    if (keys.join("|") !== thread.surfaces.join("|")) thread.surfaces = keys;
    const where = new Map<string, { x: number; y: number; z: number } | null>();
    const at = (t: string) => {
      if (!where.has(t)) where.set(t, placeOf(t, found));
      return where.get(t)!;
    };
    const numbers = numberPins(thread.list, (t) => !!at(t));
    if (JSON.stringify(numbers) !== JSON.stringify(thread.numbers)) thread.numbers = numbers;
    const out: Shown[] = [];
    for (const c of thread.list) {
      const n = numbers[c.target];
      if (!n || c.parent || c.resolved || out.some((p) => p.key === c.target)) continue;
      const p = at(c.target)!;
      if (p.y < -20 || p.y > innerHeight + 20 || p.x < -20 || p.x > innerWidth + 20) continue;
      out.push({ key: c.target, id: c.id, n, ...p, author: c.author, label: c.place || "Pinned spot" });
    }
    pins = out;
    draftAt = thread.draft ? at(thread.draft.target) : null;
  }

  let frame = 0;
  const soon = () => {
    if (!frame) frame = requestAnimationFrame(() => ((frame = 0), place()));
  };

  function surfaceAt(target: EventTarget | null): HTMLElement | null {
    if (!(target instanceof Element) || target.closest(".pin-ui, .chat-panel")) return null;
    return target.closest<HTMLElement>("[data-pin-surface]");
  }

  // In pin mode the click is ours: nothing under it draws, drags, or opens.
  function down(e: PointerEvent) {
    if (!thread.pinning) return;
    if (e.target instanceof Element && e.target.closest(".pin-ui, .chat-panel")) return;
    e.preventDefault();
    e.stopPropagation();
    const el = surfaceAt(e.target);
    if (!el) return;
    const s = spotIn(el.getBoundingClientRect(), e.clientX, e.clientY);
    const surface = el.dataset.pinSurface!;
    // Pop-ups (frames, overheads) keep their shape; pages reflow, so a page
    // pin also remembers what it was put on.
    const anchor = surface.startsWith("page:") && e.target instanceof Element ? anchorFor(el, e.target, e.clientX, e.clientY) : undefined;
    thread.draft = {
      target: spotTarget({ surface, ...s, anchor }),
      label: el.dataset.pinLabel || "Pinned spot",
      link: el.dataset.pinLink ?? thread.link,
    };
    thread.pinning = false;
    thread.panel = true;
    soon();
  }
  function swallow(e: Event) {
    if (!thread.pinning) return;
    if (e.target instanceof Element && e.target.closest(".pin-ui, .chat-panel")) return;
    e.preventDefault();
    e.stopPropagation();
  }
  function key(e: KeyboardEvent) {
    if (thread.pinning && e.key === "Escape") {
      e.stopPropagation();
      thread.pinning = false;
    }
  }

  let timer: ReturnType<typeof setInterval> | undefined;
  onMount(() => {
    document.addEventListener("pointerdown", down, true);
    document.addEventListener("mousedown", swallow, true);
    document.addEventListener("click", swallow, true);
    document.addEventListener("keydown", key, true);
    addEventListener("scroll", soon, true);
    addEventListener("resize", soon);
    timer = setInterval(place, 500);
  });
  onDestroy(() => {
    document.removeEventListener("pointerdown", down, true);
    document.removeEventListener("mousedown", swallow, true);
    document.removeEventListener("click", swallow, true);
    document.removeEventListener("keydown", key, true);
    removeEventListener("scroll", soon, true);
    removeEventListener("resize", soon);
    clearInterval(timer);
    cancelAnimationFrame(frame);
    document.documentElement.classList.remove("pinning");
  });
  $effect(() => {
    void thread.list;
    void thread.draft;
    void thread.selected;
    soon();
  });
  $effect(() => {
    document.documentElement.classList.toggle("pinning", thread.pinning);
  });
</script>

{#each pins as p (p.key)}
  <button class="pin-ui pin" class:on={thread.selected === p.id} style:left="{Math.round(p.x)}px" style:top="{Math.round(p.y)}px" style:z-index={p.z}
    style:--c={personColor(p.author)} onclick={() => showThread(p.id)} aria-label="Pin {p.n} by {p.author}: open its messages ({p.label})" title="Pin {p.n} · {p.author}">
    <span class="face"><Avatar name={p.author} size={22} /></span>
    <span class="n">{p.n}</span>
  </button>
{/each}

{#if draftAt}
  <span class="pin-ui pin draft" style:left="{Math.round(draftAt.x)}px" style:top="{Math.round(draftAt.y)}px" style:z-index={draftAt.z} style:--c={personColor(me)} aria-hidden="true">
    <span class="face"><Avatar name={me} size={22} /></span>
  </span>
{/if}

{#if thread.pinning}
  <div class="pin-ui dock" role="status">
    <span class="hint"><MapPin size={15} aria-hidden="true" /> Click a spot to pin your message</span>
    <button class="btn small" onclick={() => (thread.pinning = false)}>Cancel</button>
  </div>
{/if}

<style>
  /* A teardrop whose point is the spot itself. */
  /* A teardrop in the writer's color, their picture inside, the pin's
     number (as in the chat panel) on a small badge. */
  .pin {
    position: fixed; width: 30px; height: 30px; margin: -30px 0 0 0; padding: 0; display: grid; place-items: center;
    border-radius: 50% 50% 50% 3px; border: 2px solid var(--surface); background: var(--c, var(--accent)); color: #fff;
    font: 800 0.62rem/1 var(--font-ui, inherit); box-shadow: 0 2px 6px rgb(0 0 0 / 0.28); cursor: var(--cur-pointer, pointer);
    transition: transform 0.12s ease;
  }
  .face { display: grid; place-items: center; border-radius: 50%; overflow: hidden; width: 22px; height: 22px; }
  .face :global(.avatar) { box-shadow: none !important; }
  .n {
    position: absolute; top: -7px; right: -8px; min-width: 15px; height: 15px; padding: 0 3px; box-sizing: border-box;
    display: grid; place-items: center; border-radius: 999px; background: var(--surface); color: var(--ink);
    border: 1.5px solid var(--c); font-size: 0.6rem;
  }
  .pin:hover { transform: scale(1.12); transform-origin: 0 100%; }
  .pin.on { box-shadow: 0 0 0 3px color-mix(in srgb, var(--c) 40%, transparent), 0 2px 6px rgb(0 0 0 / 0.28); transform: scale(1.12); transform-origin: 0 100%; }
  .pin:focus-visible { outline: none; box-shadow: var(--focus); }
  .pin.draft { pointer-events: none; animation: drop 0.2s ease-out; }
  @keyframes drop { from { translate: 0 -8px; opacity: 0; } }
  .dock {
    position: fixed; left: 0; right: 0; margin-inline: auto; width: fit-content; bottom: 1.2rem; z-index: 90; display: flex; align-items: center; gap: 0.6rem;
    padding: 0.4rem 0.4rem 0.4rem 0.9rem; border-radius: 999px; background: var(--accent); color: var(--accent-ink); box-shadow: var(--shadow-lift);
  }
  .hint { display: inline-flex; align-items: center; gap: 0.4rem; font-weight: 700; font-size: 0.9rem; white-space: nowrap; }
  :global(html.pinning [data-pin-surface]), :global(html.pinning [data-pin-surface] *) { cursor: crosshair !important; }
  @media (prefers-reduced-motion: reduce) { .pin, .pin.draft { transition: none; animation: none; } }
</style>
