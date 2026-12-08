<script lang="ts">
  // Save a package: every PDF for the whole production, or for one shoot
  // day, as separate PDFs in one zip or joined into one PDF.
  import { Package } from "@lucide/svelte";
  import { api, errorText, inDesktopApp, savePackage } from "$lib/api";
  import { prefs } from "$lib/prefs.svelte";
  import { dayLabel, shortDate } from "$lib/strips";
  import type { BoardDay } from "$lib/types";
  import Modal from "./Modal.svelte";
  import { onMount } from "svelte";
  import Select from "./Select.svelte";

  let { label = false, bare = false, ondone }: {
    label?: boolean;
    /** No button: opens right away (from a page's Print menu), calls ondone when closed. */
    bare?: boolean;
    ondone?: () => void;
  } = $props();
  let open = $state(false);
  function close() {
    open = false;
    ondone?.();
  }
  onMount(() => {
    if (bare) void show();
  });
  let days = $state<BoardDay[]>([]);
  let pick = $state("");
  let combined = $state(false);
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
      const r = await savePackage(d ? `Package - ${dayLabel(d)}` : "Production package", d?.id ?? null, prefs.paper, d?.date ?? "", combined);
      status = r ? `Saved ${r.count} ${combined ? "papers" : "PDFs"} in ${r.path.split(/[\\/]/).pop()}` : "";
    } catch (e) {
      status = "";
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

{#if !bare}
<button class="btn" class:icon-only={!label} onclick={show} aria-label={label ? undefined : "Print everything"} title="Every paper at once: one zip of PDFs or one combined PDF">
  <Package size={label ? 16 : 17} aria-hidden="true" />{#if label} Print everything{/if}
</button>
{/if}

{#if open}
  <Modal title="Print Everything" icon={Package} onclose={close}>
    <p class="small muted">Every PDF together, ready to send or print.</p>
    <Select label="What to include" value={pick} onchange={(v) => (pick = v)}
      options={[{ value: "", label: "The whole production" }, ...days.map((d) => ({ value: d.id, label: `${dayLabel(d)}${shortDate(d.date) ? ` · ${shortDate(d.date)}` : ""}` }))]} />
    <p class="small muted">
      {pick ? "That day's call sheet and sides, the schedule, shot list, breakdown sheets, location packets, and department lists." : "Every day's call sheet and sides, the script, and all other paperwork."}
    </p>
    <div class="as" role="radiogroup" aria-label="Save as">
      <label class:on={!combined}><input type="radio" name="pkg-as" checked={!combined} onchange={() => (combined = false)} /> <span><b>Separate PDFs in a zip</b><br /><span class="small muted">Easy to send each person just their papers.</span></span></label>
      <label class:on={combined}><input type="radio" name="pkg-as" checked={combined} onchange={() => (combined = true)} /> <span><b>One combined PDF</b><br /><span class="small muted">One file to print, with a bookmark for each paper.</span></span></label>
    </div>
    <div class="acts">
      {#if status}<span class="small" role="status">{status}</span>{/if}
      <button class="btn primary" disabled={busy || !inDesktopApp} title={inDesktopApp ? "" : "Needs the desktop app"} onclick={save}>{busy ? "Saving…" : combined ? "Save PDF" : "Save zip"}</button>
    </div>
    {#if error}<p class="small error" role="alert">{error}</p>{/if}
  </Modal>
{/if}

<style>
  .as { display: grid; gap: 0.4rem; margin: 0.6rem 0; }
  .as label { display: flex; gap: 0.55rem; align-items: start; padding: 0.55rem 0.7rem; border: 1px solid var(--border); border-radius: var(--radius-sm); cursor: var(--cur-pointer, pointer); }
  .as label.on { border-color: var(--accent); }
  .as input { margin-top: 0.2rem; }
  .acts { display: flex; justify-content: flex-end; align-items: center; gap: 0.6rem; }
  .error { color: var(--danger); }
</style>
