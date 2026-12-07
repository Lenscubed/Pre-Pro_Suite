<script lang="ts">
  // Advanced production tools: off by default, one toggle per feature.
  // Saved in the project, so everyone it syncs with gets the same tools.
  // (In code these are still called "pro" tools.)
  import {
    CalendarDays, Camera, ClipboardCheck, DollarSign, FileClock, GitBranch, Image, MapPinned, Moon, Timer,
    SlidersHorizontal, Stamp, Tv, Users,
  } from "@lucide/svelte";
  import { api, errorText } from "$lib/api";
  import { proGroups } from "$lib/pro";
  import type { ProjectSummary, ProTools } from "$lib/types";
  import Modal from "./Modal.svelte";
  import { sectionCard } from "$lib/sections";
  import { withAlpha } from "$lib/color";
  import { MapPin } from "@lucide/svelte";

  let { summary, onchange, onclose, onshow }: {
    summary: ProjectSummary;
    onchange: (s: ProjectSummary) => void;
    onclose: () => void;
    /** Opens the page a tool shows up on ("Show me"). */
    onshow?: (section: string, key: string) => void;
  } = $props();

  // Each tile takes the color of the section it changes.
  function tileStyle(section: string): string {
    const c = sectionCard(section)?.accent;
    return c ? `--tile: ${c}; --tile-soft: ${withAlpha(c, 0.14)}` : "";
  }

  const ICONS = {
    day_out_of_days: CalendarDays, revisions: FileClock, watermarks: Stamp, costs: DollarSign,
    rest_warnings: Moon, schedule_versions: GitBranch, second_unit: Users,
    daily_report: ClipboardCheck, union_paperwork: Timer, reference_images: Image, location_packets: MapPinned, tv_episodes: Tv,
  } as Record<string, typeof Camera>;

  let error = $state("");
  const pro = $derived(summary.pro);
  const locked = $derived(!!summary.access && !summary.access.startsWith("Producer"));

  async function save(next: ProTools) {
    try {
      onchange(await api.setProTools(next));
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  // Turning off TV episodes with more than one script: say what happens
  // first. Nothing is deleted; only "Add another script" goes away.
  const scripts = $derived(summary.documents.filter((d) => d.kind === "script").length);
  let confirmOff = $state<ProTools | null>(null);
  const episodesOn = (t: ProTools) => t.enabled && t.features.includes("tv_episodes");

  function change(next: ProTools) {
    if (episodesOn(pro) && !episodesOn(next) && scripts > 1) confirmOff = next;
    else void save(next);
  }

  function toggle(key: string, on: boolean) {
    const features = on ? [...pro.features, key] : pro.features.filter((f) => f !== key);
    change({ enabled: pro.enabled, features });
  }
</script>

<Modal title="Advanced Production Tools" icon={SlidersHorizontal} wide {onclose}>
  <p class="small muted">Free extras for bigger shoots, hidden to keep the app simple. They turn on for everyone on this production.</p>
  {#if locked}<p class="small note" role="note">Only the producer can change these.</p>{/if}

  <label class="master">
    <input type="checkbox" checked={pro.enabled} disabled={locked}
      onchange={(e) => change({ enabled: (e.currentTarget as HTMLInputElement).checked, features: pro.features })} />
    <strong>Use advanced production tools</strong>
  </label>

  {#if pro.enabled}
    {#each proGroups() as g (g.group)}
    <h3 class="group">{g.group}</h3>
    <ul>
      {#each g.features as f (f.key)}
        {@const Icon = ICONS[f.key] ?? SlidersHorizontal}
        {@const on = pro.features.includes(f.key)}
        <li style={tileStyle(f.section)}>
          <label class:on>
            <input type="checkbox" checked={on} disabled={locked}
              onchange={(e) => toggle(f.key, (e.currentTarget as HTMLInputElement).checked)} />
            <span class="icon" aria-hidden="true"><Icon size={17} /></span>
            <span class="text">
              <strong>{f.title}</strong>
              <span class="small muted">{f.explains}</span>
              <span class="where small"><MapPin size={12} aria-hidden="true" /> {f.where}</span>
            </span>
          </label>
          {#if on && f.section && onshow}
            <button class="btn small show" onclick={() => onshow(f.section, f.key)}>Show me</button>
          {/if}
        </li>
      {/each}
    </ul>
    {/each}
  {:else if pro.features.length}
    <p class="small muted">Your choices are kept for when you turn them back on.</p>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</Modal>

{#if confirmOff}
  <Modal title="Turn Off TV Episodes?" icon={Tv} onclose={() => (confirmOff = null)}>
    <p>This production has {scripts} scripts. Nothing is deleted: every script stays on the Script card, on the stripboard, and in your paperwork.</p>
    <p class="small muted">Only the episode numbers and "Add another script" are hidden. Turn TV Episodes back on to bring them back.</p>
    <div class="actions">
      <button class="btn" onclick={() => (confirmOff = null)}>Keep it on</button>
      <button class="btn primary" onclick={() => { const next = confirmOff!; confirmOff = null; void save(next); }}>Turn off</button>
    </div>
  </Modal>
{/if}

<style>
  .actions { display: flex; justify-content: flex-end; gap: 0.5rem; margin-top: 1rem; }
  p { margin: 0; }
  label { display: flex; gap: 0.6rem; align-items: flex-start; cursor: pointer; }
  label input { margin-top: 0.25rem; }
  .master { padding: 0.6rem 0.75rem; border: 1px solid var(--border); border-radius: var(--radius-sm); align-items: center; }
  .master input { margin-top: 0; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(17rem, 1fr)); gap: 0.5rem; }
  li {
    --tile: var(--accent); --tile-soft: color-mix(in srgb, var(--accent) 14%, transparent);
    position: relative; border: 1px solid var(--border); border-radius: var(--radius-sm);
  }
  li:has(label.on) { border-color: var(--tile); background: color-mix(in srgb, var(--tile) 5%, transparent); }
  ul label { padding: 0.55rem 0.65rem; height: 100%; box-sizing: border-box; }
  ul input { accent-color: var(--tile); }
  .icon {
    width: 28px; height: 28px; border-radius: 8px; display: grid; place-items: center; flex: none;
    background: var(--tile-soft); color: var(--tile);
  }
  .where { display: flex; align-items: flex-start; gap: 0.3rem; color: var(--ink-2); margin-top: 0.15rem; }
  .where :global(svg) { flex: none; margin-top: 0.2rem; }
  li:has(.show) label { padding-bottom: 2.4rem; }
  .show { position: absolute; right: 0.6rem; bottom: 0.55rem; padding: 0.25rem 0.7rem; }
  .text { display: grid; gap: 0.15rem; }
  .group { margin: 0.4rem 0 -0.1rem; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.08em; color: var(--ink-3); }
  .note { color: var(--ink-2); font-weight: 600; }
  .error { color: var(--danger); font-weight: 600; }
</style>
