<script lang="ts">
  import Select from "./Select.svelte";
  import { Printer, Stamp } from "@lucide/svelte";
  import Modal from "./Modal.svelte";
  // "Save PDF" with a paper size picker. In a plain browser it prints instead.
  import { api, errorText, inDesktopApp, savePdf } from "$lib/api";
  import { proOn } from "$lib/pro";
  import { proState } from "$lib/proState.svelte";
  import { prefs } from "$lib/prefs.svelte";
  import type { Paper } from "$lib/types";

  let { name, title = "Save every page as a PDF you can print, email, or share", write, what = "", quiet = false, date = "", paperPicker = true }: {
    /** Show the paper size choice (it's shared, so a second button on a page can leave it out). */
    paperPicker?: boolean;
    /** What the file is, such as "Call sheet - Day 3". The production's name and a date get added. */
    name: string;
    /** The day the paperwork is for (YYYY-MM-DD), used in the file name instead of today. */
    date?: string;
    title?: string;
    /** Says what gets saved, e.g. "version 2", when a screen has two of these. */
    what?: string;
    /** A plain button instead of the main one. */
    quiet?: boolean;
    write: (path: string, paper: Paper) => Promise<void>;
  } = $props();

  let busy = $state(false);
  // Watermarked PDFs (pro tool): a name printed across every page.
  const watermarks = $derived(proOn(proState.pro, "watermarks"));
  let watermark = $state("");
  let asking = $state(false);

  /** With watermarks on, ask for the name in a pop-up first. */
  function start() {
    if (watermarks && inDesktopApp) asking = true;
    else void run();
  }
  let status = $state("");
  let failed = $state(false);

  async function run() {
    busy = true;
    status = "";
    failed = false;
    try {
      const mark = watermarks ? watermark.trim() : "";
      const path = await savePdf(mark ? `${name} - ${mark}` : name, async (p) => {
        await api.setPdfWatermark(mark || null);
        await write(p, prefs.paper);
      }, date);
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
{#if inDesktopApp && paperPicker}
  <Select class="paper" bind:value={prefs.paper} label="Paper size" options={[{ value: "us-letter", label: "US Letter" }, { value: "a4", label: "A4" }]} />
{/if}
<button class="btn pdf" class:primary={!quiet} onclick={start} disabled={busy} {title}>
  <Printer size={15} aria-hidden="true" />
  {inDesktopApp ? (busy ? "Saving…" : what ? `Save ${what} as PDF` : "Save PDF") : what ? `Print ${what}` : "Print"}
</button>

{#if asking}
  <Modal title="Watermarked PDF" icon={Stamp} onclose={() => (asking = false)}>
    <p class="small muted">Prints a name across every page, so a leaked copy can be traced back. Leave it empty for no watermark.</p>
    <form class="wm" onsubmit={(e) => { e.preventDefault(); asking = false; void run(); }}>
      <input class="field" bind:value={watermark} placeholder="Who it's for, e.g. Sam Lee" aria-label="Name to watermark this PDF with" />
      <button class="btn primary" type="submit"><Printer size={15} aria-hidden="true" /> {watermark.trim() ? "Save watermarked PDF" : "Save PDF"}</button>
    </form>
  </Modal>
{/if}

<style>
  .wm { display: flex; gap: 0.5rem; margin-top: 0.6rem; }
  .wm .field { flex: 1; }
  .pdf { display: inline-flex; align-items: center; gap: 0.35rem; }
  :global(.select.paper) { width: auto; padding-block: 0.35rem; }
  .ok { color: var(--good); font-weight: 600; }
  .error { color: var(--danger); }
</style>
