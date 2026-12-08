<script lang="ts" module>
  // Open pop-ups stack: each new one sits above the last, and Escape closes
  // only the top one.
  let stack: symbol[] = [];
</script>

<script lang="ts">
  // The app's one pop-up: an icon, a short title, and the content. Use it
  // instead of long scrolling sections.
  import { onDestroy, onMount, type Component, type Snippet } from "svelte";
  import { X } from "@lucide/svelte";

  let {
    title,
    icon: Icon,
    onclose,
    wide = false,
    huge = false,
    brand = false,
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
    children: Snippet;
  } = $props();

  const me = Symbol();
  let depth = $state(0);
  let panel = $state<HTMLDivElement>();
  const id = `modal-${Math.random().toString(36).slice(2)}`;

  onMount(() => {
    stack = [...stack, me];
    depth = stack.length;
    panel?.querySelector<HTMLElement>("input, select, textarea, button:not(.close)")?.focus();
  });
  onDestroy(() => {
    stack = stack.filter((s) => s !== me);
  });

  // Pop-ups live at the end of the page, so a card that moves on hover (and
  // so traps fixed positions inside it) never clips or shifts them.
  function portal(node: HTMLElement) {
    document.body.append(node);
    return { destroy: () => node.remove() };
  }

  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape" && stack.at(-1) === me) {
      e.stopPropagation();
      onclose();
    }
  }
</script>

<svelte:window onkeydown={onkey} />

<div class="backdrop" use:portal style:z-index={20 + depth * 2} onclick={onclose} aria-hidden="true"></div>
<div
  use:portal
  bind:this={panel}
  class="modal card"
  class:wide
  class:huge={huge}
  class:brand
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
  .modal {
    position: fixed; top: 8vh; left: 50%; transform: translateX(-50%);
    width: min(30rem, calc(100vw - 2rem)); max-height: 84vh; overflow: auto;
    padding: 1.1rem 1.25rem 1.25rem; display: grid; gap: 0.9rem;
  }
  .modal.wide { width: min(40rem, calc(100vw - 2rem)); }
  .modal.huge { width: min(68rem, calc(100vw - 2rem)); }
  header { display: flex; align-items: center; gap: 0.6rem; }
  h2 { font-size: 1.05rem; margin: 0; flex: 1; }
  .icon {
    width: 2rem; height: 2rem; border-radius: 9px; display: grid; place-items: center; flex: none;
    background: color-mix(in srgb, var(--accent) 14%, transparent); color: var(--accent);
  }
  .close { padding: 0.3rem; display: grid; place-items: center; }
  .body { display: grid; gap: 0.75rem; }
</style>
