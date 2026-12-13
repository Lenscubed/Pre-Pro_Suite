<script lang="ts">
  import { recall, remember } from "$lib/lastSeen";
  import { keep } from "$lib/keep";
  import SaveStatus from "./SaveStatus.svelte";
  import { pageName, PAGES_HELP } from "$lib/words";
  import BackButton from "./BackButton.svelte";
  import Select from "./Select.svelte";
  import DatePicker from "./DatePicker.svelte";
  import SectionIcon from "./SectionIcon.svelte";
  import { Trash2 } from "@lucide/svelte";
  import PageInfo from "./PageInfo.svelte";
  import Checks from "./Checks.svelte";
  // The stripboard: the shooting schedule built by dragging scene strips onto
  // shoot days. Strips come from the script; days, order, and banners are typed
  // by people. Every drag has a keyboard/mouse alternative ("Move to…").
  import { remote } from "$lib/remote.svelte";
  import RestWarnings from "./RestWarnings.svelte";
  import ScheduleVersions from "./ScheduleVersions.svelte";
  import { api, errorText } from "$lib/api";
  import { BANNERS, bannerMinutes, formatDuration, parseDuration } from "$lib/dayPlan";
  import { showLinked } from "$lib/linked.svelte";
  import { dayLabel, formatPages, sceneNum, shortDate, STRIP_KINDS, stripKind } from "$lib/strips";
  import { proOn } from "$lib/pro";
  import { proState } from "$lib/proState.svelte";
  import type { Board, BoardDay, Clash, SceneStrip } from "$lib/types";
  import PdfButton from "./PdfButton.svelte";

  let { onback, onfix }: { onback: () => void; onfix?: (c: Clash) => void } = $props();

  /** "Fix in": stripboard problems scroll to their day here; the rest open their page. */
  function fixHere(c: Clash) {
    if (c.fix_in !== "stripboard") return onfix?.(c);
    const el = c.day ? document.querySelector<HTMLElement>(`[data-day="${c.day}"]`) : null;
    el?.scrollIntoView({ block: "center", behavior: "smooth" });
    el?.classList.add("flash");
    setTimeout(() => el?.classList.remove("flash"), 2000);
  }

  let board = $state<Board>(recall("stripboard", { days: [], unscheduled: [] }));
  $effect(() => remember("stripboard", $state.snapshot(board)));
  let error = $state("");
  let dragging = $state<string | null>(null);
  /** A banner being dragged: its day and position. */
  let draggingBanner = $state<{ day: string; index: number } | null>(null);
  /** Where a dragged strip would land: day id ("" = not scheduled) and index. */
  let drop = $state<{ day: string; index: number } | null>(null);
  let bannerFor = $state<string | null>(null);
  let bannerText = $state(BANNERS[0][0]);

  async function run(p: Promise<Board>) {
    try {
      board = keep(board, await p);
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  $effect(() => {
    void remote.settled; // reload after changes from another computer
    void run(api.board());
  });

  const scheduledEighths = $derived(board.days.reduce((n, d) => n + d.eighths, 0));
  const totalEighths = $derived(scheduledEighths + board.unscheduled.reduce((n, s) => n + s.eighths, 0));

  /** Saves "45m", "1h30" and so on as a scene's estimated shooting time. */
  async function setEstimate(s: SceneStrip, input: HTMLInputElement) {
    const minutes = parseDuration(input.value);
    if (minutes === undefined) {
      error = `Type a time like 45m, 1h, or 1h30 for scene ${sceneNum(s)}.`;
      input.value = s.minutes ? formatDuration(s.minutes) : "";
      return;
    }
    try {
      await api.setEstimate(s.sid, minutes);
      await run(api.board());
    } catch (e) {
      error = errorText(e);
    }
  }

  function dayMinutes(d: BoardDay): { total: number; all: boolean } {
    const scenes = d.strips.flatMap((x) => (x.kind === "scene" ? [x.scene] : []));
    return { total: scenes.reduce((n, s) => n + (s.minutes ?? 0), 0), all: scenes.length > 0 && scenes.every((s) => s.minutes) };
  }

  function moveTo(sid: string, day: string) {
    const target = board.days.find((d) => d.id === day);
    void run(api.moveStrip(sid, day || null, target ? target.strips.length : 0));
  }

  // --- Drag and drop ---------------------------------------------------------
  function dragStart(e: DragEvent, sid: string) {
    dragging = sid;
    // A private type, so a strip dropped on a text box doesn't type its id there.
    e.dataTransfer?.setData("application/x-prepro-strip", sid);
    if (e.dataTransfer) e.dataTransfer.effectAllowed = "move";
  }

  function bannerStart(e: DragEvent, day: string, index: number) {
    draggingBanner = { day, index };
    e.dataTransfer?.setData("application/x-prepro-strip", "banner");
    if (e.dataTransfer) e.dataTransfer.effectAllowed = "move";
  }

  function dragOverRow(e: DragEvent, day: string, index: number) {
    if (!dragging && !(draggingBanner && day)) return;
    e.preventDefault();
    e.stopPropagation();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    drop = { day, index: e.clientY > r.top + r.height / 2 ? index + 1 : index };
  }

  function dragOverList(e: DragEvent, day: string, length: number) {
    if (!dragging && !(draggingBanner && day)) return;
    e.preventDefault();
    if (!drop || drop.day !== day) drop = { day, index: length };
  }

  function dropHere(e: DragEvent) {
    e.preventDefault();
    const b = draggingBanner;
    if (b && drop?.day) void run(api.moveBanner(b.day, b.index, drop.day, drop.index));
    else if (dragging && drop) void run(api.moveStrip(dragging, drop.day || null, drop.index));
    dragEnd();
  }

  function dragEnd() {
    dragging = null;
    draggingBanner = null;
    drop = null;
  }

  // --- Days -----------------------------------------------------------------
  function setDate(d: BoardDay, date: string) {
    void run(api.updateShootDay(d.id, { date }));
  }

  function setNotes(d: BoardDay, notes: string) {
    if (notes.trim() !== d.notes) void run(api.updateShootDay(d.id, { notes }));
  }

  const secondUnit = $derived(proOn(proState.pro, "second_unit"));
  // TV episodes: show one episode's unscheduled scenes at a time, if wanted.
  let episodeFilter = $state("");
  const episodeList = $derived([...new Set(board.unscheduled.map((s) => s.episode ?? ""))]);
  const pool = $derived(
    episodeFilter === "" ? board.unscheduled : board.unscheduled.filter((s) => (s.episode ?? "-") === episodeFilter),
  );

  // "Cast ID 1: MARA, cast ID 2: HALE" for the tooltip.
  function castTitle(s: SceneStrip) {
    return s.cast.map((n, i) => (s.cast_ids[i] != null ? `Cast ID ${s.cast_ids[i]}: ${n}` : n)).join(", ");
  }

  function removeDay(d: BoardDay) {
    const count = d.strips.filter((s) => s.kind === "scene").length;
    if (count && !confirm(`Remove ${dayLabel(d)}? Its ${count} scene${count === 1 ? "" : "s"} go back to "Not scheduled yet".`)) return;
    void run(api.removeShootDay(d.id));
  }

  async function addBanner(d: BoardDay) {
    await run(api.addBanner(d.id, d.strips.length, bannerText));
    bannerFor = null;
  }
</script>

{#snippet strip(s: SceneStrip, day: string, index: number)}
  {@const k = STRIP_KINDS[stripKind(s.int_ext, s.time)]}
  <li
    class="strip"
    data-pin="strip:{s.sid}"
    data-scene={s.sid}
    data-pin-label="Scene {s.number} strip"
    class:dragging={dragging === s.sid}
    class:gap-before={day !== "" && drop?.day === day && drop.index === index && dragging !== s.sid}
    style:--strip={k.color}
    title="{k.label}. Drag to schedule."
    draggable="true"
    ondragstart={(e) => dragStart(e, s.sid)}
    ondragend={dragEnd}
    ondragover={(e) => dragOverRow(e, day, index)}
    ondrop={dropHere}
  >
    <button class="num" draggable="false" onclick={() => showLinked(s.sid)} title="Everything tied to scene {sceneNum(s)}">{#if s.episode}<span class="ep" title="Episode {s.episode}">{s.episode}/</span>{/if}{s.number}</button>
    <span class="ie">{s.int_ext ?? ""}</span>
    <span class="set">{s.set}{#if s.time}<span class="time">&nbsp;·&nbsp;{s.time}</span>{/if}{#if s.synopsis}<span class="syn" title={s.synopsis}>{s.synopsis}</span>{/if}</span>
    <span class="cast" title={castTitle(s)}>{#each s.cast as name, i}{i ? ", " : ""}{#if s.cast_ids[i] != null}<b class="id">{s.cast_ids[i]}</b>{/if}{name}{/each}</span>
    <span class="pages" title={PAGES_HELP}>{formatPages(s.eighths)}</span>
    <input
      class="est"
      value={s.minutes ? formatDuration(s.minutes) : ""}
      placeholder="time"
      aria-label="Time to shoot scene {sceneNum(s)}"
      title="About how long this scene takes to shoot, like 45m or 1h30. Call sheets use it for scene times, lunch, and wrap."
      draggable="false"
      ondragstart={(e) => e.preventDefault()}
      onchange={(e) => setEstimate(s, e.currentTarget)}
      onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
    />
    <span class="move" title="Move to…">
      <Select class="move-menu" label="Move scene {sceneNum(s)} to" value={day} onchange={(v) => moveTo(s.sid, v)}
        options={[{ value: "", label: "Not scheduled" }, ...board.days.map((d) => ({ value: d.id, label: `${dayLabel(d)}${shortDate(d.date) ? ` · ${shortDate(d.date)}` : ""}` }))]}>
        {#snippet trigger()}⋯{/snippet}
      </Select>
    </span>
  </li>
{/snippet}

<div class="view">
  <header class="bar">
    <BackButton {onback} />
    <SectionIcon page="stripboard" />
    <h2>{pageName("stripboard")}</h2>
    <PageInfo page="stripboard" />
    <span class="small muted" title={PAGES_HELP}>{formatPages(scheduledEighths)} of {formatPages(totalEighths)} pages scheduled</span>
    <Checks version={board} onfix={fixHere} />
    <button class="btn" onclick={() => run(api.addShootDay())}>+ Shoot day</button>
    <ScheduleVersions version={board} onboard={(b) => (board = b)} />
    <SaveStatus />
    <PdfButton sheet={{ table: "schedule", name: "Schedule" }} name="Shooting schedule" title="Save the schedule as a PDF, one line per scene" write={(path, paper) => api.exportSchedulePdf(path, paper)} />
  </header>

  <p class="intro legend-row">
    <span class="legend">
      {#each Object.values(STRIP_KINDS) as k}<span class="chip" style:--strip={k.color}>{k.label}</span>{/each}
    </span>
  </p>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="warn-wrap"><RestWarnings editable version={board} /></div>

  <div class="columns">
    <section class="card pool" aria-label="Not scheduled yet">
      <h3>Not scheduled yet <span class="muted small">{pool.length}</span></h3>
      {#if episodeList.some((e) => e)}
        <label class="ep-filter small">Episode
          <Select bind:value={episodeFilter} label="Episode" options={[{ value: "", label: "All episodes" }, ...episodeList.map((e) => ({ value: e || "-", label: e ? `Episode ${e}` : "No episode number" }))]} />
        </label>
      {/if}
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <ul class="strips" class:target={drop?.day === ""} ondragover={(e) => dragOverList(e, "", board.unscheduled.length)} ondrop={dropHere}>
        {#each pool as s, i (s.sid)}{@render strip(s, "", i)}{/each}
        {#if pool.length === 0}
          <li class="empty muted small">{episodeFilter ? "Every scene of this episode is on a day." : board.days.length ? "Every scene is on a day." : "Import a script to get strips."}</li>
        {/if}
      </ul>
    </section>

    <section class="days" aria-label="Shoot days">
      {#each board.days as d, n (d.id)}
        <article class="card day" class:unit2={d.second_unit} data-day={d.id}>
          <header>
            <h3>{dayLabel(d)}</h3>
            <DatePicker class="date" value={d.date} label="Date of {dayLabel(d)}" empty="No date set" onchange={(v) => setDate(d, v)} />
            <span class="small muted">{formatPages(d.eighths)} pages</span>
            {#if dayMinutes(d).total}
              {@const t = dayMinutes(d)}
              <span class="small muted" title={t.all ? "Shooting time from the scene estimates" : "Some scenes have no time estimate yet"}>· {t.all ? "" : "at least "}{formatDuration(t.total)}</span>
            {/if}
            <span class="spacer"></span>
            {#if secondUnit || d.second_unit}
              <Select class="unit" value={d.second_unit ? "2" : "1"} label="Which unit shoots {dayLabel(d)}"
                title="The second unit is a smaller crew filming other scenes at the same time"
                onchange={(v) => run(api.updateShootDay(d.id, { second_unit: v === "2" }))}
                options={[{ value: "1", label: "Main unit" }, { value: "2", label: "2nd unit" }]} />
            {/if}
            <button class="btn ghost small" disabled={n === 0} onclick={() => run(api.moveShootDay(d.id, n - 1))} aria-label="Move {dayLabel(d)} earlier">↑</button>
            <button class="btn ghost small" disabled={n === board.days.length - 1} onclick={() => run(api.moveShootDay(d.id, n + 1))} aria-label="Move {dayLabel(d)} later">↓</button>
            <button class="btn ghost small" onclick={() => removeDay(d)} aria-label="Remove {dayLabel(d)}"><Trash2 size={15} /></button>
          </header>
          <input class="field notes" placeholder="Notes for this day (optional)" value={d.notes} aria-label="Notes for {dayLabel(d)}"
            ondrop={(e) => e.preventDefault()} onchange={(e) => setNotes(d, (e.currentTarget as HTMLInputElement).value)} />
          <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
          <ul class="strips" class:target={drop?.day === d.id} ondragover={(e) => dragOverList(e, d.id, d.strips.length)} ondrop={dropHere}>
            {#each d.strips as s, i (s.kind === "scene" ? s.scene.sid : `${s.kind}-${i}`)}
              {#if s.kind === "scene"}
                {@render strip(s.scene, d.id, i)}
              {:else}
                <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
                <li class="banner" class:missing={s.kind === "missing"} class:dragging={draggingBanner?.day === d.id && draggingBanner.index === i}
                  class:gap-before={drop?.day === d.id && drop.index === i && !(draggingBanner?.day === d.id && draggingBanner.index === i)}
                  draggable={s.kind === "banner"} title={s.kind === "banner" ? "Drag to move" : undefined}
                  ondragstart={(e) => bannerStart(e, d.id, i)} ondragend={dragEnd}
                  ondragover={(e) => dragOverRow(e, d.id, i)} ondrop={dropHere}>
                  {#if s.kind === "banner"}
                    <span>{s.text}{#if bannerMinutes(s.text)}<span class="banner-min"> · {formatDuration(bannerMinutes(s.text))}</span>{/if}</span>
                    <button class="btn ghost small quiet" onclick={() => run(api.removeBanner(d.id, i))} aria-label="Remove banner {s.text}"><Trash2 size={15} /></button>
                  {:else}
                    <span>A scene here was deleted from the script.</span>
                    <button class="btn ghost small" onclick={() => run(api.moveStrip(s.sid, null, 0))}>Clear</button>
                  {/if}
                </li>
              {/if}
            {/each}
            <li class="drop-end" class:gap-before={drop?.day === d.id && drop.index >= d.strips.length && d.strips.length > 0}>
              {#if d.strips.length === 0}<span class="muted small">Drag scenes here, or use “Move to” on a strip.</span>{/if}
            </li>
          </ul>
          {#if bannerFor === d.id}
            <form class="banner-form" onsubmit={(e) => { e.preventDefault(); void addBanner(d); }}>
              <Select class="banner-pick" bind:value={bannerText} label="Banner"
                options={BANNERS.map(([name, m]) => ({ value: name, label: `${name} · ${formatDuration(m)}` }))} />
              <button class="btn small" type="submit">Add</button>
              <button class="btn ghost small" type="button" onclick={() => (bannerFor = null)}>Cancel</button>
            </form>
          {:else}
            <button class="btn ghost small add-banner" onclick={() => { bannerFor = d.id; bannerText = BANNERS[0][0]; }} title="A banner is a line on the schedule that isn't a scene, like lunch or a company move (the whole crew changing location). Drag it to where it happens; call sheets give it its time.">+ Banner</button>
          {/if}
        </article>
      {:else}
        <div class="card empty-days">
          <p><b>No shoot days yet.</b> Add your first day, then drag scenes onto it.</p>
          <button class="btn primary" onclick={() => run(api.addShootDay())}>+ Add shoot day</button>
        </div>
      {/each}
    </section>
  </div>
</div>

<style>
  .warn-wrap { padding: 0 1.2rem; margin-top: 0.6rem; }
  .warn-wrap:empty { display: none; }
  .view { min-height: var(--pane-h, 100vh); }
  .intro { max-width: var(--page); margin: 1rem auto 0; padding: 0 1.2rem; color: var(--ink-2); font-size: 0.9rem; line-height: 1.6; }
  .legend { display: inline-flex; flex-wrap: wrap; gap: 0.35rem; margin-left: 0.4rem; }
  .chip { background: var(--strip); color: #1c2024; border: 1px solid rgb(0 0 0 / 0.15); border-radius: 6px; padding: 0 0.45rem; font-size: 0.78rem; font-weight: 600; }
  .error { color: var(--danger); max-width: var(--page); margin: 0.5rem auto; padding: 0 1.2rem; }
  .columns { max-width: var(--page); margin: 1rem auto 3rem; padding: 0 1.2rem; display: grid; grid-template-columns: minmax(18rem, 2fr) 3fr; gap: 1rem; align-items: start; }
  .pool { position: sticky; top: 1rem; max-height: calc(var(--pane-h, 100vh) - 2rem); overflow: auto; padding: 0.9rem; }
  .days { display: grid; gap: 1rem; }
  .day { padding: 0.9rem; display: grid; gap: 0.5rem; }
  .day header { display: flex; align-items: center; gap: 0.5rem; flex-wrap: wrap; }
  .day header h3, .day header > .small { white-space: nowrap; }
  :global(.day.flash) { box-shadow: 0 0 0 3px var(--accent); transition: box-shadow 0.6s ease; }
  .day.unit2 { border-left: 4px solid #0090ff; background: color-mix(in srgb, #0090ff 4%, var(--surface)); }
  :global(.select.unit) { width: auto; padding: 0.2rem 0.4rem; font-size: 0.85rem; }
  .day h3, .pool h3 { font-size: 1rem; }
  .pool h3 { margin-bottom: 0.5rem; }
  .spacer { flex: 1; }
  :global(.date-btn.date) { width: auto; padding-block: 0.25rem; }
  .notes { width: 100%; font-size: 0.85rem; }
  .small { font-size: 0.8rem; }
  .btn.small { padding: 0.2rem 0.5rem; font-size: 0.8rem; }
  .strips { list-style: none; margin: 0; padding: 0.25rem; display: grid; gap: 3px; border-radius: var(--radius-sm); min-height: 2.6rem; }
  .strips.target { background: color-mix(in srgb, var(--accent) 8%, transparent); }
  .strip {
    display: grid; grid-template-columns: 2.6rem 3.2rem 1fr minmax(0, 0.8fr) 2.8rem 3.6rem 1.6rem; align-items: center; gap: 0.4rem;
    background: var(--strip); color: #1c2024; border: 1px solid rgb(0 0 0 / 0.18); border-radius: 5px;
    padding: 0.35rem 0.45rem; font-size: 0.82rem; cursor: var(--cur-grab, grab); position: relative;
    transition: transform 0.12s ease, box-shadow 0.12s ease;
  }
  .strip:hover { box-shadow: var(--shadow); transform: translateY(-1px); }
  .strip.dragging { opacity: 0.4; }
  .gap-before { box-shadow: 0 -3px 0 0 var(--accent); }
  .num { font-weight: 800; font: inherit; font-weight: 800; color: inherit; background: none; border: 0; padding: 0; cursor: var(--cur-pointer, pointer); text-align: left; }
  .num:hover { color: var(--accent); text-decoration: underline; }
  .num .ep { font-weight: 600; opacity: 0.65; }
  .ep-filter { display: flex; align-items: center; gap: 0.4rem; margin: 0 0 0.5rem; }
  .ep-filter :global(.field) { padding: 0.2rem 0.4rem; }
  .ie { font-weight: 600; font-size: 0.75rem; }
  .set { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .time { font-weight: 400; }
  .cast { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 0.75rem; }
  .cast .id { display: inline-block; min-width: 1.1em; margin-right: 0.2em; padding: 0 0.2em; border-radius: 3px; background: color-mix(in srgb, var(--ink) 12%, transparent); text-align: center; font-weight: 700; }
  .syn { display: block; font-size: 0.72rem; font-style: italic; color: var(--ink-2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pages { text-align: right; font-variant-numeric: tabular-nums; }
  .est { width: 100%; min-width: 0; font: inherit; font-size: 0.78rem; padding: 0.1rem 0.3rem; border: 1px solid transparent; border-radius: 6px; background: transparent; color: inherit; text-align: right; }
  /* Strips keep dark text in both themes, so the field lightens rather than taking the theme surface. */
  .est:hover, .est:focus { border-color: rgb(0 0 0 / 0.25); background: rgb(255 255 255 / 0.75); outline: none; }
  .est::placeholder { color: #5b6470; }
  .move { position: relative; display: grid; place-items: center; width: 1.6rem; height: 1.4rem; border-radius: 4px; font-weight: 800; opacity: 0.55; }
  .move:hover, .move:focus-within { opacity: 1; background: rgb(0 0 0 / 0.08); }
  .move:focus-within { box-shadow: var(--focus); }
  .move :global(.move-menu) { position: absolute; inset: 0; width: 100%; border: 0; background: none; padding: 0; cursor: var(--cur-pointer, pointer); font: inherit; color: inherit; font-weight: 800; display: grid; place-items: center; }
  .banner[draggable="true"] { cursor: var(--cur-grab, grab); }
  .banner.dragging { opacity: 0.4; }
  .banner { display: flex; align-items: center; justify-content: center; gap: 0.5rem; background: var(--surface-2); border: 1px dashed var(--border); border-radius: 5px; padding: 0.3rem; font-weight: 700; font-size: 0.8rem; }
  .banner.missing { color: var(--danger); border-color: var(--danger); font-weight: 600; }
  .drop-end { min-height: 0.6rem; display: grid; place-items: center; }
  .empty { padding: 0.6rem; }
  .banner-form { display: flex; gap: 0.4rem; align-items: center; }
  .banner-form :global(.banner-pick) { width: auto; min-width: 12rem; }
  .banner-min { font-weight: 500; opacity: 0.7; }
  .add-banner { justify-self: start; }
  .empty-days { padding: 1.4rem; display: grid; gap: 0.8rem; justify-items: start; }
  @media (max-width: 900px) { .columns { grid-template-columns: 1fr; } .pool { position: static; max-height: none; } }
</style>
