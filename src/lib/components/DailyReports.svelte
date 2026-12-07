<script lang="ts">
  import Select from "./Select.svelte";
  import { back } from "$lib/nav.svelte";
  import SectionIcon from "./SectionIcon.svelte";
  import PageInfo from "./PageInfo.svelte";
  // Daily production reports (pro tool): the end-of-day record of one shoot
  // day. It starts from the day's call sheet; people fill in what actually
  // happened, and the app only adds up what they ticked.
  import { remote } from "$lib/remote.svelte";
  import { api, errorText } from "$lib/api";
  import { STRIP_KINDS, dayLabel, formatPages, sceneNum, shortDate, stripKind } from "$lib/strips";
  import type { ActualTimes, BoardDay, DailyReport, ReportCast, SceneStatus } from "$lib/types";
  import Cell from "./Cell.svelte";
  import PdfButton from "./PdfButton.svelte";

  let { readOnly = false, onback, onstripboard }: { readOnly?: boolean; onback: () => void; onstripboard: () => void } = $props();

  let days = $state<BoardDay[]>([]);
  let dayId = $state("");
  let report = $state<DailyReport | null>(null);
  let error = $state("");

  async function run(p: Promise<DailyReport>) {
    try {
      report = await p;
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
          // Start on today's day if there is one, else the last day already shot.
          const today = new Date().toISOString().slice(0, 10);
          const past = b.days.filter((d) => d.date && d.date <= today);
          dayId = (b.days.find((d) => d.date === today) ?? past.at(-1) ?? b.days[0]).id;
        }
      })
      .catch((e) => (error = errorText(e)));
  });

  $effect(() => {
    void remote.settled;
    if (dayId) void run(api.dailyReport(dayId));
  });

  const timeRows: Array<{ key: keyof ActualTimes; label: string; planned: (r: DailyReport) => string; hint: string }> = [
    { key: "crew_call", label: "Crew call", planned: (r) => r.planned.crew_call, hint: "When the crew actually started." },
    { key: "first_shot", label: "First shot", planned: (r) => r.planned.shoot_call, hint: "When the camera first rolled." },
    { key: "lunch_start", label: "Lunch started", planned: (r) => r.planned.lunch, hint: "" },
    { key: "lunch_end", label: "Lunch ended", planned: () => "", hint: "" },
    { key: "camera_wrap", label: "Camera wrap", planned: () => "", hint: "The last shot of the day." },
    { key: "wrap", label: "Wrap", planned: (r) => r.planned.wrap, hint: "When the crew was done, gear packed." },
  ];

  const STATUS: Array<{ value: SceneStatus; label: string }> = [
    { value: "done", label: "Done" },
    { value: "partial", label: "Part done" },
    { value: "not_shot", label: "Not shot" },
  ];

  function setTime(key: keyof ActualTimes | "delays" | "incidents" | "notes", v: string) {
    if (report) void run(api.updateDailyReport(report.day, { [key]: v }));
  }

  function setStatus(sid: string, current: SceneStatus, s: SceneStatus) {
    if (report) void run(api.setReportScene(report.day, sid, current === s ? "unknown" : s));
  }

  function setCast(c: ReportCast, arrived: string | null, wrapped: string | null) {
    if (report) void run(api.setReportCast(report.day, c.element, c.character, arrived, wrapped));
  }

  const label = (r: DailyReport) => dayLabel({ second_unit: r.second_unit, number: r.day_number });
</script>

<div class="view">
  <header class="bar">
    <button class="btn ghost" onclick={onback}>← {back.label}</button>
    <SectionIcon page="daily_report" />
    <h2>Production Reports</h2>
    <PageInfo title="What is a production report?"><p>The record of what really happened on a shoot day: what got shot, actual times, and any delays.</p><p>Fill it in at wrap. It starts from that day's call sheet.</p></PageInfo>
    {#if days.length}
      <Select class="day-pick" bind:value={dayId} label="Shoot day" options={days.map((d) => ({ value: d.id, label: `${dayLabel(d)}${shortDate(d.date) ? ` · ${shortDate(d.date)}` : ""}` }))} />
    {/if}
    {#if report}
      <PdfButton date={report.date} name={`Production report - ${label(report)}`} title="Save this day's production report as a PDF"
        write={(path, paper) => api.exportDailyReportPdf(report!.day, path, paper)} />
    {/if}
  </header>
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if !days.length}
    <div class="card empty">
      <p><b>No shoot days yet.</b> Plan your days on the stripboard first; each day gets its own report.</p>
      <button class="btn primary" onclick={onstripboard}>Open the stripboard</button>
    </div>
  {:else if report}
    <article class="card sheet" aria-label="Production report">
      <header class="top">
        <div>
          <p class="eyebrow">{report.production}</p>
          <h1>{label(report)} <span class="muted">of {report.day_count}</span></h1>
        </div>
        <p class="date">{shortDate(report.date) ?? "Date not set"}</p>
      </header>

      <div class="totals">
        <div><span>Pages shot</span><b>{report.eighths_done ? formatPages(report.eighths_done) : "0"}</b> of {formatPages(report.eighths_scheduled)}</div>
        <div><span>Scenes done</span><b>{report.scenes.filter((s) => s.status === "done").length}</b> of {report.scenes.length}</div>
        <div title="From the shots ticked off on the shot list"><span>Shots done</span><b>{report.shots_done}</b> of {report.shots_total}</div>
      </div>

      <section>
        <h3>Times</h3>
        <table class="times">
          <thead><tr><th></th><th>Planned</th><th>Actual</th></tr></thead>
          <tbody>
            {#each timeRows as t (t.key)}
              <tr title={t.hint}>
                <td class="strong">{t.label}</td>
                <td class="muted">{t.planned(report) || "—"}</td>
                <td>{#if readOnly}{report.actual[t.key] || "—"}{:else}<Cell value={report.actual[t.key]} label={t.label} placeholder="e.g. 7:15 AM" onsave={(v) => setTime(t.key, v)} />{/if}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </section>

      <section>
        <h3>Scenes</h3>
        {#if report.scenes.length === 0}
          <p class="muted">No scenes were scheduled on this day. <button class="link" onclick={onstripboard}>Add some on the stripboard.</button></p>
        {:else}
          <ul class="scenes">
            {#each report.scenes as s (s.scene.sid)}
              <li style:--strip={STRIP_KINDS[stripKind(s.scene.int_ext, s.scene.time)].color}>
                <b>{sceneNum(s.scene)}</b>
                <span>{s.scene.int_ext} <b>{s.scene.set}</b>{s.scene.time ? ` · ${s.scene.time}` : ""}</span>
                <span class="small">{formatPages(s.scene.eighths)} pages</span>
                <span class="small">{s.shots_total ? `${s.shots_done} of ${s.shots_total} shots` : ""}</span>
                <span class="status" role="group" aria-label="What happened to scene {sceneNum(s.scene)}">
                  {#each STATUS as o (o.value)}
                    <button class="pill {o.value}" class:on={s.status === o.value} aria-pressed={s.status === o.value} disabled={readOnly}
                      onclick={() => setStatus(s.scene.sid, s.status, o.value)}>{o.label}</button>
                  {/each}
                </span>
              </li>
            {/each}
          </ul>
        {/if}
      </section>

      {#if report.cast.length}
        <section>
          <h3>Cast</h3>
          <table>
            <thead><tr><th>Character</th><th>Actor</th><th>Called</th><th>Arrived</th><th>Wrapped</th></tr></thead>
            <tbody>
              {#each report.cast as c (c.character)}
                <tr>
                  <td class="strong">{c.character}</td>
                  <td>{c.actor || "—"}</td>
                  <td class="muted">{c.called || "—"}</td>
                  <td>{#if readOnly}{c.arrived || "—"}{:else}<Cell value={c.arrived} label="{c.character} arrived" placeholder="—" onsave={(v) => setCast(c, v, null)} />{/if}</td>
                  <td>{#if readOnly}{c.wrapped || "—"}{:else}<Cell value={c.wrapped} label="{c.character} wrapped" placeholder="—" onsave={(v) => setCast(c, null, v)} />{/if}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </section>
      {/if}

      {#each [{ key: "delays", label: "Delays", placeholder: "What held things up, and for how long" }, { key: "incidents", label: "Accidents and injuries", placeholder: "Anything that happened to people or gear" }, { key: "notes", label: "Notes", placeholder: "Anything else to remember, like scenes to pick up later" }] as n (n.key)}
        <label class="notes">
          <span>{n.label}</span>
          {#if readOnly}<p>{report[n.key as "delays"] || "—"}</p>{:else}
            <Cell value={report[n.key as "delays"]} label={n.label} placeholder={n.placeholder} onsave={(v) => setTime(n.key as "delays", v)} />
          {/if}
        </label>
      {/each}
    </article>
  {/if}
</div>

<style>
  .view { min-height: 100vh; }
  :global(.select.day-pick) { width: auto; }
  .intro { max-width: var(--page); margin: 1rem auto 0; padding: 0 1.2rem; color: var(--ink-2); font-size: 0.9rem; }
  .error { color: var(--danger); max-width: var(--page); margin: 0.5rem auto; padding: 0 1.2rem; }
  .empty { max-width: 64rem; margin: 1rem auto; padding: 1.4rem; display: grid; gap: 0.8rem; justify-items: start; }
  .sheet { max-width: var(--page); margin: 1rem auto 3rem; padding: 1.5rem; display: grid; gap: 1.2rem; }
  .top { display: flex; justify-content: space-between; align-items: end; border-bottom: 3px solid var(--ink); padding-bottom: 0.5rem; }
  .eyebrow { font-size: 0.75rem; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase; color: var(--ink-3); }
  h1 { font-size: 1.8rem; }
  .date { font-weight: 600; }
  .totals { display: grid; grid-template-columns: repeat(3, 1fr); gap: 0.5rem; }
  .totals div { border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 0.5rem 0.7rem; }
  .totals span { display: block; font-size: 0.68rem; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-3); }
  .totals b { font-size: 1.4rem; }
  h3 { font-size: 0.95rem; margin-bottom: 0.4rem; }
  .link { border: 0; background: none; color: var(--accent); font-weight: 600; cursor: pointer; padding: 0; font-size: 0.82rem; }
  table { width: 100%; border-collapse: collapse; font-size: 0.88rem; }
  .times { max-width: 34rem; }
  th { text-align: left; font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.06em; color: var(--ink-3); padding: 0.35rem; border-bottom: 2px solid var(--border); }
  td { padding: 0.3rem 0.35rem; border-bottom: 1px solid var(--border); vertical-align: middle; }
  .strong { font-weight: 700; }
  .small { font-size: 0.78rem; }
  .scenes { list-style: none; margin: 0; padding: 0; display: grid; gap: 3px; }
  .scenes li { display: grid; grid-template-columns: 2.5rem 1fr 5rem 7rem auto; gap: 0.5rem; align-items: center; background: var(--strip); color: #1c2024; border: 1px solid rgb(0 0 0 / 0.15); border-radius: 5px; padding: 0.3rem 0.5rem; font-size: 0.85rem; }
  .status { display: flex; gap: 0.25rem; }
  .pill { border: 1px solid rgb(0 0 0 / 0.2); background: rgb(255 255 255 / 0.7); border-radius: 999px; padding: 0.15rem 0.55rem; font-size: 0.78rem; font-weight: 600; cursor: pointer; color: #1c2024; }
  .pill.on.done { background: #1a7f37; color: #fff; border-color: #1a7f37; }
  .pill.on.partial { background: #f5a524; color: #1c2024; border-color: #f5a524; }
  .pill.on.not_shot { background: #cf222e; color: #fff; border-color: #cf222e; }
  .notes { display: grid; gap: 0.1rem; border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 0.4rem 0.4rem 0.2rem; }
  .notes span { font-size: 0.68rem; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-3); padding-left: 0.4rem; }
  .notes p { margin: 0.2rem 0.4rem; }
</style>
