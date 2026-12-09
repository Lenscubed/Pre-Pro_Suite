<script lang="ts">
  import { onScreen } from "$lib/onScreen";
  import SaveStatus from "./SaveStatus.svelte";
  import FilmTerm from "./FilmTerm.svelte";
  import { pageName } from "$lib/words";
  import BackButton from "./BackButton.svelte";
  import SectionIcon from "./SectionIcon.svelte";
  import PageInfo from "./PageInfo.svelte";
  // Day out of days: which shoot days each cast member works, worked out
  // from the stripboard. People can mark travel, hold, and drop days.
  import { remote } from "$lib/remote.svelte";
  import { api, errorText } from "$lib/api";
  import { CODE_NAMES, MARK_CODE, WORK_CODES } from "$lib/dood";
  import type { DayOutOfDays, DoodMark, DoodRow } from "$lib/types";
  import PdfButton from "./PdfButton.svelte";

  let { readOnly = false, onback, onstripboard }: { readOnly?: boolean; onback: () => void; onstripboard: () => void } = $props();

  let dood = $state<DayOutOfDays | null>(null);
  let error = $state("");
  /** The cell whose mark menu is open: "<row index>:<day index>". */
  let menu = $state("");

  async function run(p: Promise<DayOutOfDays>) {
    try {
      dood = await p;
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  $effect(() => {
    void remote.settled; // reload after changes from another computer
    void run(api.dayOutOfDays());
  });

  function mark(r: DoodRow, day: string, m: DoodMark | null) {
    menu = "";
    void run(api.setDoodMark(day, r.element, r.character, m));
  }

  function short(date: string): string {
    const [y, m, d] = date.split("-").map(Number);
    if (!y || !m || !d) return date ? date : "No date";
    return new Date(y, m - 1, d).toLocaleDateString(undefined, { month: "short", day: "numeric" });
  }

  function kind(code: string): string {
    if (WORK_CODES.includes(code)) return "work";
    if (code === "T") return "travel";
    if (code === "H" || code === "D") return "hold";
    return "";
  }

  const OPTIONS: Array<{ mark: DoodMark | null; label: string }> = [
    { mark: "travel", label: "Travel (T)" },
    { mark: "hold", label: "Hold (H)" },
    { mark: "drop", label: "Drop until needed (D)" },
    { mark: null, label: "Clear" },
  ];

  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape") menu = "";
  }
</script>

<svelte:window onkeydown={onkey} />

<div class="view">
  <header class="bar">
    <BackButton {onback} />
    <SectionIcon page="day_out_of_days" />
    <h2>{pageName("day_out_of_days")}<FilmTerm page="day_out_of_days" /></h2>
    <PageInfo page="day_out_of_days" />
    <SaveStatus />
    <PdfButton name="Day out of days" title="Save the day out of days as a PDF" write={(path, paper) => api.exportDoodPdf(path, paper)} />
  </header>


  <ul class="legend small" aria-label="What the codes mean">
    {#each Object.entries(CODE_NAMES) as [code, name] (code)}
      <li><span class="code {kind(code)}">{code}</span> {name}</li>
    {/each}
  </ul>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if dood && !dood.days.length}
    <div class="empty card">
      <p><strong>No shoot days yet.</strong></p>
      <p class="muted small">Add shoot days and drag scenes onto them in the stripboard. This chart fills in from there.</p>
      <button class="btn" onclick={onstripboard}>Open the stripboard</button>
    </div>
  {:else if dood}
    <div class="scroll card">
      <table>
        <thead>
          <tr>
            <th class="sticky n" scope="col">#</th>
            <th class="sticky who" scope="col">Character</th>
            {#each dood.days as d, i (d.id)}
              <th scope="col" class="day"><span>{d.label}</span><span class="muted">{short(d.date)}</span></th>
            {/each}
            <th scope="col" title="Days they work">Work</th>
            <th scope="col" title="Days held: paid but not shooting">Hold</th>
            <th scope="col">Travel</th>
            <th scope="col" title="Work, hold, and travel days together">Total</th>
            <th scope="col">Start</th>
            <th scope="col">Finish</th>
          </tr>
        </thead>
        <tbody>
          {#each dood.rows as r, ri (r.element ?? r.character)}
            <tr>
              <td class="sticky n">{r.number ?? ""}</td>
              <th class="sticky who" scope="row">
                <strong>{r.character}</strong>
                {#if r.actor}<span class="muted small">{r.actor}</span>{/if}
              </th>
              {#each r.cells as c, di (dood.days[di].id)}
                {@const key = `${ri}:${di}`}
                <td class="cell {kind(c)}">
                  {#if WORK_CODES.includes(c) || readOnly}
                    <span title={CODE_NAMES[c] ?? ""}>{c}</span>
                  {:else}
                    <button class="mark" aria-haspopup="menu" aria-expanded={menu === key}
                      aria-label="{r.character}, {dood.days[di]?.label ?? `day ${di + 1}`}: {c ? CODE_NAMES[c] : 'not needed'}. Change"
                      onclick={() => (menu = menu === key ? "" : key)}>{c || "·"}</button>
                    {#if menu === key}
                      <div class="menu card" role="menu" use:onScreen>
                        {#each OPTIONS as o (o.label)}
                          {#if o.mark !== null || c}
                            <button role="menuitem" class:on={o.mark !== null && MARK_CODE[o.mark] === c}
                              onclick={() => mark(r, dood!.days[di].id, o.mark)}>{o.label}</button>
                          {/if}
                        {/each}
                      </div>
                    {/if}
                  {/if}
                </td>
              {/each}
              <td class="num">{r.work}</td>
              <td class="num">{r.hold}</td>
              <td class="num">{r.travel}</td>
              <td class="num"><strong>{r.total}</strong></td>
              <td class="date">{r.start ? short(r.start) : ""}</td>
              <td class="date">{r.finish ? short(r.finish) : ""}</td>
            </tr>
          {:else}
            <tr><td colspan={dood.days.length + 8} class="muted">No cast yet. Tag characters as cast in the script, or add them to the cast list.</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
    {#if readOnly}<p class="small muted">You can view this chart; your access doesn't include changing the schedule.</p>{/if}
  {/if}
</div>

<style>
  .view { padding: 0 0 3rem; display: grid; gap: 0.9rem; max-width: 100%; }
  .view > :global(:not(.bar)) { margin-inline: 2rem; }
  .link-btn { background: none; border: 0; padding: 0; font: inherit; color: var(--accent); text-decoration: underline; cursor: var(--cur-pointer, pointer); }
  .legend { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: 0.3rem 1rem; }
  .legend li { display: flex; gap: 0.35rem; align-items: center; }
  .code { display: inline-block; min-width: 2.2rem; text-align: center; font-weight: 700; border-radius: 4px; padding: 0.05rem 0.25rem; border: 1px solid var(--border); }
  .work { background: color-mix(in srgb, var(--ink, #222) 12%, transparent); }
  .hold { background: color-mix(in srgb, #f5a524 22%, transparent); }
  .travel { background: color-mix(in srgb, #3e63dd 18%, transparent); }
  .scroll { overflow: auto; padding: 0; max-height: 70vh; }
  table { border-collapse: separate; border-spacing: 0; font-size: 0.88rem; }
  th, td { border-bottom: 1px solid var(--border); border-right: 1px solid var(--border); padding: 0.35rem 0.45rem; text-align: center; white-space: nowrap; }
  thead th { position: sticky; top: 0; background: var(--surface, #fff); z-index: 2; font-size: 0.75rem; text-transform: uppercase; letter-spacing: 0.03em; }
  .day span { display: block; }
  .day .muted { text-transform: none; font-weight: 400; }
  .sticky { position: sticky; background: var(--surface, #fff); z-index: 1; }
  thead .sticky { z-index: 3; }
  .n { left: 0; min-width: 2rem; }
  .who { left: 2rem; text-align: left; min-width: 9rem; }
  .who span { display: block; font-weight: 400; }
  .cell { position: relative; font-weight: 700; min-width: 2.6rem; }
  .mark { background: none; border: 0; width: 100%; font: inherit; font-weight: 700; color: inherit; cursor: var(--cur-pointer, pointer); padding: 0.1rem; border-radius: 4px; }
  .mark:hover, .mark:focus-visible { outline: 2px solid var(--accent); }
  .menu { position: absolute; top: 100%; left: 0; z-index: 5; display: grid; padding: 0.3rem; gap: 0.1rem; min-width: 11rem; text-align: left; }
  .menu button { background: none; border: 0; text-align: left; padding: 0.35rem 0.5rem; font: inherit; font-weight: 500; cursor: var(--cur-pointer, pointer); border-radius: 4px; color: inherit; }
  .menu button:hover, .menu button:focus-visible { background: color-mix(in srgb, var(--accent) 14%, transparent); }
  .menu .on { font-weight: 700; }
  .num { font-variant-numeric: tabular-nums; }
  .date { font-size: 0.82rem; }
  .empty { display: grid; gap: 0.5rem; justify-items: start; padding: 1.2rem; }
  .empty p { margin: 0; }
  .error { color: var(--danger); font-weight: 600; }
</style>
