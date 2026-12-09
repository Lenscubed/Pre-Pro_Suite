<script lang="ts" module>
  import type { Component } from "svelte";

  export type MenuItem = {
    label: string;
    title?: string;
    icon?: Component<{ size?: number }>;
    run: () => void;
  };
</script>

<script lang="ts">
  import { onScreen } from "$lib/onScreen";
  // The small arrow beside a main button (Save PDF, Print) that opens a menu
  // of the other ways to save the same thing, such as a spreadsheet.
  import { ChevronDown } from "@lucide/svelte";

  let { items, primary = false, label = "More ways to save" }: { items: MenuItem[]; primary?: boolean; label?: string } = $props();
  let open = $state(false);
  let root: HTMLElement | undefined = $state();

  function outside(e: MouseEvent) {
    if (open && root && !root.contains(e.target as Node)) open = false;
  }
  function key(e: KeyboardEvent) {
    if (open && e.key === "Escape") open = false;
  }
</script>

<svelte:window onclick={outside} onkeydown={key} />

<span class="split" bind:this={root}>
  <button class="btn arrow" class:primary onclick={() => (open = !open)} aria-haspopup="menu" aria-expanded={open} aria-label={label} title={label}>
    <ChevronDown size={15} aria-hidden="true" />
  </button>
  {#if open}
    <div class="menu" role="menu" use:onScreen>
      {#each items as it (it.label)}
        <button role="menuitem" title={it.title} onclick={() => { open = false; it.run(); }}>
          {#if it.icon}{@const I = it.icon}<I size={15} />{/if}
          <span>{it.label}</span>
        </button>
      {/each}
    </div>
  {/if}
</span>

<style>
  .split { position: relative; display: inline-flex; margin-left: -0.45rem; }
  .arrow { padding-inline: 0.45rem; border-top-left-radius: 0; border-bottom-left-radius: 0; border-left-color: rgb(255 255 255 / 0.35); }
  .menu {
    position: absolute; right: 0; top: calc(100% + 0.3rem); z-index: 200; min-width: 15rem;
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius-sm);
    box-shadow: var(--shadow-lift); padding: 0.3rem; display: grid;
  }
  .menu button {
    display: flex; align-items: center; gap: 0.5rem; text-align: left; font: inherit; color: var(--ink);
    background: none; border: 0; border-radius: 6px; padding: 0.45rem 0.6rem; cursor: var(--cur-pointer, pointer); white-space: nowrap;
  }
  .menu button:hover, .menu button:focus-visible { background: var(--surface-2); }
</style>
