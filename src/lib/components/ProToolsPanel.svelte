<script lang="ts">
  // Pro tools for this production: off by default, one toggle per feature.
  // Saved in the project, so everyone it syncs with gets the same tools.
  import { api, errorText } from "$lib/api";
  import { PRO_FEATURES } from "$lib/pro";
  import type { ProjectSummary, ProTools } from "$lib/types";

  let { summary, onchange, onclose }: {
    summary: ProjectSummary;
    onchange: (s: ProjectSummary) => void;
    onclose: () => void;
  } = $props();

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

  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape") onclose();
  }
</script>

<svelte:window onkeydown={onkey} />

<div class="backdrop" onclick={onclose} aria-hidden="true"></div>
<div class="panel card" role="dialog" aria-modal="true" aria-labelledby="pro-title">
  <header>
    <h2 id="pro-title">Pro tools</h2>
    <button class="btn ghost small" onclick={onclose} aria-label="Close">✕</button>
  </header>
  <p class="small muted">
    Extra tools for bigger or more formal shoots. They're free, just hidden so the app stays simple. Turning them on
    here turns them on for everyone working on this production.
  </p>
  {#if locked}<p class="small note" role="note">Only the producer can change these.</p>{/if}

  <label class="master">
    <input type="checkbox" checked={pro.enabled} disabled={locked}
      onchange={(e) => save({ enabled: (e.currentTarget as HTMLInputElement).checked, features: pro.features })} />
    <span><strong>Use pro tools in this production</strong></span>
  </label>

  {#if pro.enabled}
    <ul>
      {#each PRO_FEATURES as f (f.key)}
        <li>
          <label>
            <input type="checkbox" checked={pro.features.includes(f.key)} disabled={locked}
              onchange={(e) => toggle(f.key, (e.currentTarget as HTMLInputElement).checked)} />
            <span>
              <strong>{f.title}</strong>
              <span class="small muted">{f.explains}</span>
            </span>
          </label>
        </li>
      {/each}
    </ul>
  {:else if pro.features.length}
    <p class="small muted">Your choices are kept for when you turn pro tools back on.</p>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>

<style>
  .backdrop { position: fixed; inset: 0; background: rgb(0 0 0 / 0.25); z-index: 20; }
  .panel {
    position: fixed; top: 5vh; left: 50%; transform: translateX(-50%); z-index: 21;
    width: min(36rem, calc(100vw - 2rem)); max-height: 90vh; overflow: auto;
    padding: 1.4rem 1.5rem; display: grid; gap: 0.8rem;
  }
  header { display: flex; justify-content: space-between; align-items: center; }
  h2 { margin: 0; font-size: 1.2rem; }
  p { margin: 0; }
  label { display: flex; gap: 0.6rem; align-items: flex-start; cursor: pointer; }
  label input { margin-top: 0.2rem; }
  label > span { display: grid; gap: 0.15rem; }
  .master { padding: 0.6rem 0.75rem; border: 1px solid var(--border); border-radius: var(--radius-sm); }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.7rem; }
  .note { color: var(--muted); font-weight: 600; }
  .error { color: var(--danger); font-weight: 600; }
</style>
