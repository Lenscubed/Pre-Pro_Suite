<script lang="ts">
  import SaveStatus from "./SaveStatus.svelte";
  import BackButton from "./BackButton.svelte";
  import Select from "./Select.svelte";
  import SectionIcon from "./SectionIcon.svelte";
  import PageInfo from "./PageInfo.svelte";
  // Actor time sheets (advanced tool, union paperwork): one per shoot day,
  // laid out like SAG-AFTRA's Exhibit G. Who works and their planned call
  // come from the call sheet, and W/S/F from the day out of days; people
  // type the actual times. The app only counts meal penalties from them.
  import { remote } from "$lib/remote.svelte";
  import { api, errorText } from "$lib/api";
  import { dayLabel, shortDate } from "$lib/strips";
  import type { ActorTimes, ActorTimesPatch, BoardDay, ExhibitG } from "$lib/types";
  import Cell from "./Cell.svelte";
  import PdfButton from "./PdfButton.svelte";

  let { readOnly = false, onback, onstripboard }: { readOnly?: boolean; onback: () => void; onstripboard: () => void } = $props();

  let days = $state<BoardDay[]>([]);
  let dayId = $state("");
  let sheet = $state<ExhibitG | null>(null);
  let error = $state("");

  async function run(p: Promise<ExhibitG>) {
    try {
      sheet = await p;
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  $effect(() => {
    void remote.settled;
    api
      .board()
      .then((b) => {
        days = b.days;
        if ((!dayId || !b.days.some((d) => d.id === dayId)) && b.days.length) {
          const today = new Date().toISOString().slice(0, 10);
          const past = b.days.filter((d) => d.date && d.date <= today);
          dayId = (b.days.find((d) => d.date === today) ?? past.at(-1) ?? b.days[0]).id;
        }
      })
      .catch((e) => (error = errorText(e)));
  });

  $effect(() => {
    void remote.settled;
    if (dayId) void run(api.exhibitG(dayId));
  });

  const COLS: Array<{ key: keyof ActorTimesPatch; label: string; hint: string; group: string }> = [
    { key: "makeup_in", label: "In", hint: "Reported to makeup or wardrobe", group: "Makeup / wardrobe" },
    { key: "on_set", label: "On set", hint: "Reported on set", group: "Set" },
    { key: "meal1_out", label: "Out", hint: "First meal started", group: "1st meal" },
    { key: "meal1_in", label: "In", hint: "First meal ended", group: "1st meal" },
    { key: "meal2_out", label: "Out", hint: "Second meal started", group: "2nd meal" },
    { key: "meal2_in", label: "In", hint: "Second meal ended", group: "2nd meal" },
    { key: "dismissed", label: "Dismissed", hint: "Dismissed on set", group: "Set" },
    { key: "makeup_out", label: "Out", hint: "Out of makeup or wardrobe", group: "Makeup / wardrobe" },
    { key: "stunt", label: "Stunt", hint: "A stunt adjustment, if any", group: "" },
    { key: "outfits", label: "Outfits", hint: "How many outfits they wore", group: "" },
  ];

  const STATUS: Record<string, string> = {
    SW: "Starts work today", W: "Works", WF: "Finishes work today", SWF: "Starts and finishes today",
    PW: "Picked up again today", PWF: "Picked up and finishes today", H: "On hold (paid, not shooting)",
  };

  function set(r: ActorTimes, key: keyof ActorTimesPatch, v: string) {
    if (sheet) void run(api.setActorTimes(sheet.day, r.element, r.character, { [key]: v }));
  }

  const label = (s: ExhibitG) => dayLabel({ second_unit: s.second_unit, number: s.day_number });
</script>

<div class="view">
  <header class="bar">
    <BackButton {onback} />
    <SectionIcon page="exhibit_g" />
    <h2>Actor Time Sheets</h2>
    <PageInfo page="exhibit_g" />
    {#if days.length}
      <Select class="day-pick" bind:value={dayId} label="Shoot day" options={days.map((d) => ({ value: d.id, label: `${dayLabel(d)}${shortDate(d.date) ? ` · ${shortDate(d.date)}` : ""}` }))} />
    {/if}
    {#if sheet}
      <SaveStatus />
    <PdfButton date={sheet.date} name={`Actor time sheet - ${label(sheet)}`} title="Save this day's time sheet as a PDF, with a column for each actor to sign"
        write={(path, paper) => api.exportExhibitGPdf(sheet!.day, path, paper)} />
    {/if}
  </header>
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if !days.length}
    <div class="card empty">
      <p><b>No shoot days yet.</b> Plan your days on the stripboard first; each day gets its own time sheet.</p>
      <button class="btn primary" onclick={onstripboard}>Open the stripboard</button>
    </div>
  {:else if sheet}
    <article class="card sheet" aria-label="Actor time sheet">
      <header class="top">
        <div>
          <p class="eyebrow">{sheet.production}</p>
          <h1>{label(sheet)} <span class="muted">of {sheet.day_count}</span></h1>
        </div>
        <div class="right">
          <p class="date">{shortDate(sheet.date) ?? "Date not set"}</p>
          <p class="pen" class:bad={sheet.penalties > 0}>{sheet.penalties} meal penalt{sheet.penalties === 1 ? "y" : "ies"}</p>
        </div>
      </header>

      {#if sheet.rows.length === 0}
        <p class="muted">Nobody from the cast works on this day. <button class="link" onclick={onstripboard}>Schedule scenes on the stripboard.</button></p>
      {:else}
        <div class="scroll">
          <table>
            <thead>
              <tr class="groups">
                <th colspan="4"></th>
                <th colspan="2">Makeup / wardrobe</th>
                <th colspan="2">Set</th>
                <th colspan="2">1st meal</th>
                <th colspan="2">2nd meal</th>
                <th colspan="3"></th>
              </tr>
              <tr>
                <th>Character</th><th>Actor</th><th title="Start, work, finish, or hold, from the day out of days">W/S/F</th><th>Called</th>
                <th title="Reported to makeup or wardrobe">In</th><th title="Out of makeup or wardrobe">Out</th>
                <th title="Reported on set">In</th><th title="Dismissed on set">Out</th>
                <th>Out</th><th>In</th><th>Out</th><th>In</th>
                <th>Stunt</th><th>Outfits</th><th title="Meal penalties from the times typed here">Meal pen.</th>
              </tr>
            </thead>
            <tbody>
              {#each sheet.rows as r (r.character)}
                {@const cols = [COLS[0], COLS[7], COLS[1], COLS[6], COLS[2], COLS[3], COLS[4], COLS[5], COLS[8], COLS[9]]}
                <tr>
                  <td class="strong">{r.number ? `${r.number}. ` : ""}{r.character}</td>
                  <td>{r.actor || "—"}</td>
                  <td class="code" title={STATUS[r.status] ?? ""}>{r.status || "—"}</td>
                  <td class="muted nowrap">{r.called || "—"}</td>
                  {#each cols as c (c.key)}
                    <td class="t">{#if readOnly}{r[c.key] || "—"}{:else}<Cell value={r[c.key]} label="{r.character}: {c.hint}" placeholder="—" onsave={(v) => set(r, c.key, v)} />{/if}</td>
                  {/each}
                  <td class="code" class:bad={(r.penalties ?? 0) > 0}>{r.penalties ?? "—"}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        <p class="small muted">Meal penalties count each half hour a meal is late: the first meal is due 6 hours after their first call, the next 6 hours after the last one ended. This is the basic rule; check your union agreement for yours. The PDF adds a column for each actor to sign.</p>
      {/if}
    </article>
  {/if}
</div>

<style>
  .view { min-height: var(--pane-h, 100vh); }
  :global(.select.day-pick) { width: auto; }
  .error { color: var(--danger); max-width: var(--page); margin: 0.5rem auto; padding: 0 1.2rem; }
  .empty { max-width: 64rem; margin: 1rem auto; padding: 1.4rem; display: grid; gap: 0.8rem; justify-items: start; }
  .sheet { max-width: var(--page); margin: 1rem auto 3rem; padding: var(--pad-card); display: grid; gap: 1rem; }
  .top { display: flex; justify-content: space-between; align-items: end; border-bottom: 3px solid var(--ink); padding-bottom: 0.5rem; }
  .right { text-align: right; }
  .eyebrow { font-size: 0.75rem; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase; color: var(--ink-3); }
  h1 { font-size: 1.8rem; }
  .date { font-weight: 600; margin: 0; }
  .pen { margin: 0.2rem 0 0; font-weight: 700; }
  .bad { color: var(--danger); }
  .link { border: 0; background: none; color: var(--accent); font-weight: 600; cursor: var(--cur-pointer, pointer); padding: 0; font-size: 0.82rem; }
  .scroll { overflow-x: auto; }
  table { width: 100%; border-collapse: collapse; font-size: 0.86rem; }
  th { text-align: left; font-size: 0.68rem; text-transform: uppercase; letter-spacing: 0.05em; color: var(--ink-3); padding: 0.3rem; border-bottom: 2px solid var(--border); white-space: nowrap; }
  .groups th { border-bottom: 0; text-align: center; color: var(--ink-2, var(--ink-3)); }
  .groups th:not(:empty) { border-bottom: 1px solid var(--border); }
  td { padding: 0.2rem 0.3rem; border-bottom: 1px solid var(--border); vertical-align: middle; }
  td.t { min-width: 5.2rem; }
  .strong { font-weight: 700; white-space: nowrap; }
  .code { font-weight: 700; text-align: center; }
  .nowrap { white-space: nowrap; }
  .small { font-size: 0.8rem; margin: 0; }
</style>
