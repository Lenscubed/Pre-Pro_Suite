<script lang="ts">
  // Print the script as pages, the way it looks in Final Draft: plain, with
  // one actor's lines highlighted for them to learn, or as the script
  // supervisor's lined script (a line down the page for each shot).
  import { FileDown } from "@lucide/svelte";
  import Modal from "./Modal.svelte";
  import Select from "./Select.svelte";
  import PdfButton from "./PdfButton.svelte";
  import SplitMenu, { type MenuItem } from "./SplitMenu.svelte";
  import { api, errorText } from "$lib/api";
  import type { CastMember } from "$lib/types";

  let { scriptId, title, more = [] }: { scriptId: string; title: string; /** Other ways to save it, such as Final Draft. */ more?: MenuItem[] } = $props();

  let open = $state(false);
  let kind = $state<"plain" | "actor" | "lined">("plain");
  let cast = $state<CastMember[]>([]);
  let actor = $state("");
  let filmedOnly = $state(false);
  let error = $state("");

  async function show() {
    open = true;
    error = "";
    try {
      cast = await api.castList();
      if (!actor && cast.length) actor = cast[0].element.name;
    } catch (e) {
      error = errorText(e);
    }
  }

  const KINDS = [
    { value: "plain", label: "The script", explains: "Every page, numbered as it prints." },
    { value: "actor", label: "An actor's lines", explains: "Their lines highlighted, so they can learn them." },
    { value: "lined", label: "Lined script", explains: "For the script supervisor: a line down each scene for every shot on the shot list." },
  ] as const;

  const fileName = $derived(
    kind === "actor" ? `${title} - ${actor} lines` : kind === "lined" ? `${title} - Lined script` : title,
  );
</script>

<span class="group">
  <button class="btn ghost" class:has-menu={more.length > 0} onclick={show} title="Save the script as pages, an actor's lines, or a lined script">
    <FileDown size={15} aria-hidden="true" /> Save PDF
  </button>
  {#if more.length}<SplitMenu items={more} label="Other ways to save the script" />{/if}
</span>

{#if open}
  <Modal title="Save the Script as PDF" icon={FileDown} onclose={() => (open = false)}>
    <div class="kinds" role="radiogroup" aria-label="What to save">
      {#each KINDS as k}
        <label class="kind" class:on={kind === k.value}>
          <input type="radio" name="print-kind" value={k.value} bind:group={kind} />
          <span><b>{k.label}</b><br /><span class="small muted">{k.explains}</span></span>
        </label>
      {/each}
    </div>
    {#if kind === "actor"}
      {#if cast.length}
        <div class="actor"><Select bind:value={actor} label="Whose lines" options={cast.map((c) => ({ value: c.element.name, label: c.actor ? `${c.element.name} (${c.actor})` : c.element.name }))} /></div>
      {:else}
        <p class="small muted">No cast yet. Accept character names in the script first.</p>
      {/if}
    {/if}
    {#if kind === "lined"}
      <label class="small filmed"><input type="checkbox" bind:checked={filmedOnly} /> Filmed shots only (ticked on the Shot List)</label>
      <p class="small muted">To line only part of a scene, select it in the script and use "Shot covers selection" in the scene panel.</p>
    {/if}
    {#if error}<p class="error small" role="alert">{error}</p>{/if}
    <div class="go">
      <PdfButton name={fileName} write={(path, paper) => api.exportScriptPdf(scriptId, kind, kind === "actor" ? actor : null, path, paper, kind === "lined" && filmedOnly)} />
    </div>
  </Modal>
{/if}

<style>
  .filmed { display: flex; gap: 0.4rem; align-items: center; }
  .group { display: inline-flex; }
  .has-menu { border-top-right-radius: 0; border-bottom-right-radius: 0; }
  .kinds { display: grid; gap: 0.4rem; }
  .kind { display: flex; gap: 0.6rem; align-items: flex-start; border: 1px solid var(--border); border-radius: 8px; padding: 0.55rem 0.7rem; cursor: var(--cur-pointer, pointer); }
  .kind.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 7%, transparent); }
  .kind input { margin-top: 0.2rem; }
  .actor { margin-top: 0.7rem; }
  .go { display: flex; gap: 0.5rem; justify-content: flex-end; align-items: center; margin-top: 0.9rem; flex-wrap: wrap; }
  .error { color: var(--danger); }
</style>
