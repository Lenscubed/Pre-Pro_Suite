<script lang="ts" module>
  import { Grid3x3 } from "@lucide/svelte";
  import { prefs } from "$lib/prefs.svelte";
</script>

<script lang="ts">
  // Rule-of-thirds lines over a frame (storyboard sketch or 3D camera view):
  // two lines each way, splitting the picture into nine. A guide for where
  // to put eyes and horizons; it's never saved into the picture.
  let { button = false }: {
    /** Draw the on/off button instead of the lines. */
    button?: boolean;
  } = $props();
</script>

{#if button}
  <button class="btn icon-only" class:on={prefs.thirds} aria-pressed={prefs.thirds} onclick={() => { prefs.thirds = !prefs.thirds; prefs.apply(); }}
    title="Rule-of-thirds lines: two lines each way, a guide for where to put eyes and horizons. Not saved in the picture."
    aria-label="Rule-of-thirds lines"><Grid3x3 size={17} aria-hidden="true" /></button>
{:else if prefs.thirds}
  <div class="thirds" aria-hidden="true">
    <i style:left="33.333%" class="v"></i><i style:left="66.667%" class="v"></i>
    <i style:top="33.333%" class="h"></i><i style:top="66.667%" class="h"></i>
  </div>
{/if}

<style>
  .thirds { position: absolute; inset: 0; pointer-events: none; }
  i { position: absolute; background: rgb(255 255 255 / 0.75); box-shadow: 0 0 0 0.5px rgb(0 0 0 / 0.45); }
  .v { top: 0; bottom: 0; width: 1px; }
  .h { left: 0; right: 0; height: 1px; }
  .btn.on { border-color: var(--accent); box-shadow: var(--focus); }
</style>
