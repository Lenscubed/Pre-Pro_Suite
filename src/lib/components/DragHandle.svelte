<script lang="ts">
  // The grip at the start of a row that can be dragged into a new order.
  import { GripVertical } from "@lucide/svelte";
  import type { RowDrag } from "$lib/rowDrag.svelte";

  let { drag, index, label }: { drag: RowDrag; index: number; label: string } = $props();
</script>

<button class="grip" type="button" {...drag.handle(index)} aria-label="Move {label} (drag, or use the up and down arrow keys)" title="Drag to reorder">
  <GripVertical size={15} aria-hidden={true} />
</button>

<style>
  .grip { border: 0; background: none; color: var(--ink-3); cursor: var(--cur-grab, grab); padding: 0.2rem; border-radius: 4px; display: inline-flex; }
  .grip:hover, .grip:focus-visible { color: var(--ink); background: var(--surface-2); }
  .grip:active { cursor: var(--cur-grabbing, grabbing); }
</style>
