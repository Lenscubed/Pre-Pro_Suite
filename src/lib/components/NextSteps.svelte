<script lang="ts">
  import type { NextStep } from "$lib/paperwork";

  let { steps }: { steps: NextStep[] } = $props();
  const done = $derived(steps.filter((s) => s.done).length);
</script>

<section class="card next">
  <div class="head">
    <h2>What's next?</h2>
    <span class="muted small">{done} of {steps.length}</span>
  </div>
  <div class="meter"><span style:width="{(done / steps.length) * 100}%"></span></div>
  <ol>
    {#each steps as s}
      <li class:done={s.done}>
        <span class="tick" aria-hidden="true">{s.done ? "✓" : ""}</span>
        <div>
          <strong>{s.title}</strong>
          {#if !s.done}<p class="muted small">{s.detail}</p>{/if}
        </div>
        <span class="sr-only">{s.done ? "done" : "not done yet"}</span>
      </li>
    {/each}
  </ol>
</section>

<style>
  .next { padding: var(--pad-card); display: grid; gap: 0.7rem; }
  .head { display: flex; justify-content: space-between; align-items: baseline; }
  .meter { height: 8px; border-radius: 999px; background: var(--surface-2); overflow: hidden; }
  .meter span {
    display: block; height: 100%; border-radius: inherit;
    background: linear-gradient(90deg, #e5484d, #f76b15, #ffc53d, #46a758, #0090ff, #8e4ec6);
    transition: width 0.4s ease;
  }
  ol { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.6rem; }
  li { display: grid; grid-template-columns: 1.6rem 1fr; gap: 0.5rem; align-items: start; }
  .tick {
    width: 1.4rem; height: 1.4rem; border-radius: 50%; border: 2px solid var(--border);
    display: grid; place-items: center; font-size: 0.8rem; font-weight: 800; margin-top: 0.1rem;
  }
  .done .tick { background: var(--good); border-color: var(--good); color: white; }
  .done strong { color: var(--ink-2); }
</style>
