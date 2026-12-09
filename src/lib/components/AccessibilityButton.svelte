<script lang="ts">
  // Accessibility settings, kept out of the way in one pop-up. For now: color
  // patterns, which add stripes or dots to the breakdown colors so people who
  // are color-blind can tell categories apart, and the size of everything.
  import { Accessibility, Minus, Plus } from "@lucide/svelte";
  import type { CategoryStyle } from "$lib/types";
  import { prefs } from "$lib/prefs.svelte";
  import Mark from "./Mark.svelte";
  import Modal from "./Modal.svelte";
  import { untrack } from "svelte";

  let { palette, bare = false, ondone }: {
    palette: CategoryStyle[];
    /** No button: opens right away (from Settings), calls ondone when closed. */
    bare?: boolean;
    ondone?: () => void;
  } = $props();
  let open = $state(untrack(() => bare));
  function close() {
    open = false;
    ondone?.();
  }
</script>

{#if !bare}
<button class="btn icon-only" class:on={prefs.patterns} onclick={() => (open = true)} title="Accessibility" aria-label="Accessibility settings">
  <Accessibility size={17} />
</button>
{/if}

{#if open}
  <Modal title="Accessibility" icon={Accessibility} onclose={close}>
    <label class="row">
      <input type="checkbox" bind:checked={prefs.patterns} />
      <span>
        <strong>Color patterns</strong>
        <span class="small muted">Adds stripes or dots to the breakdown colors, so categories can be told apart without relying on color.</span>
      </span>
    </label>
    <div class="preview" aria-hidden="true">
      {#each palette.slice(0, 6) as c, i (c.id)}<Mark category={c} position={i} text={c.label} />{/each}
    </div>
    <div class="row size">
      <span>
        <strong>Size</strong>
        <span class="small muted">Makes everything bigger or smaller. Ctrl and plus or minus work too; Ctrl+0 resets.</span>
      </span>
      <span class="stepper">
        <button class="btn small icon-only" onclick={() => { prefs.stepZoom(-1); prefs.apply(); }} aria-label="Smaller" title="Smaller"><Minus size={15} /></button>
        <button class="btn small ghost pct" onclick={() => { prefs.stepZoom(0); prefs.apply(); }} title="Back to 100%">{Math.round(prefs.zoom * 100)}%</button>
        <button class="btn small icon-only" onclick={() => { prefs.stepZoom(1); prefs.apply(); }} aria-label="Bigger" title="Bigger"><Plus size={15} /></button>
      </span>
    </div>
  </Modal>
{/if}

<style>
  .icon-only { padding: 0.45rem; }
  .icon-only.on { border-color: var(--accent); color: var(--accent); }
  .row { display: flex; gap: 0.6rem; align-items: start; cursor: var(--cur-pointer, pointer); }
  .row input { margin-top: 0.3rem; }
  .row > span { display: grid; gap: 0.15rem; }
  .size { margin-top: 1.1rem; cursor: var(--cur-default, default); justify-content: space-between; align-items: center; }
  .stepper { display: flex !important; align-items: center; gap: 0.3rem; flex: none; }
  .pct { min-width: 4.2rem; justify-content: center; }
  .preview { display: flex; flex-wrap: wrap; gap: 0.4rem; margin-top: 0.8rem; }
</style>
