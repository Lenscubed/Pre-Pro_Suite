<script lang="ts">
  // Asked once when a production is made: what kind it is. The answer only
  // decides what Production Home shows to begin with; Settings changes it.
  import { Clapperboard, Film, GraduationCap } from "@lucide/svelte";
  import { api, errorText } from "$lib/api";
  import { PRODUCTION_TYPES, presetFor, type ProductionKind } from "$lib/productionTypes";
  import type { ProTools, ProjectSummary } from "$lib/types";
  import Modal from "./Modal.svelte";

  let { onchange, onclose, current }: {
    onchange: (s: ProjectSummary) => void;
    /** Changing it later, from Settings: marks the pick and keeps TV episodes. */
    current?: ProTools;
    onclose: () => void;
  } = $props();

  const ICONS = { student_short: GraduationCap, indie_feature: Film, union_shoot: Clapperboard };
  let busy = $state(false);
  let error = $state("");

  async function pick(kind: ProductionKind) {
    busy = true;
    try {
      const next = presetFor(kind);
      // TV episodes is about the script's shape, not the kind of shoot.
      if (current?.features.includes("tv_episodes")) {
        next.features = [...next.features, "tv_episodes"];
        next.enabled = true;
      }
      onchange(await api.setProTools(next));
      onclose();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<Modal title="What Are You Making?" icon={Clapperboard} {onclose} wide>
  {#if current}
    <p class="muted lead">Changing it resets which paperwork shows and which advanced tools are on. Nothing you made is deleted.</p>
  {:else}
    <p class="muted lead">This sets which paperwork you see to start. You can change it any time in Settings.</p>
  {/if}
  <div class="types">
    {#each PRODUCTION_TYPES as t (t.kind)}
      {@const I = ICONS[t.kind]}
      <button class="type" class:on={current?.kind === t.kind} aria-pressed={current ? current.kind === t.kind : undefined} disabled={busy} onclick={() => pick(t.kind)}>
        <span class="icon" aria-hidden="true"><I size={22} /></span>
        <strong>{t.title}</strong>
        <span class="small muted">{t.explains}</span>
      </button>
    {/each}
  </div>
  {#if error}<p class="error small" role="alert">{error}</p>{/if}
</Modal>

<style>
  .lead { margin: 0 0 0.9rem; }
  .types { display: grid; grid-template-columns: repeat(auto-fit, minmax(10.5rem, 1fr)); gap: 0.6rem; }
  .type {
    display: grid; justify-items: start; align-content: start; gap: 0.35rem; text-align: left; padding: 0.9rem;
    border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--surface); color: var(--ink); font: inherit; cursor: var(--cur-pointer, pointer);
  }
  .type:hover, .type:focus-visible { border-color: var(--accent); box-shadow: var(--focus); outline: none; }
  .icon { width: 40px; height: 40px; border-radius: 11px; display: grid; place-items: center; background: color-mix(in srgb, var(--accent) 14%, transparent); color: var(--accent); }
  .type.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 8%, var(--surface)); }
  .error { color: var(--danger); }
</style>
