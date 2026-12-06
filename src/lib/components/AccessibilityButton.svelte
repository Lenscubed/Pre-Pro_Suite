<script lang="ts">
  // Accessibility settings, kept out of the way in one pop-up. For now: color
  // patterns, which add stripes or dots to the breakdown colors so people who
  // are color-blind can tell categories apart.
  import { Accessibility } from "@lucide/svelte";
  import type { CategoryStyle } from "$lib/types";
  import { prefs } from "$lib/prefs.svelte";
  import Mark from "./Mark.svelte";
  import Modal from "./Modal.svelte";

  let { palette }: { palette: CategoryStyle[] } = $props();
  let open = $state(false);
</script>

<button class="btn icon-only" class:on={prefs.patterns} onclick={() => (open = true)} title="Accessibility" aria-label="Accessibility settings">
  <Accessibility size={17} />
</button>

{#if open}
  <Modal title="Accessibility" icon={Accessibility} onclose={() => (open = false)}>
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
  </Modal>
{/if}

<style>
  .icon-only { padding: 0.45rem; }
  .icon-only.on { border-color: var(--accent); color: var(--accent); }
  .row { display: flex; gap: 0.6rem; align-items: start; cursor: pointer; }
  .row input { margin-top: 0.3rem; }
  .row > span { display: grid; gap: 0.15rem; }
  .preview { display: flex; flex-wrap: wrap; gap: 0.4rem; margin-top: 0.8rem; }
</style>
