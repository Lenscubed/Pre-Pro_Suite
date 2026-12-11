<script lang="ts">
  // Clash checks: a small button that appears only when something across
  // the paperwork doesn't add up (one actor in two places, a set with no
  // address). Reminders only; nothing is blocked.
  import { TriangleAlert, CircleAlert, Info } from "@lucide/svelte";
  import { api, errorText } from "$lib/api";
  import { remote } from "$lib/remote.svelte";
  import type { Clash } from "$lib/types";
  import Modal from "./Modal.svelte";

  let { day = null, version = null, onfix }: {
    /** Only this shoot day's checks, on a call sheet. */
    day?: string | null;
    /** Anything that changes with the schedule, to check again. */
    version?: unknown;
    /** Opens the page (and row) where a check gets fixed. */
    onfix?: (c: Clash) => void;
  } = $props();

  let all = $state<Clash[]>([]);
  let open = $state(false);
  let showHidden = $state(false);
  let error = $state("");

  $effect(() => {
    void version;
    void remote.settled;
    api.clashes().then((c) => (all = c), (e) => (error = errorText(e)));
  });

  const mine = $derived(day ? all.filter((c) => c.day === day) : all);
  const shown = $derived(mine.filter((c) => !c.ok));
  const hidden = $derived(mine.filter((c) => c.ok));
  const listed = $derived(showHidden ? mine : shown);
  const clashes = $derived(listed.filter((c) => c.severity === "clash"));
  const missing = $derived(listed.filter((c) => c.severity === "missing"));

  async function mark(c: Clash, ok: boolean) {
    try {
      all = await api.setClashOk(c.key, ok);
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  function fix(c: Clash) {
    open = false;
    onfix?.(c);
  }
  const where: Record<Clash["fix_in"], string> = {
    stripboard: "Stripboard",
    people: "Cast, Crew, and Locations",
    equipment: "Equipment",
  };
</script>

{#if shown.length}
  <button class="btn checks" class:bad={shown.some((c) => c.severity === "clash")} onclick={() => (open = true)}
    title="Things that don't add up across your paperwork">
    {#if clashes.length}<TriangleAlert size={16} aria-hidden="true" />{:else}<CircleAlert size={16} aria-hidden="true" />{/if}
    {shown.length} to check
  </button>
{/if}

{#if open}
  <Modal title="Things to Check" icon={TriangleAlert} onclose={() => (open = false)}>
    {#if error}<p class="small error" role="alert">{error}</p>{/if}
    {#if clashes.length}
      <h3>Clashes</h3>
      <ul>
        {#each clashes as c}
          <li class:ok={c.ok}><TriangleAlert size={15} aria-hidden="true" class="ico bad" /><span class="what">{c.message} {#if onfix}<button class="link small" onclick={() => fix(c)}>Fix in {where[c.fix_in]}</button>{:else}<span class="muted small">Fix in {where[c.fix_in]}.</span>{/if}</span>
            {#if c.ok}<button class="btn ghost small" onclick={() => mark(c, false)}>Show again</button>{:else}<button class="btn ghost small" onclick={() => mark(c, true)} title="Hide this one. It comes back if the problem changes.">Mark as OK</button>{/if}</li>
        {/each}
      </ul>
    {/if}
    {#if missing.length}
      <h3>Missing for call sheets</h3>
      <ul>
        {#each missing as c}
          <li class:ok={c.ok}><CircleAlert size={15} aria-hidden="true" class="ico" /><span class="what">{c.message} {#if onfix}<button class="link small" onclick={() => fix(c)}>Fix in {where[c.fix_in]}</button>{:else}<span class="muted small">Fix in {where[c.fix_in]}.</span>{/if}</span>
            {#if c.ok}<button class="btn ghost small" onclick={() => mark(c, false)}>Show again</button>{:else}<button class="btn ghost small" onclick={() => mark(c, true)} title="Hide this one. It comes back if the problem changes.">Mark as OK</button>{/if}</li>
        {/each}
      </ul>
    {/if}
    {#if !listed.length}<p class="small muted">Everything here is marked as OK.</p>{/if}
    {#if hidden.length}
      <button class="link small more" onclick={() => (showHidden = !showHidden)}>{showHidden ? "Hide the ones marked OK" : `Show hidden (${hidden.length})`}</button>
    {/if}
    <p class="small muted note"><Info size={13} aria-hidden="true" /> Reminders only. If you've already handled one (say, a split-screen shot), mark it as OK.</p>
  </Modal>
{/if}

<style>
  .checks { display: inline-flex; align-items: center; gap: 0.35rem; }
  .checks.bad { color: var(--danger); border-color: color-mix(in srgb, var(--danger) 40%, var(--border)); }
  h3 { font-size: 0.9rem; margin: 0.75rem 0 0.4rem; }
  ul { list-style: none; padding: 0; margin: 0; display: grid; gap: 0.45rem; }
  li { display: flex; gap: 0.5rem; align-items: flex-start; }
  li .what { flex: 1; }
  li.ok .what { opacity: 0.6; }
  li .btn.small { padding: 0.15rem 0.5rem; font-size: 0.78rem; white-space: nowrap; }
  .link { background: none; border: 0; padding: 0; font: inherit; color: var(--accent); text-decoration: underline; cursor: var(--cur-pointer, pointer); }
  .more { margin-top: 0.75rem; }
  li :global(.ico) { flex: none; margin-top: 0.2rem; color: var(--ink-3); }
  li :global(.ico.bad) { color: var(--danger); }
  .note { display: flex; gap: 0.35rem; align-items: center; margin-top: 1rem; }
  .error { color: var(--danger); }
</style>
