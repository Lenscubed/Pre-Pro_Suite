<script lang="ts">
  import BreakdownSheet from "$lib/components/BreakdownSheet.svelte";
  import DepartmentList from "$lib/components/DepartmentList.svelte";
  import Home, { type Nav } from "$lib/components/Home.svelte";
  import DayOutOfDays from "$lib/components/DayOutOfDays.svelte";
  import DailyReports from "$lib/components/DailyReports.svelte";
  import Equipment from "$lib/components/Equipment.svelte";
  import ShotList from "$lib/components/ShotList.svelte";
  import Storyboards from "$lib/components/Storyboards.svelte";
  import CallSheets from "$lib/components/CallSheets.svelte";
  import People from "$lib/components/People.svelte";
  import Stripboard from "$lib/components/Stripboard.svelte";
  import ScriptView from "$lib/components/ScriptView.svelte";
  import Welcome from "$lib/components/Welcome.svelte";
  import type { ProjectSummary } from "$lib/types";
  import { api } from "$lib/api";
  import { proOn } from "$lib/pro";
  import { proState } from "$lib/proState.svelte";
  import { isEditing, listenForRemoteChanges, remote } from "$lib/remote.svelte";
  import { onMount, untrack } from "svelte";
  import Comments from "$lib/components/Comments.svelte";
  import { refreshCounts, thread } from "$lib/comments.svelte";
  import { pictures, refreshPictureCounts } from "$lib/pictures.svelte";
  import Pictures from "$lib/components/Pictures.svelte";
  import { prefs } from "$lib/prefs.svelte";
  import { sectionStyle } from "$lib/sections";

  let summary = $state<ProjectSummary | null>(null);
  let nav = $state<Nav | null>(null);
  let waiting = false;

  // Each page takes its Home card's color, pop-ups included.
  $effect(() => {
    const root = document.documentElement.style;
    for (const v of ["--accent", "--accent-ink", "--focus"]) root.removeProperty(v);
    const style = sectionStyle(summary ? nav?.kind : undefined, prefs.theme);
    for (const decl of style.split(";")) {
      const [k, v] = decl.split(/:(.*)/s).map((x) => x?.trim());
      if (k && v) root.setProperty(k, v);
    }
  });

  onMount(() => {
    listenForRemoteChanges();
    // A refresh held back while someone typed runs once they leave the field.
    const onblur = () => setTimeout(() => waiting && refresh(), 0);
    document.addEventListener("focusout", onblur);
    return () => document.removeEventListener("focusout", onblur);
  });

  $effect(() => {
    if (remote.tick) untrack(refresh);
  });

  $effect(() => {
    proState.pro = summary?.pro ?? null;
  });

  // A comment thread belongs to the screen it was opened on.
  $effect(() => {
    void nav;
    untrack(() => {
      thread.open = null;
      pictures.open = null;
    });
  });

  // Comment badges follow local and remote changes.
  $effect(() => {
    void remote.settled;
    if (summary) untrack(refreshCounts);
    if (summary && proOn(summary.pro, "reference_images")) untrack(refreshPictureCounts);
  });

  // Tell the crew which screen this person is on ("who's in here").
  $effect(() => {
    if (summary) void api.setPlace(nav?.kind ?? "home").catch(() => {});
  });

  async function refresh() {
    if (!summary) return;
    if (isEditing()) {
      waiting = true;
      return;
    }
    waiting = false;
    summary = await api.summary();
    // Screens reload their data; the script editor merges changes itself.
    remote.settled++;
  }
  const palette = $derived(summary?.categories.map((c) => c.category) ?? []);
</script>

{#if summary && pictures.open}
  {#key pictures.open.target}
    <Pictures target={pictures.open.target} title={pictures.open.title} onclose={() => (pictures.open = null)} onchange={refreshPictureCounts} />
  {/key}
{/if}

{#if summary && thread.open}
  {#key thread.open.target}
    <Comments target={thread.open.target} title={thread.open.title} onclose={() => (thread.open = null)} onchange={refreshCounts} />
  {/key}
{/if}

{#if !summary}
  <Welcome onopen={(s) => (summary = s)} />
{:else if nav?.kind === "script"}
  {@const doc = nav.doc}
  <ScriptView {doc} {palette} readOnly={summary.read_only.includes("script")} revisionsOn={proOn(summary.pro, "revisions")} onback={() => (nav = null)} onbreakdown={(sid) => (nav = { kind: "breakdown", doc, sid, fromScript: true })} />
{:else if nav?.kind === "breakdown"}
  {@const doc = nav.doc}
  <BreakdownSheet {doc} {palette} sid={nav.sid ?? null} backTo={nav.fromScript ? "Script" : "Home"} onback={() => (nav = nav?.kind === "breakdown" && nav.fromScript ? { kind: "script", doc } : null)} />
{:else if nav?.kind === "shot_list"}
  <ShotList onback={() => (nav = null)} />
{:else if nav?.kind === "storyboards"}
  <Storyboards onback={() => (nav = null)} onshotlist={() => (nav = { kind: "shot_list" })} />
{:else if nav?.kind === "equipment"}
  <Equipment {palette} costs={proOn(summary.pro, "costs")} onback={() => (nav = null)} />
{:else if nav?.kind === "people"}
  <People tab={nav.tab ?? "cast"} onback={() => (nav = null)} />
{:else if nav?.kind === "call_sheets"}
  <CallSheets onback={() => (nav = null)} onpeople={(tab) => (nav = { kind: "people", tab })} onstripboard={() => (nav = { kind: "stripboard" })} />
{:else if nav?.kind === "stripboard"}
  <Stripboard onback={() => (nav = null)} />
{:else if nav?.kind === "daily_report"}
  <DailyReports readOnly={summary.read_only.includes("stripboard")} onback={() => (nav = null)} onstripboard={() => (nav = { kind: "stripboard" })} />
{:else if nav?.kind === "day_out_of_days"}
  <DayOutOfDays readOnly={summary.read_only.includes("stripboard")} onback={() => (nav = null)} onstripboard={() => (nav = { kind: "stripboard" })} />
{:else if nav?.kind === "department"}
  <DepartmentList {palette} category={nav.category} onback={() => (nav = null)} />
{:else}
  <Home {summary} onsummary={(s) => (summary = s)} onclose={() => { summary = null; thread.open = null; pictures.open = null; }} onnav={(n) => (nav = n)} />
{/if}
