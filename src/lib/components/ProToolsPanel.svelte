<script lang="ts">
  // Advanced production tools: off by default, one toggle per feature.
  // Saved in the project, so everyone it syncs with gets the same tools.
  // (In code these are still called "pro" tools.)
  import {
    CalendarDays, Camera, ClipboardCheck, DollarSign, FileClock, GitBranch, Image, MapPinned, Moon,
    Send, SlidersHorizontal, Stamp, Tv, Users,
  } from "@lucide/svelte";
  import { api, errorText } from "$lib/api";
  import { proGroups } from "$lib/pro";
  import type { ProjectSummary, ProTools } from "$lib/types";
  import Modal from "./Modal.svelte";

  let { summary, onchange, onclose }: {
    summary: ProjectSummary;
    onchange: (s: ProjectSummary) => void;
    onclose: () => void;
  } = $props();

  const ICONS = {
    day_out_of_days: CalendarDays, revisions: FileClock, watermarks: Stamp, costs: DollarSign,
    rest_warnings: Moon, schedule_versions: GitBranch, publish_call_sheets: Send, second_unit: Users,
    daily_report: ClipboardCheck, reference_images: Image, location_packets: MapPinned, tv_episodes: Tv,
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

  function toggle(key: string, on: boolean) {
    const features = on ? [...pro.features, key] : pro.features.filter((f) => f !== key);
    save({ enabled: pro.enabled, features });
  }
</script>

<Modal title="Advanced production tools" icon={SlidersHorizontal} wide {onclose}>
  <p class="small muted">Free extras for bigger shoots, hidden to keep the app simple. They turn on for everyone on this production.</p>
  {#if locked}<p class="small note" role="note">Only the producer can change these.</p>{/if}

  <label class="master">
    <input type="checkbox" checked={pro.enabled} disabled={locked}
      onchange={(e) => save({ enabled: (e.currentTarget as HTMLInputElement).checked, features: pro.features })} />
    <strong>Use advanced production tools</strong>
  </label>

  {#if pro.enabled}
    {#each proGroups() as g (g.group)}
    <h3 class="group">{g.group}</h3>
    <ul>
      {#each g.features as f (f.key)}
        {@const Icon = ICONS[f.key] ?? SlidersHorizontal}
        <li>
          <label class:on={pro.features.includes(f.key)}>
            <input type="checkbox" checked={pro.features.includes(f.key)} disabled={locked}
              onchange={(e) => toggle(f.key, (e.currentTarget as HTMLInputElement).checked)} />
            <span class="icon" aria-hidden="true"><Icon size={18} /></span>
            <span class="text">
              <strong>{f.title}</strong>
              <span class="small muted">{f.explains}</span>
            </span>
          </label>
        </li>
      {/each}
    </ul>
    {/each}
  {:else if pro.features.length}
    <p class="small muted">Your choices are kept for when you turn them back on.</p>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</Modal>

<style>
  p { margin: 0; }
  label { display: flex; gap: 0.6rem; align-items: flex-start; cursor: pointer; }
  label input { margin-top: 0.25rem; }
  .master { padding: 0.6rem 0.75rem; border: 1px solid var(--border); border-radius: var(--radius-sm); align-items: center; }
  .master input { margin-top: 0; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(17rem, 1fr)); gap: 0.5rem; }
  ul label { padding: 0.55rem 0.65rem; border: 1px solid var(--border); border-radius: var(--radius-sm); height: 100%; box-sizing: border-box; }
  ul label.on { border-color: var(--accent); }
  .icon { color: var(--accent); flex: none; margin-top: 0.1rem; }
  .text { display: grid; gap: 0.15rem; }
  .group { margin: 0.4rem 0 -0.1rem; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.08em; color: var(--ink-3); }
  .note { color: var(--ink-2); font-weight: 600; }
  .error { color: var(--danger); font-weight: 600; }
</style>
