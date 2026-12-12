<script lang="ts">
  import { recall, remember } from "$lib/lastSeen";
  import { keep } from "$lib/keep";
  import SaveStatus from "./SaveStatus.svelte";
  import BackButton from "./BackButton.svelte";
  import Select from "./Select.svelte";
  import SectionIcon from "./SectionIcon.svelte";
  import PageInfo from "./PageInfo.svelte";
  import Checks from "./Checks.svelte";
  // Call sheets: one per shoot day. Scenes, cast, locations, and what each
  // department needs are filled in from the rest of the project; people type
  // the call times, weather, and notes.
  import { remote } from "$lib/remote.svelte";
  import { api, errorText, inDesktopApp } from "$lib/api";
  import { STRIP_KINDS, dayLabel, formatPages, sceneNum, shortDate, stripKind } from "$lib/strips";
  import type { BoardDay, CallSheet, CallTimes, Clash } from "$lib/types";
  import DatePicker from "./DatePicker.svelte";
  import Modal from "./Modal.svelte";
  import OnlineConsent from "./OnlineConsent.svelte";
  import { CloudSun } from "@lucide/svelte";
  import { prefs } from "$lib/prefs.svelte";
  import { deviceTimeZone, locationPosition } from "$lib/geo";
  import { formatDuration, normalizeTime, parseDuration, PREP, SETUP, WRAP_OUT } from "$lib/dayPlan";
  import Cell from "./Cell.svelte";
  import PdfButton from "./PdfButton.svelte";
  import CommentButton from "./CommentButton.svelte";
  import RestWarnings from "./RestWarnings.svelte";
  import PublishBar from "./PublishBar.svelte";

  let { onback, onpeople, onstripboard, onfix }: {
    onback: () => void;
    onpeople: (tab: "cast" | "crew" | "locations") => void;
    onstripboard: () => void;
    /** "Fix in" on Things to Check, for problems fixed on another page. */
    onfix?: (c: Clash) => void;
  } = $props();

  let days = $state<BoardDay[]>(recall("callsheets.days", []));
  let dayId = $state(recall("callsheets.day", ""));
  let sheet = $state<CallSheet | null>(recall("callsheets.sheet", null));
  /** "No shoot days yet" waits for the stripboard to answer, so it never flashes. */
  let boardLoaded = $state(false);
  $effect(() => {
    remember("callsheets.days", $state.snapshot(days));
    remember("callsheets.day", dayId);
    remember("callsheets.sheet", $state.snapshot(sheet));
  });
  let error = $state("");

  async function run(p: Promise<CallSheet>) {
    try {
      sheet = keep(sheet, await p);
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  $effect(() => {
    void remote.settled; // reload after changes from another computer
    api
      .board()
      .then((b) => {
        boardLoaded = true;
        days = b.days;
        if ((!dayId || !b.days.some((d) => d.id === dayId)) && b.days.length) dayId = b.days[0].id;
      })
      .catch((e) => (error = errorText(e)));
  });

  $effect(() => {
    void remote.settled;
    if (dayId) void run(api.callSheet(dayId));
  });

  type TimeKey = "crew_call" | "shoot_call" | "lunch" | "wrap" | "weather" | "sunrise" | "sunset";
  const timeFields: Array<{ key: TimeKey; label: string; hint: string; placeholder: string }> = [
    { key: "crew_call", label: "Crew call", hint: "When the crew starts work (the general call).", placeholder: "e.g. 7:00 AM" },
    { key: "shoot_call", label: "Shooting call", hint: "When the camera should be ready to roll.", placeholder: "e.g. 8:30 AM" },
    { key: "lunch", label: "Lunch", hint: "When the meal break starts.", placeholder: "e.g. 1:00 PM" },
    { key: "wrap", label: "Est. wrap", hint: "When you expect to finish.", placeholder: "e.g. 7:00 PM" },
    { key: "weather", label: "Weather", hint: "Forecast for the day; check the morning before.", placeholder: "e.g. Rain, 48°F" },
    { key: "sunrise", label: "Sunrise", hint: "Matters for exterior scenes.", placeholder: "e.g. 7:18 AM" },
    { key: "sunset", label: "Sunset", hint: "Matters for exterior scenes.", placeholder: "e.g. 4:52 PM" },
  ];

  /** Fields that hold a clock time, written one way ("7:00 AM") whatever is typed. */
  const CLOCK = new Set<keyof CallTimes>(["crew_call", "shoot_call", "lunch", "wrap", "sunrise", "sunset"]);

  /** "7a", "0700", "19:30" → "7:00 AM"; anything that isn't a time is refused with a hint. */
  function clock(v: string, what: string): string | null {
    const t = normalizeTime(v);
    if (t === null) error = `Type a time for ${what}, like 7, 7:30a, or 19:30.`;
    return t;
  }

  function setTime(key: keyof CallTimes, v: string) {
    if (!sheet) return;
    if (CLOCK.has(key)) {
      const t = clock(v, timeFields.find((f) => f.key === key)?.label.toLowerCase() ?? "this");
      if (t === null) return;
      v = t;
    }
    void run(api.updateCallTimes(sheet.day, { [key]: v }));
  }

  /** Setup, prep, and wrap times: typed like 20m or 1h, saved as minutes. */
  const gapFields: Array<{ key: "setup" | "prep" | "wrap_out"; label: string; hint: string; fallback: number }> = [
    { key: "prep", label: "Prep", hint: "From crew call to shooting call, for setting up the first shot.", fallback: PREP },
    { key: "setup", label: "Setup", hint: "Between scenes, for moving lights and camera.", fallback: SETUP },
    { key: "wrap_out", label: "Wrap", hint: "After the last scene, for packing up.", fallback: WRAP_OUT },
  ];

  function setGap(key: "setup" | "prep" | "wrap_out", v: string) {
    if (!sheet) return;
    const m = parseDuration(v);
    if (m === undefined) {
      error = "Type a length like 20m, 1h, or 1h30.";
      return;
    }
    void run(api.updateCallTimes(sheet.day, { [key]: m === null ? "" : String(m) }));
  }

  /** Opens This Day's field for a time on the sheet, ready to type. */
  function editTime(key: TimeKey) {
    const row = document.querySelector<HTMLElement>(`[data-time-field="${key}"]`);
    row?.scrollIntoView({ block: "center", behavior: "smooth" });
    const input = row?.querySelector<HTMLElement>("input, button");
    input?.focus();
    input?.click();
  }

  /** Where the day's banners sit, with the time of the scene after them. */
  function bannersAt(s: CallSheet, i: number): Array<{ text: string; time: string }> {
    return s.banners.flatMap((text, k) => {
      if ((s.banner_before?.[k] ?? s.scenes.length) !== i) return [];
      // A Lunch banner becomes the lunch row.
      if (text.trim().toLowerCase() === "lunch" && s.plan?.lunch_before === i) return [];
      const time = s.plan?.banner_times?.[k] ?? "";
      return [{ text, time }];
    });
  }

  /** What a time shows when nobody typed it: worked out from estimates or the location. */
  function auto(s: CallSheet, key: keyof CallTimes): string {
    if (key === "crew_call" && s.auto?.crew_call) return s.auto.crew_call;
    if (key === "shoot_call" && s.auto?.shoot_call) return s.auto.shoot_call;
    if (key === "lunch" && s.plan?.lunch) return `About ${s.plan.lunch}`;
    if (key === "wrap" && s.plan) return `About ${s.plan.wrap}`;
    if (key === "sunrise" && s.sun) return s.sun.sunrise;
    if (key === "sunset" && s.sun) return s.sun.sunset;
    return "";
  }

  function setDate(date: string) {
    if (!sheet) return;
    const id = sheet.day;
    void api.updateShootDay(id, { date }).then((b) => (days = b.days)).then(() => run(api.callSheet(id))).catch((e) => (error = errorText(e)));
  }

  // Sunrise and sunset need the shoot's time zone; the first time a location
  // has a map position, take this computer's. It can be changed in Production details.
  let zoneFilled = false;
  $effect(() => {
    const s = sheet;
    if (!s || zoneFilled || s.info.time_zone || !s.locations.some((l) => locationPosition(l))) return;
    zoneFilled = true;
    const zone = deviceTimeZone();
    if (zone) void api.updateProductionInfo({ time_zone: zone }).then(() => run(api.callSheet(s.day))).catch(() => {});
  });

  // US weather forecast, when online lookups are on.
  const place = $derived(sheet?.locations.map((l) => locationPosition(l)).find((p) => p) ?? null);
  let forecast = $state<{ key: string; text: string | null } | null>(null);
  let forecastBusy = $state(false);
  let askOnline = $state(false);
  const forecastKey = $derived(sheet && place ? `${sheet.date}|${place.lat}|${place.lon}` : "");

  async function getForecast() {
    if (!sheet || !place) return;
    if (!prefs.onlineLookups) {
      askOnline = true;
      return;
    }
    askOnline = false;
    forecastBusy = true;
    const key = forecastKey;
    try {
      forecast = { key, text: await api.fetchForecast(place.lat, place.lon, sheet.date) };
    } catch (e) {
      error = errorText(e);
    } finally {
      forecastBusy = false;
    }
  }

</script>

<div class="view">
  <header class="bar">
    <BackButton {onback} />
    <SectionIcon page="call_sheets" />
    <h2>Call Sheets</h2>
    <PageInfo page="call_sheets" />
    {#if days.length}
      <Select class="day-pick" bind:value={dayId} label="Shoot day" options={days.map((d) => ({ value: d.id, label: `${dayLabel(d)}${shortDate(d.date) ? ` · ${shortDate(d.date)}` : ""}` }))} />
    {/if}
    {#if sheet}
      <Checks day={sheet.day} version={sheet} onfix={(c) => (c.fix_in === "stripboard" ? onstripboard() : onfix?.(c))} />
      <CommentButton small={false} target="day:{sheet.day}" title="{dayLabel({ second_unit: sheet.second_unit, number: sheet.day_number })} call sheet" />
      <SaveStatus />
    <PdfButton date={sheet.date} name={`Call sheet - ${dayLabel({ second_unit: sheet.second_unit, number: sheet.day_number })}`} title="Save this day's call sheet as a PDF to send to cast and crew"
        write={(path, paper) => api.exportCallSheetPdf(sheet!.day, path, paper)} />
    {/if}
  </header>
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if !days.length && boardLoaded}
    <div class="card empty">
      <p><b>No shoot days yet.</b> Plan your days on the stripboard first; each day gets its own call sheet.</p>
      <button class="btn primary" onclick={onstripboard}>Open the stripboard</button>
    </div>
  {:else if sheet}
    <div class="warn-wrap"><PublishBar {sheet} /></div>
    <div class="warn-wrap"><RestWarnings day={sheet.day} version={sheet} /></div>
    <div class="layout">
    <aside class="card panel" aria-label="This day's details">
      <h3>This Day</h3>
      <label class="field-row">
        <span>Date</span>
        <DatePicker value={sheet.date} label="Date of this shoot day" empty="No date set" onchange={setDate} />
      </label>
      {#each timeFields as f}
        <label class="field-row" title={f.hint} data-time-field={f.key} data-pin="callsheet:{sheet.day}:{f.key}" data-pin-label="{f.label}, call sheet">
          <span>{f.label}</span>
          <Cell value={sheet.times[f.key]} placeholder={auto(sheet, f.key) || f.placeholder} label={f.label} onsave={(v) => setTime(f.key, v)} />
        </label>
        {#if f.key === "weather" && !sheet.times.weather && place && sheet.date}
          {#if forecast && forecast.key === forecastKey}
            {#if forecast.text}
              <button class="suggest small" onclick={() => setTime("weather", forecast!.text!)} title="Use this forecast">Use: {forecast.text}</button>
            {:else}
              <p class="hint">No US forecast for this place and date yet (forecasts reach about a week ahead).</p>
            {/if}
          {:else}
            <button class="btn ghost small get-fc" disabled={forecastBusy} onclick={getForecast}><CloudSun size={14} aria-hidden={true} /> {forecastBusy ? "Getting forecast…" : "Get forecast"}</button>
          {/if}
        {/if}
      {/each}
      <div class="gaps" title="Used to work out scene times, crew call, and wrap. Your typed times always win.">
        {#each gapFields as g}
          <label class="gap">
            <span>{g.label}</span>
            <Cell value={sheet.times[g.key] ? formatDuration(Number(sheet.times[g.key])) : ""} placeholder={formatDuration(g.fallback)} label="{g.label} time" width="4.5rem" onsave={(v) => setGap(g.key, v)} />
          </label>
        {/each}
      </div>
      <p class="hint">Prep, setup between scenes, and wrap fill in the times you leave empty.</p>
      <label class="field-row" title="The same notes as this day on the Stripboard">
        <span>Notes</span>
        <Cell value={sheet.times.notes} placeholder="Closed set, bring rain gear…" label="Notes" onsave={(v) => setTime("notes", v)} />
      </label>
      <div class="sides">
        <span>Sides</span>
        <p class="hint">The day's script pages for cast and crew, with other scenes crossed out.</p>
        <PdfButton quiet paperPicker={false} what="sides" date={sheet.date} name={`Sides - ${dayLabel({ second_unit: sheet.second_unit, number: sheet.day_number })}`}
          title="Save the script pages for this day's scenes" write={(path, paper) => api.exportSidesPdf(sheet!.day, path, paper)} />
      </div>
      {#if sheet.sun}
        <p class="hint">Sunrise and sunset worked out for {sheet.sun.set}{sheet.info.time_zone ? ` (${sheet.info.time_zone.replace(/_/g, " ")})` : ""}.</p>
      {:else if sheet.locations.length}
        <p class="hint">Set a location's map pin and the date to fill in sunrise and sunset. <button class="link" onclick={() => onpeople("locations")}>Locations</button></p>
      {/if}
    </aside>
    <article class="card sheet">
      <header class="top">
        <div>
          <p class="eyebrow">{sheet.production}{sheet.info.company ? ` · ${sheet.info.company}` : ""}</p>
          <h1>{dayLabel({ second_unit: sheet.second_unit, number: sheet.day_number })} <span class="muted">of {sheet.day_count}</span></h1>
        </div>
        <p class="date">{shortDate(sheet.date) ?? "Date not set"} · {formatPages(sheet.eighths)} pages</p>
      </header>

      <div class="times">
        {#each timeFields as f}
          {@const fill = auto(sheet, f.key)}
          <button class="time" class:main={f.key === "crew_call"} title="{f.hint} Set it in This Day." onclick={() => editTime(f.key)}>
            <span>{f.label}</span>
            {#if sheet.times[f.key]}<b>{sheet.times[f.key]}</b>{:else if fill}<b class="auto">{fill}</b>{:else}<b class="none">Add</b>{/if}
          </button>
        {/each}
      </div>
      {#if sheet.key_contacts.length}
        <p class="keys small" title="From the crew list, by role">
          {#each sheet.key_contacts as k}<span><strong>{k.role}</strong> {k.name}{k.phone ? ` · ${k.phone}` : ""}</span>{/each}
        </p>
      {/if}
      {#if sheet.times.notes}
        <div class="notes"><span>Notes</span><p>{sheet.times.notes}</p></div>
      {/if}

      <section data-pin="callsheet:{sheet.day}:locations" data-pin-label="Locations, call sheet">
        <h3>Locations <button class="link" onclick={() => onpeople("locations")}>Edit addresses</button></h3>
        {#if sheet.locations.length === 0}
          <p class="muted">No scenes on this day yet. <button class="link" onclick={onstripboard}>Add some on the stripboard.</button></p>
        {:else}
          <table>
            <thead><tr><th>Set</th><th>Address</th><th>Parking</th><th>Nearest hospital</th></tr></thead>
            <tbody>
              {#each sheet.locations as l (l.set)}
                <tr>
                  <td class="strong">{l.set}</td>
                  <td>{l.address || "—"}{#if l.contact}<div class="muted small">{l.contact} {l.phone}</div>{/if}</td>
                  <td>{l.parking || "—"}</td>
                  <td class:missing={!l.hospital}>{l.hospital || "Add the nearest hospital"}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
      </section>

      <section data-pin="callsheet:{sheet.day}:scenes" data-pin-label="Scenes, call sheet">
        <h3>Scenes <button class="link" onclick={onstripboard}>Edit scenes in the Stripboard</button></h3>
        <ul class="scenes" class:timed={!!sheet.plan}>
          {#each sheet.scenes as s, i (s.sid)}
            {#if sheet.plan?.lunch && sheet.plan.lunch_before === i}
              <li class="lunch"><b>{sheet.plan.lunch}</b><span class="strong">Lunch</span></li>
            {/if}
            {#each bannersAt(sheet, i) as b}
              <li class="lunch"><b>{b.time}</b><span class="strong">{b.text}</span></li>
            {/each}
            <li style:--strip={STRIP_KINDS[stripKind(s.int_ext, s.time)].color}>
              {#if sheet.plan}<span class="start small" title="Estimated start, from the scene times on the Stripboard">{sheet.plan.starts[i]}</span>{/if}
              <b>{sceneNum(s)}</b><span>{s.int_ext}</span><span class="strong">{s.set}{s.time ? ` · ${s.time}` : ""}</span><span class="small">{s.cast.join(", ")}</span><span class="est small" title="About how long it takes to shoot, from the Stripboard">{s.minutes ? formatDuration(s.minutes) : ""}</span><span>{formatPages(s.eighths)}</span>
            </li>
          {/each}
          {#each bannersAt(sheet, sheet.scenes.length) as b}
            <li class="lunch"><b>{b.time}</b><span class="strong">{b.text}</span></li>
          {/each}
        </ul>
        {#if sheet.scenes.length && !sheet.plan}<p class="small muted">Add a time to each scene on the Stripboard and a call time here, and each scene gets a start time.</p>{/if}
      </section>

      <section data-pin="callsheet:{sheet.day}:cast" data-pin-label="Cast, call sheet">
        <h3>Cast <button class="link" onclick={() => onpeople("cast")}>Edit actors</button></h3>
        {#if sheet.cast.length === 0}
          <p class="muted">No characters in today's scenes.</p>
        {:else}
          <table>
            <thead><tr><th>#</th><th>Character</th><th>Actor</th><th>Scenes</th><th title="When they're picked up or should arrive">Pickup</th><th title="When they go into makeup and wardrobe">Makeup</th><th title="When they're needed on set">On set</th></tr></thead>
            <tbody>
              {#each sheet.cast as c (c.element ?? c.character)}
                <tr>
                  <td class="strong">{c.number ?? ""}</td>
                  <td class="strong">{c.character}</td>
                  <td>{c.actor || "—"}</td>
                  <td>{c.scenes.join(", ")}</td>
                  {#each ["pickup", "makeup", "on_set"] as const as k}
                    <td><Cell value={c[k]} placeholder="Add" label="{k.replace('_', ' ')} for {c.character}" width="6rem"
                      onsave={(v) => { const t = clock(v, k.replace("_", " ")); if (t !== null) void run(api.updateCastCall(sheet!.day, c.element, c.character, { [k]: t })); }} /></td>
                  {/each}
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
      </section>

      {#if sheet.needs.length}
        <section data-pin="callsheet:{sheet.day}:what-departments-need-today" data-pin-label="What departments need today, call sheet">
          <h3>What departments need today</h3>
          <div class="needs">
            {#each sheet.needs as n (n.category)}
              <div class="need" style:--c={n.color}><span class="label">{n.label}</span>{n.items.join(", ")}</div>
            {/each}
          </div>
        </section>
      {/if}

      <section data-pin="callsheet:{sheet.day}:crew" data-pin-label="Crew, call sheet">
        <h3>Crew <button class="link" onclick={() => onpeople("crew")}>Edit crew</button></h3>
        {#if sheet.crew.length === 0}
          <p class="muted">No crew yet. <button class="link" onclick={() => onpeople("crew")}>Add your crew.</button></p>
        {:else}
          <table>
            <thead><tr><th>Department</th><th>Role</th><th>Name</th><th>Phone</th><th>Call</th></tr></thead>
            <tbody>
              {#each sheet.crew as c (c.member.id)}
                <tr>
                  <td>{c.member.department}</td><td>{c.member.role}</td><td class="strong">{c.member.name}</td><td>{c.member.phone || "—"}</td>
                  <td class:auto-call={!c.call}><Cell value={c.call} placeholder={sheet.times.crew_call || sheet.auto?.crew_call || "Add"} label="Call time for {c.member.name}" width="6rem"
                    onsave={(v) => { const t = clock(v, "the call"); if (t !== null) void run(api.updateCrewCall(sheet!.day, c.member.id, t)); }} /></td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
      </section>
    </article>
    </div>
  {/if}
</div>

{#if askOnline}
  <Modal title="Weather Forecast" icon={CloudSun} onclose={() => (askOnline = false)}>
    <p class="muted small">Forecasts come from the US National Weather Service, so they cover the US only, about a week ahead.</p>
    <OnlineConsent />
    <button class="btn" disabled={!prefs.onlineLookups} onclick={getForecast}>Get forecast</button>
  </Modal>
{/if}

<style>
  .warn-wrap { max-width: var(--page); margin: 1rem auto 0; padding: 0 var(--gutter); }
  .warn-wrap:empty { display: none; }
  .view { min-height: var(--pane-h, 100vh); }
  :global(.select.day-pick) { width: auto; }
  .error { color: var(--danger); max-width: var(--page); margin: 0.5rem auto; padding: 0 1.2rem; }
  .empty { max-width: 64rem; margin: 1rem auto; padding: 1.4rem; display: grid; gap: 0.8rem; justify-items: start; }
  .layout { max-width: var(--page); margin: 1rem auto 3rem; padding: 0 var(--gutter); display: grid; grid-template-columns: 17rem minmax(0, 1fr); gap: 1rem; align-items: start; }
  .sheet { padding: var(--pad-card); display: grid; gap: 1.2rem; order: 2; min-width: 0; }
  /* This Day sits on the left: you start there, the sheet fills in beside it. */
  .panel { order: 1; position: sticky; top: 4.5rem; padding: var(--pad-tight); display: grid; gap: 0.5rem; }
  .panel h3 { margin: 0 0 0.2rem; }
  .field-row { display: grid; gap: 0.1rem; }
  .field-row > span { font-size: 0.7rem; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-3); }
  .sides { display: grid; gap: 0.3rem; justify-items: start; border-top: 1px solid var(--border); padding-top: 0.6rem; margin-top: 0.2rem; }
  .sides > span { font-size: 0.7rem; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-3); }
  .hint { margin: 0; font-size: 0.76rem; color: var(--ink-3); }
  .suggest { text-align: left; border: 1px dashed var(--ink-3); background: var(--surface-2); color: inherit; border-radius: 6px; padding: 0.3rem 0.5rem; cursor: var(--cur-pointer, pointer); font: inherit; font-size: 0.8rem; }
  .get-fc { justify-self: start; display: inline-flex; gap: 0.3rem; align-items: center; }
  @media (max-width: 1000px) { .layout { grid-template-columns: 1fr; } .panel { order: 0; position: static; } }
  .top { display: flex; justify-content: space-between; align-items: end; border-bottom: 3px solid var(--ink); padding-bottom: 0.5rem; }
  .keys { display: flex; flex-wrap: wrap; gap: 0.3rem 1.2rem; margin: 0; }
  .eyebrow { font-size: 0.75rem; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase; color: var(--ink-3); }
  h1 { font-size: 1.8rem; }
  .date { font-weight: 600; }
  .times { display: grid; grid-template-columns: repeat(auto-fit, minmax(6.6rem, 1fr)); gap: 0.4rem; }
  .time, .notes { display: grid; gap: 0.1rem; border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 0.4rem 0.4rem 0.2rem; }
  .time span, .notes span { font-size: 0.68rem; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-3); padding-left: 0.4rem; }
  .time { padding: 0.4rem 0.8rem 0.45rem; background: none; font: inherit; color: inherit; text-align: left; cursor: var(--cur-pointer, pointer); }
  .time:hover { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 6%, transparent); }
  .time b { font-size: 0.98rem; }
  .time b.auto { font-weight: 600; color: var(--ink-2); font-style: italic; }
  .time b.none { color: var(--accent); font-weight: 600; font-size: 0.85rem; }
  .time.main { border-color: var(--accent); }
  .time.main b { font-size: 1.3rem; font-weight: 800; }
  .time span, .notes span { padding-left: 0 !important; }
  .notes { padding: 0.4rem 0.8rem; }
  .notes p { margin: 0; white-space: pre-wrap; }
  h3 { font-size: 0.95rem; display: flex; gap: 0.8rem; align-items: baseline; margin-bottom: 0.4rem; }
  .link { border: 0; background: none; color: var(--accent); font-weight: 600; cursor: var(--cur-pointer, pointer); padding: 0; font-size: 0.82rem; }
  table { width: 100%; border-collapse: collapse; font-size: 0.88rem; }
  th { text-align: left; font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.06em; color: var(--ink-3); padding: 0.35rem; border-bottom: 2px solid var(--border); }
  td { padding: 0.3rem 0.35rem; border-bottom: 1px solid var(--border); vertical-align: middle; }
  .strong { font-weight: 700; }
  .small { font-size: 0.78rem; }
  .missing { color: var(--danger); font-size: 0.82rem; }
  .scenes { list-style: none; margin: 0; padding: 0; display: grid; gap: 3px; }
  .scenes li { display: grid; grid-template-columns: 2.5rem 3rem 1fr 1fr 3rem 3rem; gap: 0.4rem; align-items: center; background: var(--strip); color: #1c2024; border: 1px solid rgb(0 0 0 / 0.15); border-radius: 5px; padding: 0.35rem 0.5rem; font-size: 0.85rem; }
  .scenes.timed li { grid-template-columns: 4.2rem 2.5rem 3rem 1fr 1fr 3rem 3rem; }
  .scenes .est { text-align: right; font-variant-numeric: tabular-nums; }
  .gaps { display: flex; gap: 0.4rem; }
  .gap { display: grid; gap: 0.1rem; }
  .gap > span { font-size: 0.7rem; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-3); }
  .scenes li.lunch { display: flex; gap: 0.4rem; background: var(--surface-2, #eef0f2); color: inherit; border-style: dashed; }
  .scenes li.lunch b { width: 4.2rem; font-weight: 600; font-size: 0.78rem; }
  .start { font-variant-numeric: tabular-nums; }
  .needs { display: grid; grid-template-columns: repeat(auto-fill, minmax(14rem, 1fr)); gap: 0.5rem; }
  .need { border-left: 4px solid var(--c); padding: 0.2rem 0.6rem; font-size: 0.88rem; }
  .need .label { display: block; font-size: 0.68rem; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-3); }
</style>
