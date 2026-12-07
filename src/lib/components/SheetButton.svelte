<script lang="ts">
  // "Spreadsheet": saves this list as CSV, or every list as one Excel
  // workbook, for other scheduling and budgeting tools. Desktop app only.
  import { FileSpreadsheet } from "@lucide/svelte";
  import { errorText, inDesktopApp, saveSpreadsheet } from "$lib/api";
  import Modal from "./Modal.svelte";

  let { table, name, open = $bindable(false), trigger = true }: {
    /** The list's key in the core's export_tables, such as "schedule". */
    table: string;
    /** Its name for the file, such as "Schedule". */
    name: string;
    /** The pop-up is showing (bindable, for opening it from a Save menu). */
    open?: boolean;
    /** Show its own button; off when a Save PDF menu opens it instead. */
    trigger?: boolean;
  } = $props();
  let status = $state("");
  let failed = $state(false);

  async function save(kind: "csv" | "xlsx", only: string | null, file: string) {
    status = "";
    failed = false;
    try {
      const path = await saveSpreadsheet(file, kind, only);
      if (path) {
        status = `Saved ${path.split(/[\\/]/).pop()}`;
        open = false;
      }
    } catch (e) {
      failed = true;
      status = errorText(e);
    }
  }
</script>

{#if inDesktopApp && trigger}
  <button class="btn sheet" onclick={() => (open = true)} title="Save as a spreadsheet for Excel, Google Sheets, or other tools">
    <FileSpreadsheet size={15} aria-hidden="true" /> Spreadsheet
  </button>
  {#if status && !open}<span class="small" class:error={failed} role="status">{status}</span>{/if}
{/if}

{#if open}
  <Modal title="Save as a Spreadsheet" icon={FileSpreadsheet} onclose={() => (open = false)}>
    <p class="small muted">Opens in Excel, Google Sheets, Numbers, and most scheduling tools.</p>
    <div class="choices">
      <button class="btn" onclick={() => save("csv", table, name)}>{name} as CSV</button>
      <button class="btn" onclick={() => save("xlsx", table, name)}>{name} as Excel</button>
      <button class="btn primary" onclick={() => save("xlsx", null, "All lists")}>Every list as one Excel file</button>
    </div>
    {#if status}<p class="small" class:error={failed} role="status">{status}</p>{/if}
  </Modal>
{/if}

<style>
  .sheet { display: inline-flex; align-items: center; gap: 0.35rem; }
  .choices { display: grid; gap: 0.5rem; }
  .error { color: var(--danger); }
</style>
