<script lang="ts">
  import type { CategoryCount } from "$lib/types";
  import Mark from "./Mark.svelte";
  import { exampleFor } from "$lib/examples";

  let { categories }: { categories: CategoryCount[] } = $props();
</script>

<section class="card palette">
  <h2>Breakdown Colors</h2>
  <p class="muted small">How each kind of element is marked in the script. Point at one for an example.</p>
  <ul>
    {#each categories as { category, count }, i (category.id)}
      <li title={exampleFor(category.id) ? `e.g. ${exampleFor(category.id)}` : undefined}>
        <Mark {category} position={i} text={category.label} />
        <span class="count" class:zero={count === 0}>{count}</span>
      </li>
    {/each}
  </ul>
</section>

<style>
  .palette { padding: 1.2rem; display: grid; gap: 0.6rem; }
  ul { list-style: none; margin: 0.2rem 0 0; padding: 0; display: grid; gap: 0.35rem; }
  li { display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; font-size: 0.92rem; }
  .count { font-variant-numeric: tabular-nums; font-weight: 700; color: var(--ink-2); }
  .count.zero { color: var(--ink-3); font-weight: 500; }
</style>
