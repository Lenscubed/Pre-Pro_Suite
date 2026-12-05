<script lang="ts">
  // Draws words the way a breakdown marks them on the page.
  import type { CategoryStyle } from "$lib/types";
  import { patternFor, withAlpha } from "$lib/color";
  import { prefs } from "$lib/prefs.svelte";

  let { category, position, text }: { category: CategoryStyle; position: number; text: string } = $props();

  const pattern = $derived(prefs.patterns ? patternFor(position) : "none");
</script>

{#if category.marking === "highlight"}
  <span
    class="mark highlight"
    style:background-color={withAlpha(category.color, prefs.theme === "dark" ? 0.38 : 0.26)}
    style:background-image={pattern === "none" ? undefined : pattern}
    style:box-shadow="inset 0 -2px 0 {category.color}">{text}</span
  >
{:else if category.marking === "circle"}
  <span class="mark circle" style:border-color={category.color}>{text}</span>
{:else if category.marking === "box"}
  <span class="mark box" style:border-color={category.color}>{text}</span>
{:else if category.marking === "asterisk"}
  <span class="mark">{text}<span class="star" style:color={category.color} aria-hidden="true">*</span></span>
{:else}
  <span class="mark underline" style:text-decoration-color={category.color}>{text}</span>
{/if}

<style>
  .mark { padding: 0.05em 0.3em; border-radius: 4px; font-weight: 600; white-space: nowrap; }
  .circle { border: 2px solid; border-radius: 999px; padding: 0 0.45em; }
  .box { border: 2px solid; border-radius: 2px; padding: 0 0.35em; }
  .underline { text-decoration: underline 2.5px; text-underline-offset: 3px; }
  .star { font-weight: 800; margin-left: 0.1em; }
</style>
