<script lang="ts" module>
  // Open pop-ups stack: each new one sits above the last, and Escape closes
  // only the top one.
  let stack: symbol[] = [];
  /** A list pop-up (Settings) whose rows open the next pop-up beside it, not on top. */
  let anchor: { id: symbol; panel: HTMLElement; close: () => void } | null = null;
</script>

<script lang="ts">
  // The app's one pop-up: an icon, a short title, and the content. Use it
  // instead of long scrolling sections.
  import { onDestroy, onMount, tick, type Component, type Snippet } from "svelte";
  import { X } from "@lucide/svelte";

  let {
    title,
    icon: Icon,
    onclose,
    wide = false,
    huge = false,
    brand = false,
    list = false,
    children,
  }: {
    title: string;
    icon?: Component<{ size?: number | string; "aria-hidden"?: boolean }>;
    onclose: () => void;
    wide?: boolean;
    /** For big views such as the team chart. */
    huge?: boolean;
    /** The app's own purple, not the page's color: for things about the whole production. */
    brand?: boolean;
    /** A list of choices: the pop-up a row opens sits to its right when there's room. */
    list?: boolean;
    children: Snippet;
  } = $props();

  const me = Symbol();
  let depth = $state(0);
  let panel = $state<HTMLDivElement>();
  const id = `modal-${Math.random().toString(36).slice(2)}`;

  // Opened from a list pop-up: sit beside it, the pair centered, if the window is wide enough.
  let beside = $state(false);
  let partner: HTMLElement | null = null;
  function placeBeside() {
    if (!partner || !panel) return;
    const gap = 16;
    partner.style.left = partner.style.right = partner.style.margin = "";
    const a = partner.getBoundingClientRect().width;
    const b = panel.getBoundingClientRect().width;
    const fits = a + gap + b <= innerWidth - 32;
    beside = fits;
    if (!fits) {
      panel.style.left = "";
      return;
    }
    const x = (innerWidth - (a + gap + b)) / 2;
    partner.style.left = `${x}px`;
    partner.style.right = "auto";
    partner.style.margin = "0";
    panel.style.left = `${x + a + gap}px`;
  }

  onMount(() => {
    const below = stack.at(-1);
    stack = [...stack, me];
    depth = stack.length;
    if (list && panel) anchor = { id: me, panel, close: () => onclose() };
    else if (anchor && below === anchor.id) {
      partner = anchor.panel;
      placeBeside();
      addEventListener("resize", placeBeside);
    }
    panel?.querySelector<HTMLElement>("input, select, textarea, button:not(.close)")?.focus();
  });
  onDestroy(() => {
    stack = stack.filter((s) => s !== me);
    if (anchor?.id === me) anchor = null;
    if (partner) {
      partner.style.left = partner.style.right = partner.style.margin = "";
      removeEventListener("resize", placeBeside);
    }
  });

  // Pop-ups live at the end of the page, so a card that moves on hover (and
  // so traps fixed positions inside it) never clips or shifts them.
  function portal(node: HTMLElement) {
    document.body.append(node);
    return { destroy: () => node.remove() };
  }

  // A click on the list beside this pop-up (Settings) closes this one and
  // goes on to what was clicked, so another row opens in one click.
  async function backdropClick(e: MouseEvent) {
    // What's under the click in the list, found before closing: the list
    // moves back to the middle once this pop-up is gone.
    let hit: HTMLElement | null | undefined = null;
    let onList = false;
    if (beside && partner) {
      const under = document.elementsFromPoint(e.clientX, e.clientY).find((el) => partner!.contains(el));
      onList = !!under;
      hit = under?.closest<HTMLElement>("button, label, input, a");
    }
    // Outside both (or outside a pop-up opened from Settings): close them all.
    const list = partner && !onList ? anchor?.close : undefined;
    onclose();
    list?.();
    if (!hit) return;
    await tick();
    if (hit.isConnected) hit.click();
  }

  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape" && stack.at(-1) === me) {
      e.stopPropagation();
      onclose();
    }
  }
</script>

<svelte:window onkeydown={onkey} />

<div class="backdrop" class:clear={beside} use:portal style:z-index={20 + depth * 2} onclick={backdropClick} aria-hidden="true"></div>
<div
  use:portal
  bind:this={panel}
  class="modal card"
  class:wide
  class:huge={huge}
  class:brand
  class:beside
  style:z-index={21 + depth * 2}
  role="dialog"
  aria-modal="true"
  aria-labelledby={id}
>
  <header>
    {#if Icon}<span class="icon" aria-hidden="true"><Icon size={18} aria-hidden={true} /></span>{/if}
    <h2 {id}>{title}</h2>
    <button class="btn ghost small close" onclick={onclose} aria-label="Close"><X size={16} aria-hidden={true} /></button>
  </header>
  <div class="body">{@render children()}</div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; background: rgb(0 0 0 / 0.28); }
  .backdrop.clear { background: transparent; }
  .modal.beside { right: auto; margin: 0; animation: slide-in 0.16s ease-out; }
  @keyframes slide-in { from { opacity: 0; translate: -12px 0; } }
  .modal {
    /* Centered with margins, not a half-width shift: a shift by half of an odd
       width lands between pixels, and some systems then blur the text. */
    position: fixed; top: clamp(1rem, 8vh, 5rem); left: 0; right: 0; margin-inline: auto;
    /* Sizes follow the window, within limits that keep lines easy to read. */
    width: min(calc(100vw - 2rem), clamp(28rem, 34vw, 34rem)); max-height: calc(100vh - 2 * clamp(1rem, 8vh, 5rem)); overflow: auto;
    padding: 1.1rem 1.25rem 1.25rem; display: grid; gap: 0.9rem;
  }
  .modal.wide { width: min(calc(100vw - 2rem), clamp(38rem, 50vw, 58rem)); }
  .modal.huge { top: 2vh; width: min(calc(100vw - 2rem), max(68rem, 94vw), 140rem); max-height: 96vh; }
  header { display: flex; align-items: center; gap: 0.6rem; }
  h2 { font-size: 1.05rem; margin: 0; flex: 1; }
  .icon {
    width: 2rem; height: 2rem; border-radius: 9px; display: grid; place-items: center; flex: none;
    background: color-mix(in srgb, var(--accent) 14%, transparent); color: var(--accent);
  }
  .close { padding: 0.3rem; display: grid; place-items: center; }
  .body { display: grid; gap: 0.75rem; }
</style>
