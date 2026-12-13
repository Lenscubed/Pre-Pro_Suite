<script lang="ts">
  import { recall, remember } from "$lib/lastSeen";
  import { keep } from "$lib/keep";
  import { offerUndo } from "$lib/saveStatus.svelte";
  import { suggest } from "$lib/suggest";
  import SaveStatus from "./SaveStatus.svelte";
  import BackButton from "./BackButton.svelte";
  import SectionIcon from "./SectionIcon.svelte";
  import ImportButton from "./ImportButton.svelte";
  import SheetButton from "./SheetButton.svelte";
  import { Trash2 } from "@lucide/svelte";
  import PageInfo from "./PageInfo.svelte";
  // Cast, crew, and locations: the contact details and real places that call
  // sheets need. Characters and sets come from the script; people fill in the rest.
  import { remote } from "$lib/remote.svelte";
  import { proOn } from "$lib/pro";
  import { proState } from "$lib/proState.svelte";
  import { api, errorText } from "$lib/api";
  import { tidyName } from "$lib/tidyName";
  import LocationLookup from "./LocationLookup.svelte";
  import DragHandle from "./DragHandle.svelte";
  import { RowDrag, moved } from "$lib/rowDrag.svelte";
  import type { CastMember, CrewMember, CrewPatch, Location } from "$lib/types";
  import Cell from "./Cell.svelte";
  import PictureButton from "./PictureButton.svelte";
  import PdfButton from "./PdfButton.svelte";
  import RolePicker from "./RolePicker.svelte";
  import Select from "./Select.svelte";
  import { DEPARTMENTS, findRole } from "$lib/roles";
  import ProductionDetails from "./ProductionDetails.svelte";

  let { tab = "cast", focus = "", onback }: {
    tab?: "cast" | "crew" | "locations";
    /** A name or set to scroll to and flash, from "Fix in" on Things to Check. */
    focus?: string;
    onback: () => void;
  } = $props();
  // Rest and hours warnings (pro tool) need to know who's a minor.
  const minors = $derived(proOn(proState.pro, "rest_warnings"));
  const packets = $derived(proOn(proState.pro, "location_packets"));

  let current = $state<"cast" | "crew" | "locations">("cast");
  let cast = $state<CastMember[]>(recall("people.cast", []));
  let crew = $state<CrewMember[]>(recall("people.crew", []));
  let locations = $state<Location[]>(recall("people.locations", []));
  $effect(() => {
    remember("people.cast", $state.snapshot(cast));
    remember("people.crew", $state.snapshot(crew));
    remember("people.locations", $state.snapshot(locations));
  });
  let error = $state("");
  let draft = $state<CrewPatch>({ name: "", role: "", department: "" });

  $effect(() => {
    current = tab;
  });

  async function load<T>(p: Promise<T>, set: (v: T) => void) {
    try {
      set(await p);
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  $effect(() => {
    void remote.settled; // reload after changes from another computer
    void load(api.castList(), (v) => (cast = keep(cast, v)));
    void load(api.crew(), (v) => (crew = keep(crew, v)));
    void load(api.locations(), (v) => (locations = keep(locations, v)));
  });

  // Scroll to the row "Fix in" asked for, once the rows are there.
  let focused = $state("");
  $effect(() => {
    const want = focus.trim().toLowerCase();
    if (!want || focused === want || !(cast.length || locations.length)) return;
    const row = [...document.querySelectorAll<HTMLElement>("tr[data-name]")].find((r) => r.dataset.name === want);
    if (!row) return;
    focused = want;
    row.scrollIntoView({ block: "center", behavior: "smooth" });
    row.classList.add("flash");
    setTimeout(() => row.classList.remove("flash"), 2000);
  });

  // Drag to reorder. Cast order is the cast ID numbers, so dragging renumbers.
  const castDrag = new RowDrag(() => cast.length, (a, b) => {
    cast = moved(cast, a, b);
    void load(api.reorderCast(cast.map((c) => c.element.id)), (x) => (cast = x));
  });
  /** Crew lines with each person's other jobs right under their first one,
   *  so someone who produces and directs is one name with two jobs. */
  const crewShown = $derived.by(() => {
    const out: Array<{ c: CrewMember; more: boolean }> = [];
    const key = (c: CrewMember) => c.name.trim().toLowerCase();
    for (const c of crew) {
      if (out.some((x) => key(x.c) && key(x.c) === key(c))) continue;
      out.push({ c, more: false });
      if (key(c)) for (const d of crew) if (d !== c && key(d) === key(c)) out.push({ c: d, more: true });
    }
    return out;
  });
  /** Every crew line of the same person as `c`. */
  const linesOf = (c: CrewMember) => crew.filter((x) => x.name.trim().toLowerCase() === c.name.trim().toLowerCase());
  /** A person's phone or email, from whichever of their jobs has it. */
  const personal = (c: CrewMember, k: "phone" | "email") => linesOf(c).map((x) => x[k]).find((v) => v.trim()) ?? "";
  /** A person's name, phone, or email: the same on all of their jobs. */
  async function updatePerson(c: CrewMember, patch: { name?: string; phone?: string; email?: string }) {
    for (const x of linesOf(c)) await load(api.updateCrew(x.id, patch), (v) => (crew = v));
  }
  const crewDrag = new RowDrag(() => crewShown.length, (a, b) => {
    crew = moved(crewShown.map((x) => x.c), a, b);
    void load(api.reorderCrew(crew.map((c) => c.id)), (x) => (crew = x));
  });
  const locDrag = new RowDrag(() => locations.length, (a, b) => {
    locations = moved(locations, a, b);
    void load(api.reorderLocations(locations.map((l) => l.set)), (x) => (locations = x));
  });

  function reloadAll() {
    void load(api.castList(), (v) => (cast = v));
    void load(api.crew(), (v) => (crew = v));
    void load(api.locations(), (v) => (locations = v));
  }

  /** Departments to pick from: the usual ones, plus any already in use. */
  const departments = $derived([...new Set([...DEPARTMENTS, ...crew.map((c) => c.department).filter(Boolean)])]);
  const deptOptions = $derived(departments.map((d) => ({ value: d, label: d })));
  /** A role from the list brings its department along. */
  function setDraftRole(role: string) {
    draft.role = role;
    const r = findRole(role);
    if (r) draft.department = r.department;
  }
  function setRole(c: CrewMember, role: string) {
    const r = findRole(role);
    void load(api.updateCrew(c.id, r ? { role, department: r.department } : { role }), (x) => (crew = x));
  }

  /** Everyone with contact details, for contact fields: pick one and their phone comes along. */
  const people = $derived([
    ...crew.map((c) => ({ name: c.name, phone: c.phone, email: c.email })),
    ...cast.filter((c) => c.actor.trim()).map((c) => ({ name: c.actor, phone: c.phone, email: c.email })),
  ]);
  const peopleNames = $derived([...new Set(people.map((p) => p.name.trim()).filter(Boolean))]);
  function setContact(l: Location, v: string) {
    const who = people.find((p) => p.name.trim().toLowerCase() === v.trim().toLowerCase() && p.phone.trim());
    const patch = who && !l.phone.trim() ? { contact: v, phone: who.phone } : { contact: v };
    void load(api.updateLocation(l.set, patch), (x) => (locations = x));
  }

  let newCast = $state("");
  async function addCast(e: SubmitEvent) {
    e.preventDefault();
    const name = tidyName("cast", newCast);
    if (!name) return;
    if (cast.some((c) => c.element.name.toLowerCase() === name.toLowerCase())) {
      error = `${name} is already on the cast list.`;
      return;
    }
    await load(api.addElement("cast", name).then(() => api.castList()), (v) => (cast = v));
    if (!error) newCast = "";
  }

  async function addCrew(e: SubmitEvent) {
    e.preventDefault();
    await load(api.addCrew(draft), (v) => (crew = v));
    if (!error) draft = { name: "", role: "", department: draft.department };
  }

  const tabs = [
    { id: "cast", label: "Cast", explain: "Characters from your script and the actors playing them. The cast number is how call sheets refer to each character; the biggest part is 1. Drag a row to renumber." },
    { id: "crew", label: "Crew", explain: "Everyone working behind the camera. Their department and role show on every call sheet, in the order you drag them into." },
    { id: "locations", label: "Locations", explain: "Each set from your script and the real place you'll film it. Call sheets list the address, parking, and nearest hospital." },
  ] as const;
</script>

<div class="view">
  <header class="bar">
    <BackButton {onback} />
    <SectionIcon page="people" />
    <h2>Cast, Crew, and Locations</h2>
    <PageInfo title="About {tabs.find((t) => t.id === current)?.label.toLowerCase()}"><p>{tabs.find((t) => t.id === current)?.explain}</p></PageInfo>
    <ImportButton kind={current} name={tabs.find((t) => t.id === current)?.label ?? "List"} ondone={reloadAll} />
    <ProductionDetails />
    {#if current === "locations" && !packets}
      <SheetButton table={current} name={tabs.find((t) => t.id === current)?.label ?? "List"} />
    {/if}
    {#if current !== "locations"}
      <SaveStatus />
    <PdfButton sheet={{ table: current, name: tabs.find((t) => t.id === current)?.label ?? "List" }} name="Contact sheet" title="Save the contact sheet: everyone's phone and email on one sheet, crew by department, then cast"
        write={(path, paper) => api.exportContactsPdf(path, paper)} />
    {/if}
    {#if packets && current === "locations"}
      <PdfButton sheet={{ table: current, name: "Locations" }} name="Location packets" what="location packets" title="Every location's details and photos, one section each, to hand out"
        write={(path, paper) => api.exportLocationPacketsPdf(null, path, paper)} />
    {/if}
  </header>
  <nav class="tabs" aria-label="Lists">
    {#each tabs as t}
      <button class:on={current === t.id} onclick={() => (current = t.id)}>{t.label}</button>
    {/each}
  </nav>
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <article class="card sheet" class:wide={packets && current === "locations"}>
    {#if current === "cast"}
      <form class="add cast-add" onsubmit={addCast}>
        <input class="field" bind:value={newCast} placeholder="Character" aria-label="New character's name" />
        <button class="btn primary" type="submit" disabled={!newCast.trim()}>Add</button>
      </form>
      {#if cast.length === 0}
        <p class="muted">No cast yet. Accept character names in your script, or add them above.</p>
      {:else}
        <table>
          <thead><tr><th class="g"></th><th class="n">#</th><th>Character</th><th>Actor</th><th>Phone</th><th>Email</th>{#if minors}<th title="Under 18, for the rest and hours warnings">Minor</th>{/if}<th>Scenes</th></tr></thead>
          <tbody>
            {#each cast as c, i (c.element.id)}
              <tr {...castDrag.row(i)} data-name={c.element.name.toLowerCase()}>
                <td class="g"><DragHandle drag={castDrag} index={i} label={c.element.name} /></td>
                <td class="n">
                  <Cell numeric="whole" value={c.number_fixed ? String(c.number) : ""} placeholder={String(c.number)} label="Cast number for {c.element.name}" width="3rem"
                    onsave={(v) => load(api.updateCast(c.element.id, { number: v }), (x) => (cast = x))} />
                </td>
                <td class="strong">{c.element.name}</td>
                <td><Cell value={c.actor} placeholder="Actor's name" label="Actor for {c.element.name}" onsave={(v) => load(api.updateCast(c.element.id, { actor: v }), (x) => (cast = x))} /></td>
                <td><Cell value={c.phone} check="phone" placeholder="Phone" label="Phone for {c.element.name}" onsave={(v) => load(api.updateCast(c.element.id, { phone: v }), (x) => (cast = x))} /></td>
                <td><Cell value={c.email} check="email" placeholder="Email" label="Email for {c.element.name}" onsave={(v) => load(api.updateCast(c.element.id, { email: v }), (x) => (cast = x))} /></td>
                {#if minors}<td class="minor"><input type="checkbox" checked={c.minor} aria-label="{c.element.name} is played by a minor" onchange={(e) => load(api.updateCast(c.element.id, { minor: e.currentTarget.checked }), (x) => (cast = x))} /></td>{/if}
                <td class="muted">{c.scenes.join(", ") || "—"}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    {:else if current === "crew"}
      <form class="add" onsubmit={addCrew}>
        <input class="field" bind:value={draft.name} placeholder="Name" aria-label="New crew member's name" />
        <RolePicker label="New crew member's role" value={draft.role ?? ""} onchange={setDraftRole} />
        <Select label="New crew member's department" placeholder="Department" value={draft.department ?? ""} options={deptOptions} onchange={(v) => (draft.department = v)} />
        <button class="btn primary" type="submit" disabled={!draft.name?.trim()}>Add</button>
      </form>
      {#if crew.length === 0}
        <p class="muted">No crew yet. Add people above.</p>
      {:else}
        <table>
          <thead><tr><th class="g"></th><th>Name</th><th>Role</th><th>Department</th><th>Phone</th><th>Email</th><th></th></tr></thead>
          <tbody>
            {#each crewShown as { c, more }, i (c.id)}
              <tr {...crewDrag.row(i)} class:more>
                <td class="g"><DragHandle drag={crewDrag} index={i} label={c.name} /></td>
                {#if more}
                  <td class="muted small also" title="Another job for {c.name}">Also</td>
                {:else}
                  <td class="strong"><Cell value={c.name} label="Name" onsave={(v) => updatePerson(c, { name: v })} /></td>
                {/if}
                <td><RolePicker compact label="Role of {c.name}" value={c.role} onchange={(r) => setRole(c, r)} /></td>
                <td><Select label="Department of {c.name}" placeholder="Department" value={c.department} options={deptOptions} onchange={(v) => load(api.updateCrew(c.id, { department: v }), (x) => (crew = x))} /></td>
                {#if more}
                  <td></td><td></td>
                {:else}
                  <td><Cell value={personal(c, "phone")} check="phone" placeholder="Phone" label="Phone of {c.name}" onsave={(v) => updatePerson(c, { phone: v })} /></td>
                  <td><Cell value={personal(c, "email")} check="email" placeholder="Email" label="Email of {c.name}" onsave={(v) => updatePerson(c, { email: v })} /></td>
                {/if}
                <td><button class="btn ghost small quiet" aria-label={more ? `Remove ${c.name}'s ${c.role || "other"} job` : `Remove ${c.name}`} onclick={async () => { await load(api.removeCrew(c.id), (x) => (crew = x)); if (!error) offerUndo(c.name, () => load(api.crew(), (x) => (crew = x))); }}><Trash2 size={15} /></button></td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    {:else}
      {#if locations.length === 0}
        <p class="muted">No sets yet. Import a script; each set in its scene headings appears here.</p>
      {:else}
        <table>
          <thead><tr><th class="g"></th><th>Set</th><th>Address</th><th>Contact</th><th>Phone</th><th>Parking</th><th>Nearest hospital</th>{#if packets}<th title="Your filming permit: number, status, or who issued it">Permit</th><th>Getting there</th><th>Map link</th>{/if}<th>Scenes</th></tr></thead>
          <tbody>
            {#each locations as l, i (l.set)}
              <tr {...locDrag.row(i)} data-name={l.set.toLowerCase()}>
                <td class="g"><DragHandle drag={locDrag} index={i} label={l.set} /></td>
                <td class="strong">{l.set} <PictureButton target="location:{l.set}" title={l.set} /></td>
                <td><div class="with-tool"><Cell value={l.address} placeholder="Where you'll film" label="Address of {l.set}" onsave={(v) => load(api.updateLocation(l.set, { address: v }), (x) => (locations = x))} /><LocationLookup kind="map" location={l} onchange={(x) => (locations = x)} /></div></td>
                <td><Cell value={l.contact} placeholder="Who to ask" label="Contact for {l.set}" options={peopleNames} onsave={(v) => setContact(l, v)} /></td>
                <td><Cell value={l.phone} check="phone" placeholder="Phone" label="Phone for {l.set}" onsave={(v) => load(api.updateLocation(l.set, { phone: v }), (x) => (locations = x))} /></td>
                <td><Cell value={l.parking} placeholder="Parking" label="Parking at {l.set}" onsave={(v) => load(api.updateLocation(l.set, { parking: v }), (x) => (locations = x))} /></td>
                <td><div class="with-tool"><Cell value={l.hospital} placeholder="Name and address" label="Nearest hospital to {l.set}" onsave={(v) => load(api.updateLocation(l.set, { hospital: v }), (x) => (locations = x))} /><LocationLookup kind="hospital" location={l} onchange={(x) => (locations = x)} /></div></td>
                {#if packets}
                  <td><Cell value={l.permit} placeholder="Permit number" label="Permit for {l.set}" onsave={(v) => load(api.updateLocation(l.set, { permit: v }), (x) => (locations = x))} /></td>
                  <td><Cell value={l.directions} placeholder="Gate, door, floor…" label="How to get into {l.set}" onsave={(v) => load(api.updateLocation(l.set, { directions: v }), (x) => (locations = x))} /></td>
                  <td><Cell value={l.map_link} placeholder="Paste a map link" label="Map link for {l.set}" onsave={(v) => load(api.updateLocation(l.set, { map_link: v }), (x) => (locations = x))} /></td>
                {/if}
                <td class="muted">{l.scenes.join(", ")}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    {/if}
  </article>
</div>

<style>
  :global(tr.flash) td { background: color-mix(in srgb, var(--accent) 18%, transparent); transition: background 0.6s ease; }
  .view { min-height: var(--pane-h, 100vh); }
  .tabs { display: flex; gap: 0.35rem; max-width: var(--page); margin: 1rem auto 0; padding: 0 1.2rem; }
  .tabs button { border: 1.5px solid var(--border); background: var(--surface); color: var(--ink); border-radius: 999px; padding: 0.3rem 0.85rem; font-weight: 600; font-size: 0.88rem; cursor: var(--cur-pointer, pointer); }
  .tabs button.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 14%, transparent); }
  .error { color: var(--danger); max-width: var(--page); margin: 0.5rem auto; padding: 0 1.2rem; }
  .sheet { max-width: var(--page); margin: 1rem auto 3rem; padding: var(--pad-card); overflow-x: auto; }
  .sheet.wide { max-width: min(110rem, calc(100vw - 2rem)); }
  table { width: 100%; border-collapse: collapse; font-size: 0.9rem; }
  th { text-align: left; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.06em; color: var(--ink-3); padding: 0.4rem; border-bottom: 2px solid var(--border); }
  td { padding: 0.15rem 0.2rem; border-bottom: 1px solid var(--border); vertical-align: middle; }
  .strong { font-weight: 700; padding-left: 0.4rem; }
  tr.more td { border-top: 0; }
  .also { padding-left: 1.2rem; }
  .n { width: 3.5rem; }
  .add { display: grid; grid-template-columns: 1fr 1fr 1fr auto; gap: 0.5rem; margin-bottom: 1rem; }
  .add.cast-add { grid-template-columns: minmax(0, 20rem) max-content; }
  .btn.small { padding: 0.2rem 0.5rem; font-size: 0.8rem; }
  .with-tool { display: flex; align-items: center; gap: 0.2rem; }
  .with-tool > :global(:first-child) { flex: 1; min-width: 0; }
  .g { width: 1.6rem; padding-left: 0; padding-right: 0; }
  tr:global(.dragging) { opacity: 0.4; }
  tr:global(.drop-before) td { box-shadow: inset 0 2px 0 var(--accent); }
  tr:global(.drop-after) td { box-shadow: inset 0 -2px 0 var(--accent); }
</style>
