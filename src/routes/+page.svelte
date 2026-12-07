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
  import type { Comment, ProjectSummary } from "$lib/types";
  import { api, inDesktopApp } from "$lib/api";
  import { proOn } from "$lib/pro";
  import { proState } from "$lib/proState.svelte";
  import { isEditing, listenForRemoteChanges, remote } from "$lib/remote.svelte";
  import { onMount, tick, untrack } from "svelte";
  import Comments from "$lib/components/Comments.svelte";
  import AllComments from "$lib/components/AllComments.svelte";
  import PinLayer from "$lib/components/PinLayer.svelte";
  import LinkedPanel from "$lib/components/LinkedPanel.svelte";
  import KnockBar from "$lib/components/KnockBar.svelte";
  import { focusScene, linked } from "$lib/linked.svelte";
  import { openThread, refreshCounts, thread } from "$lib/comments.svelte";
  import { pictures, refreshPictureCounts } from "$lib/pictures.svelte";
  import Pictures from "$lib/components/Pictures.svelte";
  import { prefs } from "$lib/prefs.svelte";
  import { sectionStyle } from "$lib/sections";
  import { back, jump } from "$lib/nav.svelte";
  import QuickJump from "$lib/components/QuickJump.svelte";
  import FieldHelp from "$lib/components/FieldHelp.svelte";
  import type { JumpItem } from "$lib/jump";
  import { setProductionName } from "$lib/fileNames";
  import { rememberProduction } from "$lib/recent";
  import { enableAutoscroll, needsAutoscroll } from "$lib/autoscroll";

  let summary = $state<ProjectSummary | null>(null);
  let nav = $state<Nav | null>(null);
  // Pages reached through a link on another page go back to that page.
  let trail = $state<Nav[]>([]);
  const TITLES: Record<string, string> = {
    script: "Script", breakdown: "Breakdown", department: "Department Lists", stripboard: "Stripboard",
    people: "Cast, Crew, and Locations", call_sheets: "Call Sheets", shot_list: "Shot List",
    storyboards: "Storyboards", equipment: "Equipment", day_out_of_days: "Day Out of Days",
    daily_report: "Production Reports",
  };
  /** Opens a page from another page, remembering where to come back to. */
  function follow(to: Nav) {
    if (nav) trail = [...trail, nav];
    nav = to;
  }
  function goBack() {
    nav = trail.at(-1) ?? null;
    trail = trail.slice(0, -1);
  }
  $effect(() => {
    const prev = trail.at(-1);
    back.label = prev ? TITLES[prev.kind] : "Home";
  });
  let waiting = false;

  // Ctrl+K (Cmd+K on a Mac) opens the quick jump from any page.
  function onkey(e: KeyboardEvent) {
    if (summary && (e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "k") {
      e.preventDefault();
      jump.open = !jump.open;
    }
  }
  function jumpTo(item: JumpItem) {
    jump.open = false;
    trail = [];
    nav = item.to;
  }

  $effect(() => setProductionName(summary?.title ?? ""));
  // Remember it for the start screen (not the demo productions in a browser).
  $effect(() => {
    if (summary && inDesktopApp) rememberProduction(summary.path, summary.title);
  });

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

  /** The open production was just made with New production. */
  let justCreated = $state(false);
  onMount(() => (needsAutoscroll() ? enableAutoscroll() : undefined));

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

  // New comments remember the page they were left on, for the all-comments view.
  $effect(() => {
    thread.link = nav ? JSON.stringify(nav) : "";
  });

  /** Goes to where a thread was left, then opens it there. */
  async function openFromAll(c: Comment) {
    const back = c.link ? (JSON.parse(c.link) as Nav | null) : null;
    if (c.link && JSON.stringify(nav) !== c.link) {
      trail = [];
      nav = back;
      await tick();
    }
    thread.all = false;
    openThread(c.target, c.place || "Comments");
  }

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

  /** Opens a page from the linked panel and scrolls to the scene there. */
  async function fromLinked(to: Nav, focus?: string) {
    if (JSON.stringify(nav) !== JSON.stringify(to)) {
      follow(to);
      await tick();
    }
    if (focus) focusScene(focus);
  }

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

<svelte:window onkeydown={onkey} />
<FieldHelp />

{#if summary && jump.open}
  <QuickJump {summary} onjump={jumpTo} onclose={() => (jump.open = false)} />
{/if}

{#if summary && pictures.open}
  {#key pictures.open.target}
    <Pictures target={pictures.open.target} title={pictures.open.title} onclose={() => (pictures.open = null)} onchange={refreshPictureCounts} />
  {/key}
{/if}

{#if summary && nav}
  <PinLayer />
{/if}

{#if summary}
  <KnockBar />
{/if}

{#if summary && linked.sid && !thread.open && !thread.all}
  <LinkedPanel sid={linked.sid} {palette} documents={summary.documents} onnav={fromLinked} onclose={() => (linked.sid = null)} />
{/if}

{#if summary && thread.all && !thread.open}
  <AllComments onclose={() => (thread.all = false)} onopen={openFromAll} />
{/if}

{#if summary && thread.open}
  {#key thread.open.target}
    <Comments target={thread.open.target} title={thread.open.title} onclose={() => (thread.open = null)} onchange={refreshCounts} />
  {/key}
{/if}

{#if !summary}
  <Welcome onopen={(s, fresh) => { summary = s; justCreated = !!fresh; }} />
{:else if nav?.kind === "script"}
  {@const doc = nav.doc}
  {#key nav}
  <ScriptView {doc} {palette} scene={nav.scene} readOnly={summary.read_only.includes("script")} revisionsOn={proOn(summary.pro, "revisions")} onback={goBack} onbreakdown={(sid) => (nav = { kind: "breakdown", doc, sid, fromScript: true })}
    onshots={(sid) => fromLinked({ kind: "shot_list" }, sid)} onstoryboards={(sid) => fromLinked({ kind: "storyboards" }, sid)} />
  {/key}
{:else if nav?.kind === "breakdown"}
  {@const doc = nav.doc}
  <BreakdownSheet {doc} {palette} sid={nav.sid ?? null} backTo={nav.fromScript ? "Script" : "Home"} onback={() => (nav = nav?.kind === "breakdown" && nav.fromScript ? { kind: "script", doc } : null)} />
{:else if nav?.kind === "shot_list"}
  <ShotList onback={goBack} />
{:else if nav?.kind === "storyboards"}
  <Storyboards onback={goBack} onshotlist={() => follow({ kind: "shot_list" })} />
{:else if nav?.kind === "equipment"}
  <Equipment {palette} costs={proOn(summary.pro, "costs")} onback={goBack} />
{:else if nav?.kind === "people"}
  <People tab={nav.tab ?? "cast"} onback={goBack} />
{:else if nav?.kind === "call_sheets"}
  <CallSheets onback={goBack} onpeople={(tab) => follow({ kind: "people", tab })} onstripboard={() => follow({ kind: "stripboard" })} />
{:else if nav?.kind === "stripboard"}
  <Stripboard onback={goBack} />
{:else if nav?.kind === "daily_report"}
  <DailyReports readOnly={summary.read_only.includes("stripboard")} onback={goBack} onstripboard={() => follow({ kind: "stripboard" })} />
{:else if nav?.kind === "day_out_of_days"}
  <DayOutOfDays readOnly={summary.read_only.includes("stripboard")} onback={goBack} onstripboard={() => follow({ kind: "stripboard" })} />
{:else if nav?.kind === "department"}
  <DepartmentList {palette} category={nav.category} onback={goBack} />
{:else}
  <Home {summary} askDetails={justCreated} onsummary={(s) => (summary = s)} onclose={() => { summary = null; thread.open = null; pictures.open = null; linked.sid = null; }} onnav={(n) => { trail = []; nav = n; justCreated = false; }} />
{/if}
