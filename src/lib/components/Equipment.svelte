<script lang="ts">
  import { recall, remember } from "$lib/lastSeen";
  import { keep } from "$lib/keep";
  import { offerUndo } from "$lib/saveStatus.svelte";
  import SaveStatus from "./SaveStatus.svelte";
  import BackButton from "./BackButton.svelte";
  import Select from "./Select.svelte";
  import { clean } from "$lib/numeric";
  import SectionIcon from "./SectionIcon.svelte";
  import ImportButton from "./ImportButton.svelte";
  import { Trash2 } from "@lucide/svelte";
  import PageInfo from "./PageInfo.svelte";
  // Equipment lists: the gear each department needs, with quantities, vendors
  // and rental dates. Start from the breakdown or type rows by hand.
  import { remote } from "$lib/remote.svelte";
  import { prefs } from "$lib/prefs.svelte";
  import { api, errorText } from "$lib/api";
  import type { CategoryStyle, EquipmentItem, EquipmentPatch } from "$lib/types";
  import Cell from "./Cell.svelte";
  import { formatMoney } from "$lib/money";
  import { readPlan } from "$lib/overhead";
  import PdfButton from "./PdfButton.svelte";

  let { palette, onback, costs = false, readOnly = false }: {
    palette: CategoryStyle[];
    onback: () => void;
    readOnly?: boolean;
    /** The "Equipment costs" pro tool is on: rates, days, and totals. */
    costs?: boolean;
  } = $props();

  let items = $state<EquipmentItem[]>(recall("equipment", []));
  $effect(() => remember("equipment", $state.snapshot(items)));
  /** Pickup and return: for gear that's rented or checked out (a film school's gear room). */
  const dates = $derived(costs || prefs.rentalDates);
  let error = $state("");
  let notice = $state("");
  let draft = $state<EquipmentPatch>({ department: "", name: "", quantity: "1" });

  const DEPARTMENTS = ["Camera", "Grip and electric", "Sound", "Art", "Wardrobe", "Makeup and hair", "Special effects", "Transport", "Production"];
  // Departments from the list, plus any already in use (from imports or older lists).
  const deptOptions = $derived([...new Set([...DEPARTMENTS, ...items.map((i) => i.department.trim()).filter(Boolean)])].map((d) => ({ value: d, label: d })));
  /** Which department usually supplies each breakdown category. */
  const SUPPLIER: Record<string, string> = {
    props: "Art", wardrobe: "Wardrobe", makeup_hair: "Makeup and hair", special_effects: "Special effects",
    vehicles_animals: "Transport", special_equipment: "Grip and electric", sound_music: "Sound", stunts: "Production",
  };

  async function run(p: Promise<EquipmentItem[]>) {
    try {
      items = keep(items, await p);
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  // Everything tagged in the breakdown comes onto the list by itself, each
  // under the department that usually supplies it (rows you delete stay gone).
  async function autoFill() {
    let added = 0;
    for (const c of categories.filter((c) => SUPPLIER[c.id] && c.id !== "stunts")) {
      const r = await api.equipmentFromBreakdown(c.id, SUPPLIER[c.id] ?? "Production");
      items = r.items;
      added += r.added;
    }
    if (added) notice = `Added ${added} ${added === 1 ? "item" : "items"} from the breakdown, each under its usual department.`;
  }

  // Breakdown items come in once each time the page opens, not again on
  // every change from another computer (each pass writes and re-syncs).
  let filled = false;
  $effect(() => {
    void remote.settled; // reload after changes from another computer
    void run(api.equipment()).then(() => {
      if (readOnly || filled) return;
      filled = true;
      autoFill().catch(() => {});
    });
    api.unusedElements().then((u) => (unused = new Set(u)), () => {});
    api.overheads().then((list) => {
      const m = new Map<string, number>();
      for (const o of list) for (const g of readPlan(o.plan).gear) if (g.equipment) m.set(g.equipment, (m.get(g.equipment) ?? 0) + 1);
      onOverheads = m;
    }, () => {});
  });
  /** Equipment rows placed on overheads, and on how many. */
  let onOverheads = $state<Map<string, number>>(new Map());
  // Rows whose breakdown element no script tags any more.
  let unused = $state<Set<string>>(new Set());

  const groups = $derived.by(() => {
    const out: Array<{ department: string; items: EquipmentItem[] }> = [];
    for (const i of items) {
      const d = i.department.trim() || "Other";
      let g = out.find((x) => x.department === d);
      if (!g) out.push((g = { department: d, items: [] }));
      g.items.push(i);
    }
    return out;
  });
  const sum = (list: EquipmentItem[]) => list.reduce((t, i) => t + (i.total_cents ?? 0), 0);
  const categories = $derived(palette.filter((c) => c.id !== "cast" && c.id !== "production_notes"));

  async function add(e: SubmitEvent) {
    e.preventDefault();
    await run(api.addEquipment(draft));
    if (!error) draft = { department: draft.department, name: "", quantity: "1" };
  }

  function save(i: EquipmentItem, patch: EquipmentPatch) {
    void run(api.updateEquipment(i.id, patch));
  }
</script>

<div class="view">
  <header class="bar">
    <BackButton {onback} />
    <SectionIcon page="equipment" />
    <h2>Equipment</h2>
    <PageInfo title="About the Equipment List"><p>Everything each department brings, borrows, or rents. Turn on pickup and return dates for gear you check out or rent.</p>{#if costs}<p>Totals are rate × quantity × days needed: pickup to return, or every shoot day if those are empty.</p>{/if}</PageInfo>
    <ImportButton kind="equipment" name="Equipment" ondone={() => run(api.equipment())} />
    <SaveStatus />
    <PdfButton sheet={{ table: "equipment", name: "Equipment" }} name="Equipment list" title="Save the equipment list as a PDF" write={(path, paper) => api.exportEquipmentPdf(path, paper)} />
  </header>
  {#if costs && items.length}<p class="grand"><span>Equipment total</span> <strong>{formatMoney(sum(items))}</strong></p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <div class="card tools">
    <form class="add" onsubmit={add}>
      <Select label="New item's department" placeholder="Department" value={draft.department ?? ""} options={deptOptions} onchange={(v) => (draft.department = v)} />
      <input class="field" bind:value={draft.name} placeholder="Item, e.g. Boom pole" aria-label="New item's name" />
      <input class="field qty" inputmode="numeric" bind:value={draft.quantity} oninput={(e) => (draft.quantity = clean("whole", e.currentTarget.value))} placeholder="Qty" aria-label="New item's quantity" />
      <button class="btn primary" type="submit" disabled={!draft.name?.trim()}>Add</button>
    </form>
    {#if !costs}
      <label class="small dates-toggle"><input type="checkbox" bind:checked={prefs.rentalDates} onchange={() => prefs.apply()} /> Pickup and return dates</label>
    {/if}
    <p class="small muted fill">Props, wardrobe, and other things tagged in the breakdown show up here by themselves. Renaming one here renames its tag everywhere.
      {#if notice}<span class="ok" role="status">{notice}</span>{/if}</p>
  </div>

  {#if items.length === 0}
    <div class="card empty"><p class="muted">No equipment yet. Add items above, or pull in props, wardrobe, and more from the breakdown.</p></div>
  {/if}

  {#each groups as g (g.department)}
    <section class="card group">
      <h3>{g.department} <span class="muted small">{g.items.length}</span>{#if costs}<span class="dept-total">{formatMoney(sum(g.items))}</span>{/if}</h3>
      <table>
        <thead><tr><th>Item</th><th>Qty</th><th>Vendor</th>{#if dates}<th>Pickup</th><th>Return</th>{/if}{#if costs}<th>Rate</th><th>Days</th><th class="num">Total</th>{/if}<th>Notes</th><th></th></tr></thead>
        <tbody>
          {#each g.items as i (i.id)}
            <tr data-pin="equipment:{i.id}" data-pin-label="{i.name || 'Equipment item'}">
              <td class="strong"><Cell value={i.name} label="Item name" onsave={(v) => save(i, { name: v })} />{#if i.element && unused.has(i.element)}<span class="from gone" title="This is no longer in the script: the words were changed or the scene was cut. Check you still need it.">not in script</span>{:else if i.element}<span class="from" title="Added from the script breakdown">from script</span>{/if}{#if onOverheads.get(i.id)}<span class="from" title="Placed on {onOverheads.get(i.id)} overhead{onOverheads.get(i.id) === 1 ? '' : 's'}">on overhead</span>{/if}</td>
              <td><Cell value={i.quantity} numeric="whole" label="Quantity of {i.name}" width="3.5rem" onsave={(v) => save(i, { quantity: v })} /></td>
              <td><Cell value={i.vendor} placeholder="Where from" label="Vendor of {i.name}" onsave={(v) => save(i, { vendor: v })} /></td>
              {#if dates}
              <td><Cell type="date" value={i.pickup} label="Pickup date of {i.name}" onsave={(v) => save(i, { pickup: v })} /></td>
              <td><Cell type="date" value={i.return_date} label="Return date of {i.name}" onsave={(v) => save(i, { return_date: v })} /></td>
              {/if}
              {#if costs}
                <td class="rate">
                  <Cell value={i.rate} numeric="money" placeholder="Rate" label="Rate for {i.name}" width="4.5rem" onsave={(v) => save(i, { rate: v })} />
                  <Select class="per" value={i.rate_per} label="What the rate for {i.name} is per" onchange={(v) => save(i, { rate_per: v as EquipmentItem["rate_per"] })}
                    options={[{ value: "day", label: "/ day" }, { value: "week", label: "/ week" }, { value: "flat", label: "flat" }]} />
                </td>
                <td class="muted" title={i.pickup && i.return_date ? "Pickup to return" : "Every shoot day"}>{i.days ?? "–"}</td>
                {#if i.rate}
                  <td class="num strong-num">{i.total_cents === null ? "" : formatMoney(i.total_cents)}</td>
                {:else}
                  <td class="num" title="No rate: type the total cost instead"><Cell value={i.cost} numeric="money" placeholder="Cost" label="Cost of {i.name}" width="5rem" onsave={(v) => save(i, { cost: v })} /></td>
                {/if}
              {/if}
              <td><Cell value={i.notes} placeholder="Notes" label="Notes for {i.name}" onsave={(v) => save(i, { notes: v })} /></td>
              <td><button class="btn ghost small quiet" aria-label="Remove {i.name}" onclick={async () => { await run(api.removeEquipment(i.id)); if (!error) offerUndo(i.name, () => run(api.equipment())); }}><Trash2 size={15} /></button></td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/each}
</div>

<style>
  .view { min-height: var(--pane-h, 100vh); padding-bottom: 3rem; }
  .error { color: var(--danger); max-width: var(--page); margin: 0.5rem auto; padding: 0 1.2rem; }
  .tools, .empty, .group { max-width: var(--page); margin: 1rem auto 0; padding: var(--pad-tight); }
  .tools { display: grid; gap: 0.7rem; }
  .add { display: grid; grid-template-columns: 1fr 2fr 5rem auto; gap: 0.5rem; }
  .fill { display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; }
  .fill :global(.select) { width: auto; }
  .ok { color: var(--good); font-weight: 600; }
  .group { overflow-x: auto; }
  h3 { font-size: 0.98rem; margin-bottom: 0.4rem; }
  table { width: 100%; border-collapse: collapse; font-size: 0.88rem; }
  th { text-align: left; font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.06em; color: var(--ink-3); padding: 0.35rem; border-bottom: 2px solid var(--border); }
  td { padding: 0.1rem 0.15rem; border-bottom: 1px solid var(--border); vertical-align: middle; }
  .strong { font-weight: 700; }
  .from { font-size: 0.68rem; font-weight: 600; color: var(--ink-3); margin-left: 0.4rem; white-space: nowrap; }
  .from.gone { color: color-mix(in srgb, #d18700 70%, var(--ink)); }
  td.strong { display: flex; align-items: center; }
  .small { font-size: 0.8rem; }
  .btn.small { padding: 0.2rem 0.5rem; font-size: 0.8rem; }
  .dept-total { float: right; font-weight: 700; }
  .grand { max-width: var(--page); margin: 0.6rem auto 0; padding: 0 1.2rem; display: flex; justify-content: flex-end; gap: 0.6rem; font-size: 1rem; }
  td.rate { display: flex; align-items: center; gap: 0.2rem; }
  .rate :global(.select.per) { border: 0; padding: 0.2rem 0.3rem; background: transparent; font: inherit; font-size: 0.8rem; color: var(--ink-2); }
  .num { text-align: right; font-variant-numeric: tabular-nums; }
  .strong-num { font-weight: 700; padding-right: 0.5rem; }
</style>
