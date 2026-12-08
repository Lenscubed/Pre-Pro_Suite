<script lang="ts">
  // One side of the two-pane view: its own back button label and section
  // color, and it becomes the active pane when clicked or focused.
  import { setContext, type Snippet } from "svelte";

  let { backLabel, active, split, style, onactivate, onhome, children }: {
    backLabel: string;
    /** Straight to Home, for pages reached through a link. */
    onhome: () => void;
    active: boolean;
    split: boolean;
    style: string;
    onactivate: () => void;
    children: Snippet;
  } = $props();

  setContext("back", {
    get label() {
      return backLabel;
    },
    home: () => onhome(),
  });
</script>

<section class="pane" class:active class:split {style} onpointerdowncapture={onactivate} onfocusincapture={onactivate}>
  {@render children()}
</section>

<style>
  .pane { min-width: 0; }
  .pane.split { --pane-h: calc(100vh - 2.4rem); height: var(--pane-h); overflow: auto; position: relative; }
  .pane.split:not(.active) :global(.bar) { opacity: 0.75; }
</style>
