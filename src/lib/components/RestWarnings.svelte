<script lang="ts">
  // Rest and hours warnings (pro tool). Warnings only: the production sets
  // its own limits, because union rules and child labor laws vary.
  import { remote } from "$lib/remote.svelte";
  import { api, errorText } from "$lib/api";
  import { proOn } from "$lib/pro";
  import { proState } from "$lib/proState.svelte";
  import type { RestRules, ScheduleWarning } from "$lib/types";

  let { day = null, version = null, editable = false }: {
    /** Only this day's warnings, on a call sheet. */
    day?: string | null;
    /** Anything that changes when the schedule does, to reload. */
    version?: unknown;
    /** Show the limits so people can change them. */
    editable?: boolean;
  } = $props();

  const on = $derived(proOn(proState.pro, "rest_warnings"));
  let warnings = $state<ScheduleWarning[]>([]);
  let rules = $state<RestRules | null>(null);
  let error = $state("");
  let editing = $state(false);

  $effect(() => {
    void version;
    void remote.settled;
    if (!on) return;
    api.scheduleWarnings().then((w) => (warnings = w), (e) => (error = errorText(e)));
    if (editable) api.restRules().then((r) => (rules = r), () => {});
  });

  const shown = $derived(day ? warnings.filter((w) => w.day === day) : warnings);

  async function save(key: keyof RestRules, value: string) {
    if (!rules) return;
    const n = Number(value);
    try {
      rules = await api.setRestRules({ ...rules, [key]: n });
      warnings = await api.scheduleWarnings();
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }
</script>

{#if on && (shown.length || editable)}
  <section class="rest card" class:ok={!shown.length} aria-label="Rest and hours warnings">
    <header>
      <h3>{shown.length ? `${shown.length} rest and hours ${shown.length === 1 ? "warning" : "warnings"}` : "Rest and hours: no problems"}</h3>
      {#if editable && rules}
        <button class="btn ghost small" aria-expanded={editing} onclick={() => (editing = !editing)}>{editing ? "Done" : "Your limits"}</button>
      {/if}
    </header>
    {#if shown.length}
      <ul>
        {#each shown as w, i (i)}
          <li>{#if !day}<span class="day">{w.day_label}</span>{/if}<strong>{w.who}</strong> {w.text}</li>
        {/each}
      </ul>
    {:else if editable}
      <p class="small muted">Checks the call and wrap times on your call sheets against your limits. Mark minors on the cast list.</p>
    {/if}
    {#if editing && rules}
      <div class="limits">
        <p class="small muted">Use the numbers from your union agreement or local law. These warnings are a guide, not legal advice, and nothing is blocked.</p>
        <label>Crew rest between wrap and next call <input class="field" type="number" min="1" max="24" step="0.5" value={rules.crew_rest} onchange={(e) => save("crew_rest", e.currentTarget.value)} /> hours</label>
        <label>Cast rest between wrap and next call <input class="field" type="number" min="1" max="24" step="0.5" value={rules.cast_rest} onchange={(e) => save("cast_rest", e.currentTarget.value)} /> hours</label>
        <label>Most hours a minor works in a day <input class="field" type="number" min="1" max="24" step="0.5" value={rules.minor_hours} onchange={(e) => save("minor_hours", e.currentTarget.value)} /> hours</label>
      </div>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </section>
{/if}

<style>
  .rest { padding: 0.75rem 0.9rem; border-left: 4px solid #f5a524; display: grid; gap: 0.4rem; }
  .rest.ok { border-left-color: var(--good); }
  header { display: flex; justify-content: space-between; align-items: center; gap: 0.6rem; }
  h3 { margin: 0; font-size: 0.95rem; }
  ul { margin: 0; padding-left: 1.1rem; display: grid; gap: 0.25rem; font-size: 0.9rem; }
  .day { display: inline-block; font-size: 0.75rem; font-weight: 700; margin-right: 0.4rem; color: var(--ink-3); }
  .limits { display: grid; gap: 0.4rem; }
  .limits label { display: flex; gap: 0.5rem; align-items: center; font-size: 0.88rem; }
  .limits input { width: 5rem; }
  p { margin: 0; }
  .error { color: var(--danger); font-weight: 600; }
</style>
