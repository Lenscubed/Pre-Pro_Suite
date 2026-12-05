<script lang="ts">
  // "Save PDF" with a paper size picker. In a plain browser it prints instead.
  import { errorText, inDesktopApp, savePdf } from "$lib/api";
  import { prefs } from "$lib/prefs.svelte";
  import type { Paper } from "$lib/types";

  let { name, title = "Save every page as a PDF you can print, email or share", write }: {
    /** Suggested file name, without .pdf. */
    name: string;
    title?: string;
    write: (path: string, paper: Paper) => Promise<void>;
  } = $props();

  let busy = $state(false);
  let status = $state("");
  let failed = $state(false);

  async function run() {
    busy = true;
    status = "";
    failed = false;
    try {
      const path = await savePdf(name, (p) => write(p, prefs.paper));
      if (path) status = `Saved ${path.split(/[\\/]/).pop()}`;
    } catch (e) {
      failed = true;
      status = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

{#if status}<span class="small" class:error={failed} class:ok={!failed} role="status">{status}</span>{/if}
{#if inDesktopApp}
  <select class="field paper" bind:value={prefs.paper} aria-label="Paper size">
    <option value="us-letter">US Letter</option>
    <option value="a4">A4</option>
  </select>
{/if}
<button class="btn primary" onclick={run} disabled={busy} {title}>
  {inDesktopApp ? (busy ? "Saving…" : "Save PDF") : "Print"}
</button>

<style>
  .paper { width: auto; padding-block: 0.35rem; }
  .ok { color: var(--good); font-weight: 600; }
  .error { color: var(--danger); }
</style>
