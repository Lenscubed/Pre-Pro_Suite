<script lang="ts">
  // One shared hover tip for column headings, fields (see fieldHelp.ts), and
  // every other element with a title, so no plain system tooltips show.
  // Appears after a short pause, so moving the mouse across a table stays calm.
  import { helpFor } from "$lib/fieldHelp";

  let tip = $state<{ text: string; x: number; y: number; up: boolean } | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let over: Element | null = null;

  /** Moves a title into data-tip, so the browser's own tooltip never shows. */
  function takeTitle(el: Element) {
    const title = el.getAttribute("title");
    if (title === null) return;
    el.removeAttribute("title");
    if (!title) return;
    el.setAttribute("data-tip", title);
    // A title was this button's only name: keep it for screen readers.
    if (!el.hasAttribute("aria-label") && !el.hasAttribute("aria-labelledby") && !(el.textContent ?? "").trim()) el.setAttribute("aria-label", title);
  }

  const textOf = (el: Element) => helpFor(el) || el.getAttribute("data-tip") || "";

  function target(e: Event): Element | null {
    const el = (e.target as Element | null)?.closest?.("th, [data-help], [title], [data-tip]");
    if (!el) return null;
    takeTitle(el);
    return textOf(el) ? el : null;
  }

  function enter(e: Event) {
    if (e instanceof MouseEvent) pointer = { x: e.clientX, y: e.clientY };
    const el = target(e);
    if (el === over) return;
    over = el;
    clearTimeout(timer);
    tip = null;
    if (!el) return;
    timer = setTimeout(() => {
      const r = el.getBoundingClientRect();
      const up = r.bottom + 90 > innerHeight;
      if (!el.isConnected) return;
      tip = { text: textOf(el), x: Math.min(Math.max(8, r.left), innerWidth - 288), y: up ? r.top - 6 : r.bottom + 6, up };
    }, 450);
  }

  let pointer = { x: -1, y: -1 };
  /** A scroll hides the tip only when the thing under the mouse changed. */
  function scrolled() {
    if (over && document.elementFromPoint(pointer.x, pointer.y)?.closest("th, [data-help], [data-tip]") === over) return;
    leave();
  }

  function leave() {
    over = null;
    clearTimeout(timer);
    tip = null;
  }
</script>

<svelte:window onmouseover={enter} onfocusin={enter} onscroll={scrolled} onkeydown={(e) => e.key === "Escape" && leave()} onmousedown={leave} />

{#if tip}
  <div class="tip" class:up={tip.up} role="tooltip" style:left="{Math.round(tip.x)}px" style:top={tip.up ? undefined : `${Math.round(tip.y)}px`} style:bottom={tip.up ? `${Math.round(innerHeight - tip.y)}px` : undefined}>{tip.text}</div>
{/if}

<style>
  .tip {
    position: fixed; z-index: 300; max-width: 17.5rem; padding: 0.45rem 0.65rem; border-radius: 8px; pointer-events: none;
    background: var(--ink); color: var(--surface); font-size: 0.8rem; font-weight: 500; line-height: 1.35;
    text-transform: none; letter-spacing: normal; box-shadow: var(--shadow); animation: in 0.12s ease-out;
  }
  /* Dark mode: a dark tip with a light edge, not a bright white box. */
  :global(:root[data-theme="dark"]) .tip { background: #0c0f13; color: var(--ink); box-shadow: 0 0 0 1px var(--border), var(--shadow-lift); }
  /* (Placed by its bottom edge, not moved up by its own height: whole pixels stay sharp.) */
  @keyframes in { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .tip { animation: none; } }
</style>
