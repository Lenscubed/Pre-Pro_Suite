<script lang="ts">
  // Hides paperwork a production won't use from Production Home and the jump
  // list. Nothing is deleted; showing it again brings everything back.
  import { EyeOff } from "@lucide/svelte";
  import { api, errorText } from "$lib/api";
  import { PAPERWORK } from "$lib/paperwork";
  import { SECTION_ICONS } from "$lib/sections";
  import { withAlpha } from "$lib/color";
  import type { ProjectSummary } from "$lib/types";
  import Modal from "./Modal.svelte";

  let {
    summary,
    onchange,
    onclose,
  }: {
    summary: ProjectSummary;
    onchange: (s: ProjectSummary) => void;
    onclose: () => void;
  } = $props();

  let error = $state("");
  const pro = $derived(summary.pro);
  const hidden = $derived(pro.hidden ?? []);
  // Advanced tools that are off aren't listed: they're already out of the way.
  const cards = $derived(
    PAPERWORK.filter((c) => c.ready && c.key !== "script" && (!c.pro || (pro.enabled && pro.features.includes(c.pro)))),
  );

  async function toggle(key: string, show: boolean) {
    const next = show ? hidden.filter((h) => h !== key) : [...hidden, key];
    try {
      onchange(await api.setProTools({ ...pro, hidden: next }));
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }
</script>

<Modal title="Choose Paperwork" icon={EyeOff} wide {onclose}>
  <p class="small muted">Untick paperwork this production won't use. It's hidden for everyone, and nothing in it is deleted.</p>
  <ul>
    {#each cards as c (c.key)}
      {@const Icon = SECTION_ICONS[c.key] ?? EyeOff}
      {@const on = !hidden.includes(c.key)}
      <li style="--tile: {c.accent}; --tile-soft: {withAlpha(c.accent, 0.14)}">
        <label class:on>
          <input type="checkbox" checked={on} onchange={(e) => toggle(c.key, (e.currentTarget as HTMLInputElement).checked)} />
          <span class="icon" aria-hidden="true"><Icon size={17} /></span>
          <span class="text"><strong>{c.title}</strong><span class="small muted">{c.explains}</span></span>
        </label>
      </li>
    {/each}
  </ul>
  <p class="small muted">The script is always shown: everything else fills in from it.</p>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</Modal>

<style>
  p { margin: 0 0 0.75rem; }
  ul { list-style: none; margin: 0 0 0.75rem; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(17rem, 1fr)); gap: 0.5rem; }
  li { display: flex; border: 1px solid var(--border); border-radius: var(--radius-sm); overflow: hidden; }
  label { flex: 1; display: flex; gap: 0.6rem; align-items: flex-start; padding: 0.6rem 0.75rem; cursor: var(--cur-pointer, pointer); }
  label input { margin-top: 0.25rem; accent-color: var(--tile); }
  label.on { background: var(--tile-soft); }
  label:not(.on) { opacity: 0.65; }
  .icon { color: var(--tile); display: flex; padding-top: 0.1rem; }
  .text { display: grid; gap: 0.15rem; }
  .error { color: var(--danger); font-weight: 600; }
</style>
