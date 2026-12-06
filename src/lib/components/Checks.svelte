<script lang="ts">
  // Clash checks: a small button that appears only when something across
  // the paperwork doesn't add up (one actor in two places, a set with no
  // address). Reminders only; nothing is blocked.
  import { TriangleAlert, CircleAlert, Info } from "@lucide/svelte";
  import { api, errorText } from "$lib/api";
  import { remote } from "$lib/remote.svelte";
  import type { Clash } from "$lib/types";
  import Modal from "./Modal.svelte";

  let { day = null, version = null }: {
    /** Only this shoot day's checks, on a call sheet. */
    day?: string | null;
    /** Anything that changes with the schedule, to check again. */
    version?: unknown;
  } = $props();

  let all = $state<Clash[]>([]);
  let open = $state(false);
  let error = $state("");

  $effect(() => {
    void version;
    void remote.settled;
    api.clashes().then((c) => (all = c), (e) => (error = errorText(e)));
  });

  const shown = $derived(day ? all.filter((c) => c.day === day) : all);
  const clashes = $derived(shown.filter((c) => c.severity === "clash"));
  const missing = $derived(shown.filter((c) => c.severity === "missing"));
  const where: Record<Clash["fix_in"], string> = {
    stripboard: "Stripboard",
    people: "Cast, crew, and locations",
    equipment: "Equipment",
  };
</script>

{#if shown.length}
  <button class="btn checks" class:bad={clashes.length} onclick={() => (open = true)}
    title="Things that don't add up across your paperwork">
    {#if clashes.length}<TriangleAlert size={16} aria-hidden="true" />{:else}<CircleAlert size={16} aria-hidden="true" />{/if}
    {shown.length} to check
  </button>
{/if}

{#if open}
  <Modal title="Things to check" icon={TriangleAlert} onclose={() => (open = false)}>
    {#if error}<p class="small error" role="alert">{error}</p>{/if}
    {#if clashes.length}
      <h3>Clashes</h3>
      <ul>
        {#each clashes as c}
          <li><TriangleAlert size={15} aria-hidden="true" class="ico bad" /><span>{c.message} <span class="muted small">Fix in {where[c.fix_in]}.</span></span></li>
        {/each}
      </ul>
    {/if}
    {#if missing.length}
      <h3>Missing for call sheets</h3>
      <ul>
        {#each missing as c}
          <li><CircleAlert size={15} aria-hidden="true" class="ico" /><span>{c.message} <span class="muted small">Fix in {where[c.fix_in]}.</span></span></li>
        {/each}
      </ul>
    {/if}
    <p class="small muted note"><Info size={13} aria-hidden="true" /> Reminders only. If you've already handled one (say, a split-screen shot), you can ignore it.</p>
  </Modal>
{/if}

<style>
  .checks { display: inline-flex; align-items: center; gap: 0.35rem; }
  .checks.bad { color: var(--danger); border-color: color-mix(in srgb, var(--danger) 40%, var(--border)); }
  h3 { font-size: 0.9rem; margin: 0.75rem 0 0.4rem; }
  ul { list-style: none; padding: 0; margin: 0; display: grid; gap: 0.45rem; }
  li { display: flex; gap: 0.5rem; align-items: flex-start; }
  li :global(.ico) { flex: none; margin-top: 0.2rem; color: var(--ink-3); }
  li :global(.ico.bad) { color: var(--danger); }
  .note { display: flex; gap: 0.35rem; align-items: center; margin-top: 1rem; }
  .error { color: var(--danger); }
</style>
