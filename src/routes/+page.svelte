<script lang="ts">
  import { keep } from "$lib/keep";
  import BreakdownSheet from "$lib/components/BreakdownSheet.svelte";
  import DepartmentList from "$lib/components/DepartmentList.svelte";
  import Home, { type Nav } from "$lib/components/Home.svelte";
  import DayOutOfDays from "$lib/components/DayOutOfDays.svelte";
  import DailyReports from "$lib/components/DailyReports.svelte";
  import ActorTimes from "$lib/components/ActorTimes.svelte";
  import Overheads from "$lib/components/Overheads.svelte";
  import { pageName } from "$lib/words";
  import { confirmSaved } from "$lib/saveStatus.svelte";
  import { undoKey, undoStep } from "$lib/appUndo.svelte";
  import Equipment from "$lib/components/Equipment.svelte";
  import ShotList from "$lib/components/ShotList.svelte";
  import Storyboards from "$lib/components/Storyboards.svelte";
  import CallSheets from "$lib/components/CallSheets.svelte";
  import People from "$lib/components/People.svelte";
  import Stripboard from "$lib/components/Stripboard.svelte";
  import ScriptView from "$lib/components/ScriptView.svelte";
  import Welcome from "$lib/components/Welcome.svelte";
  import type { Clash, Comment, ProjectSummary } from "$lib/types";
  import { api, inDesktopApp } from "$lib/api";
  import { proOn } from "$lib/pro";
  import { proState } from "$lib/proState.svelte";
  import { isEditing, listenForRemoteChanges, remote } from "$lib/remote.svelte";
  import { onMount, tick, untrack } from "svelte";
  import ChatPanel from "$lib/components/ChatPanel.svelte";
  import ContextMenu from "$lib/components/ContextMenu.svelte";
  import PinLayer from "$lib/components/PinLayer.svelte";
  import CommentDock from "$lib/components/CommentDock.svelte";
  import Pane from "$lib/components/Pane.svelte";
  import SectionIcon from "$lib/components/SectionIcon.svelte";
  import { X } from "@lucide/svelte";
  import LinkedPanel from "$lib/components/LinkedPanel.svelte";
  import KnockBar from "$lib/components/KnockBar.svelte";
  import { focusScene, linked } from "$lib/linked.svelte";
  import { refreshCounts, thread, refreshShared } from "$lib/comments.svelte";
  import { pageSurface } from "$lib/pins";
  import { pictures, refreshPictureCounts } from "$lib/pictures.svelte";
  import Pictures from "$lib/components/Pictures.svelte";
  import { prefs } from "$lib/prefs.svelte";
  import { sectionCard, sectionStyle } from "$lib/sections";
  import { CURSOR_KINDS, pointerCss } from "$lib/pointer";
  import { setWallpaper, wallpaper } from "$lib/wallpaper.svelte";
  import { shown } from "$lib/paperwork";
  import { back, jump } from "$lib/nav.svelte";
  import QuickJump from "$lib/components/QuickJump.svelte";
  import FieldHelp from "$lib/components/FieldHelp.svelte";
  import type { JumpItem } from "$lib/jump";
  import { setProductionName } from "$lib/fileNames";
  import { rememberProduction } from "$lib/recent";
  import { enableAutoscroll, needsAutoscroll } from "$lib/autoscroll";
  import { lockOverlayScroll } from "$lib/scrollLock";
  import { revealCard } from "$lib/revealCard";
  import { quietWhileScrolling } from "$lib/scrollQuiet";
  import { forProduction } from "$lib/lastSeen";

  let summary = $state<ProjectSummary | null>(null);
  /** One side of the two-pane view. `trail`: pages reached through a link go back to the page that linked. */
  interface PaneState {
    nav: Nav | null;
    trail: Nav[];
    /** Pages left with Back, for the mouse's Forward button. */
    ahead?: Nav[];
  }
  let panes = $state<PaneState[]>([{ nav: null, trail: [] }]);
  /** The pane you last clicked: new pages, Ctrl+K, and the linked panel open there. */
  let active = $state(0);
  const nav = $derived(panes[active]?.nav ?? null);
  const split = $derived(panes.length > 1);
  // Ctrl (Cmd on a Mac) held on the last click or key opens a page in the other pane.
  let besideAt = 0;
  function noteModifier(e: MouseEvent | KeyboardEvent) {
    besideAt = (e.ctrlKey || e.metaKey) && !e.altKey ? performance.now() : 0;
  }
  function wantsBeside() {
    const yes = besideAt > 0 && performance.now() - besideAt < 1500;
    besideAt = 0;
    return yes;
  }
  /** Opens a page in the other pane, making a second pane if there's only one. */
  function openBeside(to: Nav | null) {
    const other = panes.length === 1 ? 1 : 1 - active;
    panes[other] = { nav: to, trail: [] };
    active = other;
  }
  function closePane(i: number) {
    panes.splice(i, 1);
    active = 0;
  }
  /** Opens a page in a pane, from Home or a jump; Ctrl opens it beside. */
  function go(to: Nav | null, i = active) {
    if (to && wantsBeside()) return openBeside(to);
    panes[i] = { nav: to, trail: [] };
  }
  /** Opens a page from another page, remembering where to come back to. */
  function follow(to: Nav, i = active) {
    if (wantsBeside()) return openBeside(to);
    const p = panes[i];
    if (p.nav) p.trail = [...p.trail, p.nav];
    p.nav = to;
    p.ahead = [];
  }
  /** "Fix in…" on Things to Check: opens the page, at the row when there is one. */
  function fixCheck(c: Clash, i = active) {
    if (c.fix_in === "equipment") return follow({ kind: "equipment" }, i);
    if (c.fix_in === "stripboard") return follow({ kind: "stripboard" }, i);
    const tab = ["no_address", "no_hospital", "set_two_units"].includes(c.kind) ? "locations" : "cast";
    follow({ kind: "people", tab, focus: c.subject || undefined }, i);
  }

  function goBack(i = active) {
    const p = panes[i];
    if (p.nav) p.ahead = [...(p.ahead ?? []), p.nav];
    p.nav = p.trail.at(-1) ?? null;
    p.trail = p.trail.slice(0, -1);
  }
  function goForward(i = active) {
    const p = panes[i];
    const to = p.ahead?.at(-1);
    if (!to) return;
    if (p.nav) p.trail = [...p.trail, p.nav];
    p.nav = to;
    p.ahead = p.ahead!.slice(0, -1);
  }
  /** The mouse's side buttons go back and forward, like a web browser. Not while a pop-up is open. */
  let resizeTimer: ReturnType<typeof setTimeout> | undefined;
  function onResize() {
    document.documentElement.classList.add("resizing");
    clearTimeout(resizeTimer);
    resizeTimer = setTimeout(() => document.documentElement.classList.remove("resizing"), 200);
  }
  function onMouseNav(e: MouseEvent) {
    if (e.button !== 3 && e.button !== 4) return;
    e.preventDefault();
    if (!summary || document.querySelector("dialog[open], [role=dialog], [aria-modal=true]")) return;
    if (e.button === 3) {
      if (panes[active].nav) goBack();
    } else goForward();
  }
  const backLabel = (i: number) => {
    const prev = panes[i]?.trail.at(-1);
    return prev ? pageName(prev.kind) : "Home";
  };
  $effect(() => {
    back.label = backLabel(active);
  });
  const tabTitle = (n: Nav | null) => (!n ? "Home" : n.kind === "script" || n.kind === "breakdown" ? `${pageName(n.kind)} · ${n.doc.title}` : pageName(n.kind));
  let waiting = false;

  // Ctrl+K (Cmd+K on a Mac) opens the quick jump from any page.
  // Ctrl+\ opens a second pane (Home) or closes the other one.
  function onkey(e: KeyboardEvent) {
    // Ctrl+S: editors save themselves (and stop the event); anywhere else
    // everything is already saved, so just say so.
    if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "s") {
      e.preventDefault();
      setTimeout(() => confirmSaved());
    }
    // Ctrl+Z / Ctrl+Shift+Z on list pages, tables, and the stripboard. Text
    // boxes, the script editor, and pop-up editors keep their own undo.
    const step = summary ? undoKey(e) : null;
    if (step && !isEditing() && panes[active]?.nav?.kind !== "script" && !document.querySelector("dialog[open], [aria-modal=true]")) {
      e.preventDefault();
      void undoStep(step === "undo");
    }
    if (summary && (e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "k") {
      e.preventDefault();
      jump.open = !jump.open;
    }
    if (summary && (e.ctrlKey || e.metaKey) && !e.altKey && e.key === "\\") {
      e.preventDefault();
      if (split) closePane(1 - active);
      else openBeside(null);
    }
  }
  function jumpTo(item: JumpItem) {
    jump.open = false;
    go(item.to);
  }

  $effect(() => setProductionName(summary?.title ?? ""));
  // The script editor keeps its own undo: while it's open, its changes stay
  // out of Ctrl+Z on other pages.
  const scriptOpen = $derived(!!summary && panes.some((p) => p.nav?.kind === "script"));
  $effect(() => {
    const paused = scriptOpen;
    untrack(() => void api.setUndoPaused(paused).catch(() => {}));
  });
  // Remember it for the start screen (not the demo productions in a browser).
  $effect(() => {
    if (summary && inDesktopApp) rememberProduction(summary.path, summary.title);
  });
  // Pages redraw from what they showed last time, for this production only.
  $effect(() => forProduction(summary?.path));

  // Each page takes its Home card's color, pop-ups included.
  $effect(() => {
    const root = document.documentElement.style;
    for (const v of ["--accent", "--accent-ink", "--focus"]) root.removeProperty(v);
    const style = sectionStyle(summary ? nav?.kind : undefined, prefs.theme);
    for (const decl of style.split(";")) {
      const [k, v] = decl.split(/:(.*)/s).map((x) => x?.trim());
      if (k && v) root.setProperty(k, v);
    }
    // The pointer takes the same color, rimmed in the page background color.
    // (The theme goes on first: this runs before the layout applies it, and
    // read the old theme's colors, e.g. a light pointer on the dark Welcome.)
    document.documentElement.dataset.theme = prefs.theme;
    const css = getComputedStyle(document.documentElement);
    const accent = css.getPropertyValue("--accent").trim();
    const dark = prefs.theme === "dark";
    try {
      for (const [k, v] of Object.entries(pointerCss(accent, dark, css.getPropertyValue("--bg").trim()))) root.setProperty(`--cur-${k}`, v);
    } catch {
      CURSOR_KINDS.forEach((k) => root.removeProperty(`--cur-${k}`));
    }
  });

  // The production's wallpaper, behind every page.
  $effect(() => {
    void remote.settled;
    if (!summary) return untrack(() => setWallpaper(""));
    untrack(() => api.productionInfo().then((i) => setWallpaper(i.wallpaper ?? ""), () => {}));
  });

  /** The open production was just made with New production. */
  let justCreated = $state(false);
  onMount(() => (needsAutoscroll() ? enableAutoscroll() : undefined));
  onMount(lockOverlayScroll);
  onMount(quietWhileScrolling);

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

  // New comments remember the page they were left on; "This page" in the
  // chat covers every page on screen (both sides of the split view).
  $effect(() => {
    thread.link = nav ? JSON.stringify(nav) : "";
    thread.here = panes.map((p) => (p.nav ? JSON.stringify(p.nav) : ""));
  });

  /** From the chat: goes to the page a thread was left on; its pin shows there. */
  async function goToComment(c: Comment) {
    const to = c.link ? (JSON.parse(c.link) as Nav | null) : null;
    if (c.link && JSON.stringify(nav) !== c.link) {
      panes[active] = { nav: to, trail: [] };
      await tick();
    }
    thread.view = "here";
    thread.selected = c.id;
  }

  // One thing's comments belong to the screen they were opened on.
  $effect(() => {
    void nav;
    untrack(() => {
      thread.open = null;
      thread.draft = null;
      pictures.open = null;
    });
  });

  // Pop-ups move aside for the chat panel (see ChatPanel.svelte).
  $effect(() => {
    document.documentElement.classList.toggle("chat-open", !!summary && thread.panel);
  });

  // Comments show once the production is shared.
  $effect(() => {
    if (summary?.path) untrack(refreshShared);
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
    const shown = panes.some((p) => JSON.stringify(p.nav) === JSON.stringify(to));
    if (!shown) {
      keepLinked = true;
      follow(to);
      await tick();
    }
    if (focus) focusScene(focus);
  }

  // Leaving a page closes the linked panel (unless the panel itself led
  // there), and coming back Home keeps the card you just left in view.
  let keepLinked = false;
  let lastNavs: string[] = [];
  $effect(() => {
    const now = panes.map((p) => JSON.stringify(p.nav));
    untrack(() => {
      const changed = now.some((n, i) => n !== lastNavs[i]) || now.length !== lastNavs.length;
      panes.forEach((p, i) => {
        const before = lastNavs[i] ? (JSON.parse(lastNavs[i]) as Nav | null) : null;
        if (p.nav && lastNavs[i] !== now[i] && lastNavs.length) {
          // A new page starts at its top, wherever Home was scrolled to.
          tick().then(() => {
            if (panes.length === 1) window.scrollTo({ top: 0 });
            else document.querySelectorAll<HTMLElement>(".panes .col")[i]?.querySelector<HTMLElement>(".pane")?.scrollTo({ top: 0 });
          });
        }
        if (before && !p.nav) {
          const key = before.kind === "department" ? "departments" : before.kind;
          tick().then(() =>
            revealCard(() => document.querySelector<HTMLElement>(`.pane:nth-child(${i + 1}) [data-card="${CSS.escape(key)}"], [data-card="${CSS.escape(key)}"]`)),
          );
        }
      });
      if (changed && lastNavs.length && !keepLinked) linked.sid = null;
      keepLinked = false;
      lastNavs = now;
    });
  });

  async function refresh() {
    if (!summary) return;
    if (isEditing()) {
      waiting = true;
      return;
    }
    waiting = false;
    summary = keep(summary, await api.summary());
    // Screens reload their data; the script editor merges changes itself.
    remote.settled++;
  }
  const palette = $derived(summary?.categories.map((c) => c.category) ?? []);
</script>

<svelte:window onkeydown={onkey} onresize={onResize} onmouseup={onMouseNav} onauxclick={(e) => (e.button === 3 || e.button === 4) && e.preventDefault()} onpointerdowncapture={noteModifier} onkeydowncapture={noteModifier} />
<FieldHelp />
<ContextMenu />

{#if summary && jump.open}
  <QuickJump {summary} onjump={jumpTo} onclose={() => (jump.open = false)} />
{/if}

{#if summary && pictures.open}
  {#key pictures.open.target}
    <Pictures target={pictures.open.target} title={pictures.open.title} onclose={() => (pictures.open = null)} onchange={refreshPictureCounts} />
  {/key}
{/if}

{#if summary}
  <PinLayer />
{/if}
{#if summary && thread.shared}
  <CommentDock />
{/if}

{#if summary}
  <KnockBar />
{/if}

{#if summary && linked.sid && !thread.panel}
  <LinkedPanel sid={linked.sid} {palette} documents={summary.documents} onnav={fromLinked} onclose={() => (linked.sid = null)} />
{/if}

{#if summary && thread.panel}
  <ChatPanel ongo={goToComment} />
{/if}

{#snippet page(i: number)}
  {@const pane = panes[i]}
  {@const nav = pane.nav}
  {#if !summary}
    <!-- closed -->
  {:else if nav?.kind === "script"}
    {@const doc = nav.doc}
    {#key nav}
    <ScriptView {doc} {palette} scene={nav.scene} readOnly={summary.read_only.includes("script")} revisionsOn={proOn(summary.pro, "revisions")} onback={() => goBack(i)} onbreakdown={(sid) => follow({ kind: "breakdown", doc, sid, fromScript: true }, i)}
      onshots={(sid) => fromLinked({ kind: "shot_list" }, sid)} onstoryboards={(sid) => fromLinked({ kind: "storyboards" }, sid)} />
    {/key}
  {:else if nav?.kind === "breakdown"}
    {@const doc = nav.doc}
    <BreakdownSheet {doc} {palette} sid={nav.sid ?? null} backTo={nav.fromScript ? "Script" : backLabel(i)} onback={() => goBack(i)} />
  {:else if nav?.kind === "shot_list"}
    <ShotList onback={() => goBack(i)} onstoryboards={() => follow({ kind: "storyboards" }, i)} />
  {:else if nav?.kind === "storyboards"}
    <Storyboards onback={() => goBack(i)} onshotlist={() => follow({ kind: "shot_list" }, i)}
      onoverhead={shown(sectionCard("overheads")!, summary.pro) ? (f) => follow({ kind: "overheads", frame: f.id }, i) : undefined} />
  {:else if nav?.kind === "overheads"}
    {#key nav}
    <Overheads frame={nav.frame ?? null} readOnly={summary.read_only_areas.includes("equipment")} onback={() => goBack(i)}
      onstoryboards={() => follow({ kind: "storyboards" }, i)} onequipment={() => follow({ kind: "equipment" }, i)} onshotlist={() => follow({ kind: "shot_list" }, i)} />
    {/key}
  {:else if nav?.kind === "equipment"}
    <Equipment {palette} costs={proOn(summary.pro, "costs")} readOnly={summary.read_only_areas.includes("equipment")} onback={() => goBack(i)} />
  {:else if nav?.kind === "people"}
    <People tab={nav.tab ?? "cast"} focus={nav.focus} onback={() => goBack(i)} />
  {:else if nav?.kind === "call_sheets"}
    <CallSheets onback={() => goBack(i)} onpeople={(tab) => follow({ kind: "people", tab }, i)} onstripboard={() => follow({ kind: "stripboard" }, i)} onfix={(c) => fixCheck(c, i)} />
  {:else if nav?.kind === "stripboard"}
    <Stripboard onback={() => goBack(i)} onfix={(c) => fixCheck(c, i)} />
  {:else if nav?.kind === "daily_report"}
    <DailyReports readOnly={summary.read_only.includes("stripboard")} onback={() => goBack(i)} onstripboard={() => follow({ kind: "stripboard" }, i)} />
  {:else if nav?.kind === "exhibit_g"}
    <ActorTimes readOnly={summary.read_only_areas.includes("call_sheets")} onback={() => goBack(i)} onstripboard={() => follow({ kind: "stripboard" }, i)} />
  {:else if nav?.kind === "day_out_of_days"}
    <DayOutOfDays readOnly={summary.read_only.includes("stripboard")} onback={() => goBack(i)} onstripboard={() => follow({ kind: "stripboard" }, i)} />
  {:else if nav?.kind === "department"}
    <DepartmentList {palette} category={nav.category} onback={() => goBack(i)} />
  {:else}
    <Home {summary} askDetails={justCreated && i === 0} onsummary={(s) => (summary = s)}
      onclose={() => { summary = null; panes = [{ nav: null, trail: [] }]; active = 0; thread.open = null; thread.panel = false; thread.draft = null; pictures.open = null; linked.sid = null; }}
      onnav={(n) => { go(n, i); justCreated = false; }} onbeside={split ? undefined : () => openBeside(null)} />
  {/if}
{/snippet}

{#if !summary}
  <Welcome onopen={(s, fresh) => { summary = s; justCreated = !!fresh; }} />
{:else}
  <div class="panes" class:split>
    {#each panes as p, i (i)}
      {@const kind = p.nav?.kind}
      <div class="col" class:active={split && i === active} style={split ? sectionStyle(kind, prefs.theme) : ""}>
        {#if split}
          <div class="tab" role="tab" aria-selected={i === active}>
            <button class="tab-name" onclick={() => (active = i)}>
              {#if kind}<SectionIcon page={kind} />{:else}<img src="/app-logo.svg" alt="" width="18" height="18" />{/if}
              <span>{tabTitle(p.nav)}</span>
            </button>
            <button class="btn ghost small icon-only tab-x" onclick={() => closePane(i)} aria-label="Close this side" title="Close this side (Ctrl+\ closes the other one)"><X size={14} /></button>
          </div>
        {/if}
        <Pane backLabel={backLabel(i)} active={i === active} {split} style={split ? sectionStyle(kind, prefs.theme) : ""} onactivate={() => (active = i)} onhome={() => (panes[i] = { nav: null, trail: [], ahead: p.nav ? [p.nav] : [] })}>
          <div class="pin-surface" data-pin-surface={pageSurface(p.nav)} data-pin-label={tabTitle(p.nav)} data-pin-link={p.nav ? JSON.stringify(p.nav) : ""}>
            {@render page(i)}
          </div>
        </Pane>
      </div>
    {/each}
  </div>
{/if}

{#if summary && wallpaper.url}
  <div class="wallpaper" aria-hidden="true" style:background-image="url({wallpaper.url})"></div>
{/if}

<style>
  /* Blurred and covered with the page color, so it sets a mood without
     getting in the way of reading. */
  .wallpaper {
    position: fixed; inset: 0; z-index: -1; pointer-events: none;
    /* The picture is already blurred (shrunk, see wallpaper.svelte.ts): no live filter. */
    background-size: cover; background-position: center;
  }
  .wallpaper::after { content: ""; position: absolute; inset: 0; background: color-mix(in srgb, var(--bg) 74%, transparent); }
  .panes.split { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 0.5rem; padding: 0.5rem; height: 100vh; box-sizing: border-box; }
  .col { min-width: 0; }
  .pin-surface { position: relative; }
  .panes.split .col {
    position: relative; isolation: isolate; display: flex; flex-direction: column; min-height: 0; border-radius: 14px; overflow: hidden;
    background: color-mix(in srgb, var(--bg) 60%, transparent); border: 1px solid var(--border);
  }
  /* The outline sits on top of everything in the column (sticky bars included), around the tab too. */
  .panes.split .col::after {
    content: ""; position: absolute; inset: 0; border-radius: inherit; pointer-events: none; z-index: 60;
    box-shadow: inset 0 0 0 2px transparent; transition: box-shadow 0.15s ease;
  }
  .panes.split .col.active::after { box-shadow: inset 0 0 0 2px var(--accent); }
  .panes.split .col :global(.pane) { --pane-h: calc(100vh - 1rem - 2.4rem - 2px); flex: 1; min-height: 0; }
  .tab { flex: none; display: flex; align-items: center; gap: 0.2rem; padding: 0 0.5rem; height: 2.4rem; min-width: 0; color: var(--muted); background: var(--surface-2); border-bottom: 1px solid var(--border); }
  .col.active .tab { background: var(--surface); color: var(--ink); }
  .tab-name { flex: 1; min-width: 0; display: flex; align-items: center; gap: 0.45rem; background: none; border: 0; font: inherit; font-weight: 650; font-size: 0.86rem; color: inherit; cursor: var(--cur-pointer, pointer); text-align: left; padding: 0.2rem; }
  .tab-name span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tab-name :global(.section-icon) { width: 24px; height: 24px; border-radius: 7px; }
  .tab-x { padding: 0.2rem; }
  @media (max-width: 1000px) {
    .panes.split { grid-template-columns: minmax(0, 1fr); grid-template-rows: auto minmax(0, 1fr); }
    .panes.split .col:not(.active) { order: -1; }
    .panes.split .col:not(.active) :global(.pane) { display: none; }
  }
</style>
