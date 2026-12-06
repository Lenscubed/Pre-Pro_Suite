<script lang="ts">
  // One shared hover tip for column headings and fields (see fieldHelp.ts).
  // Appears after a short pause, so moving the mouse across a table stays calm.
  import { helpFor } from "$lib/fieldHelp";

  let tip = $state<{ text: string; x: number; y: number; up: boolean } | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let over: Element | null = null;

  function target(e: Event): Element | null {
    const el = (e.target as Element | null)?.closest?.("th, [data-help]");
    return el && helpFor(el) ? el : null;
  }

  function enter(e: Event) {
    const el = target(e);
    if (el === over) return;
    over = el;
    clearTimeout(timer);
    tip = null;
    if (!el) return;
    // The app's tip replaces the browser's plain one.
    if (el.hasAttribute("title") && !el.hasAttribute("data-help")) {
      el.setAttribute("data-help", el.getAttribute("title")!);
      el.removeAttribute("title");
    }
    timer = setTimeout(() => {
      const r = el.getBoundingClientRect();
      const up = r.bottom + 90 > innerHeight;
      tip = { text: helpFor(el), x: Math.min(Math.max(8, r.left), innerWidth - 288), y: up ? r.top - 6 : r.bottom + 6, up };
    }, 450);
  }

  function leave() {
    over = null;
    clearTimeout(timer);
    tip = null;
  }
</script>

<svelte:window onmouseover={enter} onfocusin={enter} onscroll={leave} onkeydown={(e) => e.key === "Escape" && leave()} onmousedown={leave} />

{#if tip}
  <div class="tip" class:up={tip.up} role="tooltip" style:left="{tip.x}px" style:top="{tip.y}px">{tip.text}</div>
{/if}

<style>
  .tip {
    position: fixed; z-index: 300; max-width: 17.5rem; padding: 0.45rem 0.65rem; border-radius: 8px; pointer-events: none;
    background: var(--ink); color: var(--surface); font-size: 0.8rem; font-weight: 500; line-height: 1.35;
    text-transform: none; letter-spacing: normal; box-shadow: var(--shadow); animation: in 0.12s ease-out;
  }
  .tip.up { transform: translateY(-100%); }
  @keyframes in { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .tip { animation: none; } }
</style>
