<script lang="ts">
  // Pinned comments: in pin mode, click a strip, a shot, a storyboard frame,
  // an equipment row, or a part of a call sheet to start a comment thread on
  // that spot. Spots that can take a pin carry `data-pin` (a stable key) and
  // `data-pin-label` (words for the thread title). Pins with open comments
  // show a small badge on their spot.
  import { MapPin } from "@lucide/svelte";
  import { onDestroy, onMount } from "svelte";
  import { openThread, thread } from "$lib/comments.svelte";

  let hover = $state<DOMRect | null>(null);
  let badges = $state<Array<{ key: string; label: string; n: number; x: number; y: number }>>([]);

  function spotAt(target: EventTarget | null): HTMLElement | null {
    return target instanceof Element ? (target.closest("[data-pin]") as HTMLElement | null) : null;
  }

  function move(e: MouseEvent) {
    if (!thread.pinning) return;
    hover = spotAt(e.target)?.getBoundingClientRect() ?? null;
  }

  function click(e: MouseEvent) {
    if (!thread.pinning) return;
    if (e.target instanceof Element && e.target.closest(".pin-ui")) return;
    const spot = spotAt(e.target);
    e.preventDefault();
    e.stopPropagation();
    if (!spot) return;
    thread.pinning = false;
    hover = null;
    openThread(`pin:${spot.dataset.pin}`, spot.dataset.pinLabel || "Pinned spot");
  }

  function key(e: KeyboardEvent) {
    if (thread.pinning && e.key === "Escape") {
      e.stopPropagation();
      thread.pinning = false;
      hover = null;
    }
  }

  /** Puts a badge on every spot on screen that has open pinned comments. */
  function place() {
    const out: typeof badges = [];
    for (const [target, n] of Object.entries(thread.counts)) {
      if (!target.startsWith("pin:") || !n) continue;
      const k = target.slice(4);
      const el = document.querySelector<HTMLElement>(`[data-pin="${CSS.escape(k)}"]`);
      if (!el) continue;
      const r = el.getBoundingClientRect();
      if (!r.width || r.bottom < 0 || r.top > innerHeight) continue;
      out.push({ key: target, label: el.dataset.pinLabel || "Pinned spot", n, x: r.right, y: r.top });
    }
    badges = out;
  }

  let timer: ReturnType<typeof setInterval> | undefined;
  onMount(() => {
    document.addEventListener("mousemove", move, true);
    document.addEventListener("click", click, true);
    document.addEventListener("keydown", key, true);
    addEventListener("scroll", place, true);
    addEventListener("resize", place);
    timer = setInterval(place, 600);
  });
  onDestroy(() => {
    document.removeEventListener("mousemove", move, true);
    document.removeEventListener("click", click, true);
    document.removeEventListener("keydown", key, true);
    removeEventListener("scroll", place, true);
    removeEventListener("resize", place);
    clearInterval(timer);
  });
  $effect(() => {
    void thread.counts;
    place();
  });
</script>

{#each badges as b (b.key)}
  <button class="pin-ui badge" style:left="{b.x - 10}px" style:top="{b.y - 10}px" onclick={() => openThread(b.key, b.label)}
    aria-label="{b.n} open {b.n === 1 ? 'comment' : 'comments'} on {b.label}" title="Open pinned comments">
    <MapPin size={12} aria-hidden="true" />{b.n}
  </button>
{/each}

{#if thread.pinning && hover}
  <div class="spot" style:left="{hover.left - 3}px" style:top="{hover.top - 3}px" style:width="{hover.width + 6}px" style:height="{hover.height + 6}px"></div>
{/if}

{#if thread.pinning}
  <div class="pin-ui dock">
    <span class="hint card small">Click a strip, shot, frame, or call sheet part to pin a comment.</span>
    <button class="btn small" onclick={() => { thread.pinning = false; hover = null; }}>Stop</button>
  </div>
{/if}

<style>
  .dock { position: fixed; left: 1rem; bottom: 4.2rem; z-index: 14; display: flex; align-items: center; gap: 0.5rem; }
  .hint { padding: 0.45rem 0.7rem; box-shadow: var(--shadow-lift); }
  .spot {
    position: fixed; z-index: 13; pointer-events: none; border: 2px dashed var(--accent); border-radius: 6px;
    background: color-mix(in srgb, var(--accent) 8%, transparent);
  }
  .badge {
    position: fixed; z-index: 13; display: inline-flex; align-items: center; gap: 0.15rem; cursor: var(--cur-pointer, pointer);
    padding: 0.1rem 0.4rem 0.1rem 0.3rem; border-radius: 999px; border: 2px solid var(--surface);
    background: var(--accent); color: var(--accent-ink); font: 700 0.72rem/1.3 inherit; box-shadow: var(--shadow-lift);
  }
</style>
