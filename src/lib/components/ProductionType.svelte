<script lang="ts">
  // Asked once when a production is made: what kind it is. The answer only
  // decides what Production Home shows to begin with; Settings changes it.
  import { ArrowLeft, Clapperboard, Film, GraduationCap, SlidersHorizontal } from "@lucide/svelte";
  import { api, errorText } from "$lib/api";
  import { CUSTOM_KIND, PRODUCTION_TYPES, presetFor, type ProductionKind } from "$lib/productionTypes";
  import { PAPERWORK } from "$lib/paperwork";
  import { proGroups } from "$lib/pro";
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

  async function save(next: ProTools) {
    busy = true;
    try {
      onchange(await api.setProTools(next));
      onclose();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  function pick(kind: ProductionKind) {
    const next = presetFor(kind);
    // TV episodes is about the script's shape, not the kind of shoot.
    if (current?.features.includes("tv_episodes")) {
      next.features = [...next.features, "tv_episodes"];
      next.enabled = true;
    }
    return save(next);
  }

  // Custom: tick the paperwork and tools yourself. Starts from what's on now
  // (or everything standard, for a new production).
  let custom = $state(false);
  // Papers that come with an advanced tool show up when that tool is ticked.
  const papers = PAPERWORK.filter((c) => c.ready && c.key !== "script" && !c.pro);
  let shown = $state<string[]>([]);
  let tools = $state<string[]>([]);
  function startCustom() {
    shown = papers.map((c) => c.key).filter((k) => !(current?.hidden ?? []).includes(k));
    tools = current?.enabled ? [...current.features] : [];
    custom = true;
  }
  const flip = (list: string[], key: string, on: boolean) => (on ? [...list.filter((k) => k !== key), key] : list.filter((k) => k !== key));
  function saveCustom() {
    const hidden = papers.map((c) => c.key).filter((k) => !shown.includes(k));
    return save({ enabled: tools.length > 0, features: tools, hidden, kind: CUSTOM_KIND });
  }
</script>

<Modal title={custom ? "Custom Production" : "What Are You Making?"} icon={custom ? SlidersHorizontal : Clapperboard} {onclose} wide>
  {#if custom}
    <p class="muted lead">Tick what this production uses. You can change it any time in Settings.</p>
    <div class="custom">
      <fieldset>
        <legend>Paperwork</legend>
        <label class="tick on"><input type="checkbox" checked disabled /> Script <span class="small muted">always on</span></label>
        {#each papers as c (c.key)}
          <label class="tick"><input type="checkbox" checked={shown.includes(c.key)} onchange={(e) => (shown = flip(shown, c.key, e.currentTarget.checked))} /> {c.title}</label>
        {/each}
      </fieldset>
      <fieldset>
        <legend>Advanced production tools</legend>
        {#each proGroups() as g (g.group)}
          {#each g.features as f (f.key)}
            <label class="tick" title={f.explains}><input type="checkbox" checked={tools.includes(f.key)} onchange={(e) => (tools = flip(tools, f.key, e.currentTarget.checked))} /> {f.title}</label>
          {/each}
        {/each}
      </fieldset>
    </div>
    <div class="acts">
      <button class="btn ghost" onclick={() => (custom = false)}><ArrowLeft size={15} aria-hidden="true" /> Back</button>
      <button class="btn primary" disabled={busy} onclick={saveCustom}>Done</button>
    </div>
  {:else}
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
    <button class="type" class:on={current?.kind === CUSTOM_KIND} aria-pressed={current ? current.kind === CUSTOM_KIND : undefined} disabled={busy} onclick={startCustom}>
      <span class="icon" aria-hidden="true"><SlidersHorizontal size={22} /></span>
      <strong>Custom</strong>
      <span class="small muted">Pick the paperwork and tools yourself.</span>
    </button>
  </div>
  {/if}
  {#if error}<p class="error small" role="alert">{error}</p>{/if}
</Modal>

<style>
  .lead { margin: 0 0 0.9rem; }
  .types { display: grid; grid-template-columns: repeat(2, 1fr); gap: 0.6rem; }
  .type {
    display: grid; justify-items: start; align-content: start; gap: 0.35rem; text-align: left; padding: 0.9rem;
    border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--surface); color: var(--ink); font: inherit; cursor: var(--cur-pointer, pointer);
  }
  .type:hover, .type:focus-visible { border-color: var(--accent); box-shadow: var(--focus); outline: none; }
  .icon { width: 40px; height: 40px; border-radius: 11px; display: grid; place-items: center; background: color-mix(in srgb, var(--accent) 14%, transparent); color: var(--accent); }
  .type.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 8%, var(--surface)); }
  .error { color: var(--danger); }
  .custom { display: grid; grid-template-columns: repeat(auto-fit, minmax(14rem, 1fr)); gap: 0.8rem; }
  fieldset { border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 0.4rem 0.8rem 0.7rem; margin: 0; display: grid; gap: 0.15rem; align-content: start; }
  legend { font-weight: 700; padding: 0 0.3rem; }
  .tick { display: flex; align-items: center; gap: 0.5rem; padding: 0.2rem 0; cursor: var(--cur-pointer, pointer); }
  .acts { display: flex; justify-content: space-between; margin-top: 0.4rem; }
</style>
