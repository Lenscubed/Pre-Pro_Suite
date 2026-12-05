<script lang="ts">
  import { api, errorText } from "$lib/api";
  import { PAPERWORK, nextSteps } from "$lib/paperwork";
  import { prefs } from "$lib/prefs.svelte";
  import type { ProjectSummary } from "$lib/types";
  import Catalog from "./Catalog.svelte";
  import NextSteps from "./NextSteps.svelte";
  import PaperworkCard from "./PaperworkCard.svelte";
  import Palette from "./Palette.svelte";

  let { summary, onclose }: { summary: ProjectSummary; onclose: () => void } = $props();

  let current = $state<ProjectSummary | null>(null);
  const s = $derived(current ?? summary);
  let error = $state("");

  async function refresh() {
    try {
      current = await api.summary();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function close() {
    await api.closeProject();
    onclose();
  }

  const palette = $derived(s.categories.map((c) => c.category));
</script>

<div class="home">
  <header>
    <div>
      <p class="eyebrow">Production</p>
      <h1>{s.title}</h1>
      <p class="muted small path" title={s.path}>{s.path}</p>
    </div>
    <div class="tools">
      <label class="toggle small" title="Adds patterns to colors so categories don't rely on color alone">
        <input type="checkbox" bind:checked={prefs.patterns} /> Color patterns
      </label>
      <button class="btn" onclick={() => prefs.toggleTheme()} aria-label="Switch theme">
        {prefs.theme === "dark" ? "☀ Light" : "☾ Dark"}
      </button>
      <button class="btn ghost" onclick={close}>Close</button>
    </div>
  </header>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <div class="layout">
    <section class="papers" aria-label="Paperwork">
      {#each PAPERWORK as card (card.key)}
        <PaperworkCard {card} />
      {/each}
    </section>
    <aside>
      <NextSteps steps={nextSteps(s.element_total)} />
      <Palette categories={s.categories} />
    </aside>
  </div>

  <Catalog {palette} onchange={refresh} />
</div>

<style>
  .home { max-width: 1240px; margin: 0 auto; padding: 2rem 2rem 3rem; display: grid; gap: 1.5rem; }
  header { display: flex; justify-content: space-between; align-items: end; gap: 1rem; flex-wrap: wrap; }
  .eyebrow { text-transform: uppercase; letter-spacing: 0.08em; font-size: 0.75rem; font-weight: 700; color: var(--accent); }
  .path { max-width: 40rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tools { display: flex; gap: 0.5rem; align-items: center; }
  .toggle { display: flex; gap: 0.35rem; align-items: center; color: var(--ink-2); cursor: pointer; margin-right: 0.4rem; }
  .layout { display: grid; grid-template-columns: 1fr 21rem; gap: 1.5rem; align-items: start; }
  @media (max-width: 1000px) { .layout { grid-template-columns: 1fr; } }
  .papers { display: grid; grid-template-columns: repeat(auto-fill, minmax(13.5rem, 1fr)); gap: 1rem; }
  aside { display: grid; gap: 1rem; }
  .error { color: var(--danger); font-weight: 600; }
</style>
