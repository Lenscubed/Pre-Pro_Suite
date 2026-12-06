<script lang="ts">
  // A small ring that fills as a scene's suggestions get reviewed, with a
  // check once every tag is accepted.
  import { Check } from "@lucide/svelte";

  let { done, total, label }: { done: number; total: number; label: string } = $props();
  const R = 7;
  const C = 2 * Math.PI * R;
  const full = $derived(total > 0 && done >= total);
</script>

<span class="ring" class:full role="img" aria-label={label} title={label}>
  {#if full}
    <Check size={11} strokeWidth={3} aria-hidden="true" />
  {:else}
    <svg viewBox="0 0 18 18" width="18" height="18" aria-hidden="true">
      <circle cx="9" cy="9" r={R} class="track" />
      <circle cx="9" cy="9" r={R} class="fill" stroke-dasharray={C} stroke-dashoffset={C * (1 - done / total)} />
    </svg>
  {/if}
</span>

<style>
  .ring { grid-column: 3; grid-row: 1 / span 3; align-self: center; width: 18px; height: 18px; display: grid; place-items: center; }
  circle { fill: none; stroke-width: 2.5; }
  .track { stroke: var(--border); }
  .fill { stroke: var(--accent); transform: rotate(-90deg); transform-origin: center; transition: stroke-dashoffset 0.3s ease; }
  .full { border-radius: 50%; background: var(--accent); color: var(--accent-ink); }
  @media (prefers-reduced-motion: reduce) { .fill { transition: none; } }
</style>
