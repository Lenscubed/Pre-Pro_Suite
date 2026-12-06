<script lang="ts">
  import Select from "./Select.svelte";
  // "Import": brings a list in from a CSV or Excel file. The app guesses
  // which column is which; the person checks it before anything is saved.
  import { FileUp } from "@lucide/svelte";
  import { api, errorText, inDesktopApp, pickSpreadsheet } from "$lib/api";
  import type { ImportSheet, ListKind } from "$lib/types";
  import Modal from "./Modal.svelte";

  let { kind, name, ondone }: {
    kind: ListKind;
    /** The list's name, such as "Crew". */
    name: string;
    /** Called after an import so the screen can reload. */
    ondone: () => void;
  } = $props();

  let open = $state(false);
  let sheets = $state<ImportSheet[]>([]);
  let which = $state(0);
  let file = $state("");
  let error = $state("");
  let result = $state("");
  let busy = $state(false);
  const sheet = $derived(sheets[which]);
  const usable = $derived(sheet ? sheet.rows.filter((r) => sheet.fields[0].column !== null && (r[sheet.fields[0].column] ?? "").trim()) : []);

  async function choose() {
    error = "";
    result = "";
    try {
      const path = await pickSpreadsheet();
      if (!path) return;
      sheets = await api.prepareListImport(path, kind);
      which = 0;
      file = path.split(/[\\/]/).pop() ?? path;
      open = true;
    } catch (e) {
      error = errorText(e);
      open = true;
    }
  }

  async function run() {
    if (!sheet) return;
    busy = true;
    error = "";
    try {
      const r = await api.importList(kind, sheet.fields, sheet.rows);
      result = `Added ${r.added}, updated ${r.updated}${r.skipped ? `, skipped ${r.skipped} without a ${sheet.fields[0].label.toLowerCase()}` : ""}.`;
      open = false;
      ondone();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

{#if inDesktopApp}
  <button class="btn imp" onclick={choose} title="Bring in a {name.toLowerCase()} list from a CSV or Excel file">
    <FileUp size={15} aria-hidden="true" /> Import
  </button>
  {#if result && !open}<span class="small ok" role="status">{result}</span>{/if}
{/if}

{#if open}
  <Modal title="Import {name.toLowerCase()}" icon={FileUp} wide onclose={() => (open = false)}>
    {#if sheet}
      <p class="small muted">From <b>{file}</b>. Check which column holds what. Rows that match someone already on the list update them.</p>
      {#if sheets.length > 1}
        <label class="small row">Sheet
          <Select value={String(which)} label="Sheet" options={sheets.map((s, i) => ({ value: String(i), label: s.name }))} onchange={(v) => (which = Number(v))} />
        </label>
      {/if}
      <div class="map">
        {#each sheet.fields as f, i (f.key)}
          <label class="small">
            <span>{f.label}{i === 0 ? " (needed)" : ""}</span>
            <Select value={f.column === null ? "" : String(f.column)} label={f.label}
              options={[{ value: "", label: "Not in this file" }, ...sheet.headers.map((h, c) => ({ value: String(c), label: h || `Column ${c + 1}` }))]}
              onchange={(v) => (sheet.fields[i].column = v === "" ? null : Number(v))} />
          </label>
        {/each}
      </div>
      {#if usable.length}
        <div class="preview">
          <table class="small">
            <thead><tr>{#each sheet.fields.filter((f) => f.column !== null) as f (f.key)}<th>{f.label}</th>{/each}</tr></thead>
            <tbody>
              {#each usable.slice(0, 4) as r, ri (ri)}
                <tr>{#each sheet.fields.filter((f) => f.column !== null) as f (f.key)}<td>{r[f.column!] ?? ""}</td>{/each}</tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
      <div class="row">
        <button class="btn primary" disabled={busy || !usable.length} onclick={run}>
          {busy ? "Importing…" : `Import ${usable.length} ${usable.length === 1 ? "row" : "rows"}`}
        </button>
        <button class="btn ghost" onclick={() => (open = false)}>Cancel</button>
      </div>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </Modal>
{/if}

<style>
  .imp { display: inline-flex; align-items: center; gap: 0.35rem; }
  .ok { color: var(--good); }
  .map { display: grid; grid-template-columns: repeat(auto-fill, minmax(11rem, 1fr)); gap: 0.5rem; }
  .map label { display: grid; gap: 0.2rem; font-weight: 600; }
  .row { display: flex; gap: 0.5rem; align-items: center; }
  .preview { overflow-x: auto; border: 1px solid var(--border); border-radius: var(--radius-sm); }
  table { border-collapse: collapse; width: 100%; }
  th, td { text-align: left; padding: 0.3rem 0.5rem; border-bottom: 1px solid var(--border); white-space: nowrap; }
  th { color: var(--ink-2); font-weight: 600; }
  .error { color: var(--danger); font-weight: 600; }
</style>
