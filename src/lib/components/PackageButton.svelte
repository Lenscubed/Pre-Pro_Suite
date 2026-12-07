<script lang="ts">
  // Save a package: every PDF for the whole production, or for one shoot
  // day, as separate PDFs in one zip.
  import { Package } from "@lucide/svelte";
  import { api, errorText, inDesktopApp, savePackage } from "$lib/api";
  import { prefs } from "$lib/prefs.svelte";
  import { dayLabel, shortDate } from "$lib/strips";
  import type { BoardDay } from "$lib/types";
  import Modal from "./Modal.svelte";
  import Select from "./Select.svelte";

  let open = $state(false);
  let days = $state<BoardDay[]>([]);
  let pick = $state("");
  let busy = $state(false);
  let status = $state("");
  let error = $state("");

  async function show() {
    open = true;
    status = error = "";
    try {
      days = (await api.board()).days;
    } catch {
      days = [];
    }
  }

  async function save() {
    busy = true;
    error = "";
    status = "Saving package…";
    try {
      const d = days.find((x) => x.id === pick);
      const r = await savePackage(d ? `Package - ${dayLabel(d)}` : "Production package", d?.id ?? null, prefs.paper, d?.date ?? "");
      status = r ? `Saved ${r.count} PDFs in ${r.path.split(/[\\/]/).pop()}` : "";
    } catch (e) {
      status = "";
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<button class="btn icon-only" onclick={show} aria-label="Save a package" title="Save a package: every PDF in one zip">
  <Package size={17} aria-hidden="true" />
</button>

{#if open}
  <Modal title="Save a Package" icon={Package} onclose={() => (open = false)}>
    <p class="small muted">Every PDF in one zip, ready to send or print.</p>
    <Select label="What to include" value={pick} onchange={(v) => (pick = v)}
      options={[{ value: "", label: "The whole production" }, ...days.map((d) => ({ value: d.id, label: `${dayLabel(d)}${shortDate(d.date) ? ` · ${shortDate(d.date)}` : ""}` }))]} />
    <p class="small muted">
      {pick ? "That day's call sheet and sides, the schedule, shot list, breakdown sheets, location packets, and department lists." : "Every day's call sheet and sides, the script, and all other paperwork."}
    </p>
    <div class="acts">
      {#if status}<span class="small" role="status">{status}</span>{/if}
      <button class="btn primary" disabled={busy || !inDesktopApp} title={inDesktopApp ? "" : "Needs the desktop app"} onclick={save}>{busy ? "Saving…" : "Save zip"}</button>
    </div>
    {#if error}<p class="small error" role="alert">{error}</p>{/if}
  </Modal>
{/if}

<style>
  .acts { display: flex; justify-content: flex-end; align-items: center; gap: 0.6rem; }
  .error { color: var(--danger); }
</style>
