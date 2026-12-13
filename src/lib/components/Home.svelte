<script lang="ts" module>
  import type { DocumentMeta } from "$lib/types";

  export type Nav =
    | { kind: "script"; doc: DocumentMeta; scene?: number }
    | { kind: "breakdown"; doc: DocumentMeta; sid?: string | null; fromScript?: boolean }
    | { kind: "department"; category?: string }
    | { kind: "stripboard" }
    | { kind: "people"; tab?: "cast" | "crew" | "locations"; focus?: string }
    | { kind: "call_sheets" }
    | { kind: "shot_list" }
    | { kind: "storyboards" }
    | { kind: "equipment" }
    | { kind: "day_out_of_days" }
    | { kind: "daily_report" }
    | { kind: "exhibit_g" }
    | { kind: "overheads"; frame?: string };
</script>

<script lang="ts">
  import { keep } from "$lib/keep";
  import AccessibilityButton from "./AccessibilityButton.svelte";
  import About from "./About.svelte";
  import PackageButton from "./PackageButton.svelte";
  import ProductionDetails from "./ProductionDetails.svelte";
  import Me from "./Me.svelte";
  import Team from "./Team.svelte";
  import { cameFrom, jump } from "$lib/nav.svelte";
  import { onMount, untrack } from "svelte";
  import { remote } from "$lib/remote.svelte";
  import { api, errorText, inDesktopApp, pickScriptFile } from "$lib/api";
  import { toBase64 } from "$lib/base64";
  import { PAPERWORK, STAGES, nextSteps, shown, type PaperworkCard as Card } from "$lib/paperwork";
  import ChoosePaperwork from "./ChoosePaperwork.svelte";
  import ProductionType from "./ProductionType.svelte";
  import { proOn } from "$lib/pro";
  import { prefs } from "$lib/prefs.svelte";
  import type { Access, ProductionInfo, ProjectSummary } from "$lib/types";
  import ProductionLook from "./ProductionLook.svelte";
  import { setWallpaper } from "$lib/wallpaper.svelte";
  import Modal from "./Modal.svelte";
  import Select from "./Select.svelte";
  import { Columns2, EyeOff, FileUp, MessagesSquare, Trash2 } from "@lucide/svelte";
  import { thread } from "$lib/comments.svelte";
  import type { ImportDraft } from "$lib/types";
  import { PRODUCTION_ICONS, lookOf } from "$lib/productionLook";
  import { pictureUrl, thumbnail } from "$lib/pictures.svelte";
  import { rememberProduction } from "$lib/recent";
  import { textOn } from "$lib/color";
  import Catalog from "./Catalog.svelte";
  import NextSteps from "./NextSteps.svelte";
  import UpdateButton from "./UpdateButton.svelte";
  import Versions from "./Versions.svelte";
  import PaperworkCard from "./PaperworkCard.svelte";
  import Palette from "./Palette.svelte";
  import Sharing from "./Sharing.svelte";
  import ProToolsPanel from "./ProToolsPanel.svelte";
  import Episodes from "./Episodes.svelte";
  import { History, Search, Settings as SettingsIcon, Users, X } from "@lucide/svelte";
  import Settings, { type SettingsRow } from "./Settings.svelte";
  import Tour from "./Tour.svelte";
  const jumpKey = typeof navigator !== "undefined" && /Mac/.test(navigator.platform) ? "⌘K" : "Ctrl+K";

  let { summary, onclose, onnav, onsummary, onbeside, askDetails = false }: {
    summary: ProjectSummary;
    /** Just created: offer Production details as an optional second step. */
    askDetails?: boolean;
    onclose: () => void;
    onnav: (n: Nav) => void;
    /** Opens a second page beside this one; left out when already side by side. */
    onbeside?: () => void;
    /** The project's settings changed here (pro tools), for other screens. */
    onsummary?: (s: ProjectSummary) => void;
  } = $props();

  let importing = $state(false);
  let sharing = $state(false);
  let teamOpen = $state(false);
  let proOpen = $state(false);
  let choosing = $state(false);
  let settingsOpen = $state(false);
  let detailsOpen = $state(false);
  let versionsOpen = $state(false);
  let accessOpen = $state(false);
  let aboutOpen = $state(false);
  let retyping = $state(false);
  let welcomed = $state(false);
  // The sample production offers a short tour the first time it opens.
  // The tour runs once, on the first production opened (after a new one's setup questions).
  let touring = $state(untrack(() => !prefs.tourSeen));
  function pickSetting(row: SettingsRow) {
    if (row === "type") retyping = true;
    else if (row === "look") lookOpen = true;
    else if (row === "details") detailsOpen = true;
    else if (row === "paperwork") choosing = true;
    else if (row === "advanced") proOpen = true;
    else if (row === "versions") versionsOpen = true;
    else if (row === "tour") { settingsOpen = false; touring = true; }
    else if (row === "about") aboutOpen = true;
    else accessOpen = true;
  }
  // A new production first says what kind it is, then adds its details.
  let typing = $state(untrack(() => askDetails));
  let syncing = $state(false);
  /** Connected right now (the live dot), not just set up to share. */
  let live = $state(false);
  let myAccess = $state<Access | null>(null);

  async function checkSync() {
    try {
      const [f, srv] = await Promise.all([api.syncStatus(), api.serverStatus()]);
      syncing = !!f.folder || !!srv.url;
      live = !!f.folder || srv.connected;
      thread.shared = syncing;
      const next = srv.url ? srv.access : null;
      // Same access: keep the same object, so nothing redraws for it.
      if (JSON.stringify(next) !== JSON.stringify(myAccess)) myAccess = next;
    } catch {
      syncing = false;
    }
  }
  // Hosting starts a moment after the production opens: follow the status
  // as it changes instead of only looking once.
  onMount(() => {
    checkSync();
    let unlisten: (() => void) | undefined;
    if (inDesktopApp) import("@tauri-apps/api/event").then(({ listen }) => listen("sync-status", checkSync)).then((u) => (unlisten = u), () => {});
    const t = setInterval(checkSync, 5000);
    return () => { clearInterval(t); unlisten?.(); };
  });
  let fileInput = $state<HTMLInputElement>();

  // A script file waiting for "New draft of an episode, or a new episode?"
  let pendingFile = $state<File | null>(null);
  let draftOf = $state("");
  let asNew = $state(false);
  let draftNote = $state("");

  /**
   * Importing into a production that already has a script makes a new draft
   * of it (tags stay where the words didn't change). With TV episodes on, or
   * several scripts already, the person picks which, or a new episode.
   */
  async function importFile(e: Event) {
    const file = (e.currentTarget as HTMLInputElement).files?.[0];
    if (fileInput) fileInput.value = "";
    if (file) return importPicked(file);
  }

  // The desktop app uses the system's own file chooser, which lists PDFs and
  // Word files too (the web picker on Linux showed only plain text).
  async function chooseScript() {
    if (!inDesktopApp) return fileInput?.click();
    try {
      const file = await pickScriptFile();
      if (file) await importPicked(file);
    } catch (e) {
      error = errorText(e);
    }
  }

  async function importPicked(file: File) {
    const ext = file.name.toLowerCase().split(".").pop() ?? "";
    if (ext === "doc") {
      error = "That's an old Word file: open it in Word and save it as .docx first.";
      return;
    }
    if (!scripts.length) return runImport(file, null);
    if (proOn(s.pro, "tv_episodes") || scripts.length > 1) {
      pendingFile = file;
      draftOf = scripts[0].id;
      asNew = false;
      return;
    }
    return runImport(file, scripts[0].id);
  }

  async function runImport(file: File, into: string | null) {
    pendingFile = null;
    importing = true;
    error = "";
    draftNote = "";
    try {
      const ext = file.name.toLowerCase().split(".").pop() ?? "";
      const binary = ext === "pdf" || ext === "docx";
      const bytes = async () => toBase64(new Uint8Array(await file.arrayBuffer()));
      if (into) {
        // Stay here and say what changed; the script is one click away.
        const d: ImportDraft = binary ? await api.importDraftFile(into, await bytes()) : await api.importDraft(into, await file.text());
        draftNote = draftSummary(d);
        await refresh();
      } else {
        const r = binary ? await api.importScriptFile(await bytes(), file.name) : await api.importScript(await file.text(), file.name);
        await refresh();
        onnav({ kind: "script", doc: r.document });
      }
    } catch (err) {
      error = errorText(err);
    } finally {
      importing = false;
    }
  }

  function draftSummary(d: ImportDraft): string {
    const c = d.changes;
    const parts = [
      `${c.changed} paragraph${c.changed === 1 ? "" : "s"} changed`,
      c.new_scenes ? `${c.new_scenes} new scene${c.new_scenes === 1 ? "" : "s"}` : "",
      c.removed_scenes ? `${c.removed_scenes} scene${c.removed_scenes === 1 ? "" : "s"} cut` : "",
    ].filter(Boolean);
    return `New draft: ${parts.join(", ")}. Tags stayed on the words that didn't change.`;
  }

  async function startScript() {
    importing = true;
    error = "";
    try {
      const r = await api.newScript(s.title);
      await refresh();
      onnav({ kind: "script", doc: r.document });
    } catch (err) {
      error = errorText(err);
    } finally {
      importing = false;
    }
  }

  const openThreads = $derived(Object.values(thread.counts).reduce((a, b) => a + b, 0));
  let current = $state<ProjectSummary | null>(null);
  const s = $derived(current ?? summary);
  // The production's own icon, color, and banner (Production Look).
  let info = $state<ProductionInfo | null>(null);
  let lookOpen = $state(false);
  let bannerUrl = $state("");
  let photoUrl = $state("");
  $effect(() => {
    const p = info?.photo ?? "";
    photoUrl = "";
    if (p) pictureUrl(p).then((u) => info?.photo === p && (photoUrl = u), () => {});
  });
  const look = $derived(lookOf(info, s.title));
  const LookIcon = $derived(PRODUCTION_ICONS[look.icon]);
  $effect(() => {
    const b = info?.banner ?? "";
    bannerUrl = "";
    if (b) pictureUrl(b).then((u) => info?.banner === b && (bannerUrl = u), () => {});
  });
  let bannerThumb = $state("");
  $effect(() => {
    const u = bannerUrl;
    if (!u) { bannerThumb = ""; return; }
    thumbnail(u).then((t) => bannerUrl === u && (bannerThumb = t));
  });
  let shootDays = $state(0);
  let sentDays = $state(0);
  let nextShoot = $state<string | undefined>(undefined);
  // What the start screen's card shows for this production.
  $effect(() => {
    if (!info || !inDesktopApp) return;
    const st = nextSteps(s.element_total, scripts.length, shootDays, sentDays, thread.shared);
    rememberProduction(s.path, s.title, {
      icon: look.icon, color: look.color, photo: photoUrl, banner: bannerThumb, next: nextShoot,
      steps: [st.filter((x) => x.done).length, st.length],
    });
  });
  // Counts may have changed while another screen was open.
  onMount(refresh);
  $effect(() => {
    if (remote.settled) untrack(refresh);
  });
  let error = $state("");
  /** The script waiting for "Delete" to be confirmed. */
  let deleting = $state<DocumentMeta | null>(null);
  /** Also delete the breakdown things only this script tagged. */
  let alsoTags = $state(false);
  async function removeScript(d: DocumentMeta) {
    try {
      const before = new Set(await api.unusedElements());
      await api.removeScript(d.id);
      if (alsoTags) {
        // Things that became unused just now were tagged only in this script.
        for (const id of await api.unusedElements()) if (!before.has(id)) await api.removeElement(id);
      }
      deleting = null;
      await refresh();
    } catch (e) {
      error = errorText(e);
      deleting = null;
    }
  }

  async function refresh() {
    try {
      const fresh = await api.summary();
      current = keep<ProjectSummary | null>(current, fresh);
      // Keep the app's copy current too (quick jump, palette, titles).
      onsummary?.(current ?? fresh);
      info = keep(info, await api.productionInfo().catch(() => info));
      const days = (await api.board()).days;
      shootDays = days.length;
      const today = new Date().toISOString().slice(0, 10);
      nextShoot = days.map((d) => d.date).filter((d) => d && d >= today).sort()[0];
      const sent = new Set(await api.sentCallSheets().catch(() => [] as string[]));
      sentDays = days.filter((d) => sent.has(d.id)).length;
    } catch (e) {
      error = errorText(e);
    }
  }

  /** "Show me" in Advanced Production Tools: open the page the tool is on. */
  function showTool(section: string, key: string) {
    proOpen = false;
    if (section === "script") {
      if (key === "revisions" && scripts[0]) onnav({ kind: "script", doc: scripts[0] });
      // TV episodes live on the Script card right here.
      return;
    }
    if (section === "people") onnav({ kind: "people", tab: key === "location_packets" ? "locations" : "cast" });
    else onnav({ kind: section } as Nav);
  }

  async function close() {
    await api.closeProject();
    onclose();
  }

  async function goBack() {
    try {
      const n = await api.openProject(cameFrom.path);
      Object.assign(cameFrom, { path: "", title: "", version: "" });
      current = n;
      onsummary?.(n);
    } catch (e) {
      error = errorText(e);
    }
  }

  const producer = $derived(!s.access || s.access.startsWith("Producer"));
  const palette = $derived(s.categories.map((c) => c.category));
  const scripts = $derived(s.documents.filter((d) => d.kind === "script"));
</script>

{#snippet paper(card: Card)}
      {#if card.key === "script"}
        <PaperworkCard {card} place="script" tour="script">
          {#if proOn(s.pro, "tv_episodes") && scripts.length}
            <Episodes {scripts} onopen={(d) => onnav({ kind: "script", doc: d })} />
          {/if}
          <div class="script-actions">
            {#if !proOn(s.pro, "tv_episodes")}
              {#each scripts as d (d.id)}
                <span class="doc-pair">
                  <button class="btn small doc" onclick={() => onnav({ kind: "script", doc: d })}>{d.title}</button>
                  <button class="btn small quiet icon-only del" onclick={() => { alsoTags = false; deleting = d; }} title="Delete this script" aria-label="Delete {d.title}"><Trash2 size={14} /></button>
                </span>
              {/each}
            {/if}
            <button class="btn small" onclick={chooseScript} disabled={importing} title={scripts.length ? "Bring in a newer version of the script. Your tags stay where the words didn't change." : undefined}>
              {importing ? "Importing…" : !scripts.length ? "Import a script…" : proOn(s.pro, "tv_episodes") ? "Import…" : "Import a new draft…"}
            </button>
            {#if !scripts.length}
              <button class="btn small" onclick={startScript} disabled={importing}>Start a new script</button>
            {/if}
            <input bind:this={fileInput} type="file" accept=".fountain,.spmd,.txt,.fdx,.pdf,.docx,.doc,text/plain,application/pdf,application/vnd.openxmlformats-officedocument.wordprocessingml.document,application/msword" onchange={importFile} hidden />
          </div>
          {#if draftNote}<p class="small muted" role="status">{draftNote}</p>{/if}
        </PaperworkCard>
      {:else if card.key === "breakdown"}
        {#if scripts.length > 1}
          <PaperworkCard {card} place="breakdown">
            <div class="script-actions">
              {#each scripts as d (d.id)}
                <button class="btn small doc" onclick={() => onnav({ kind: "breakdown", doc: d })}>{d.title}</button>
              {/each}
            </div>
          </PaperworkCard>
        {:else if scripts[0]}
          <PaperworkCard {card} place="breakdown" onopen={() => onnav({ kind: "breakdown", doc: scripts[0] })} />
        {:else}
          <PaperworkCard {card}><span class="small muted">Import a script first.</span></PaperworkCard>
        {/if}
      {:else if card.key === "shot_list"}
        <PaperworkCard {card} place="shot_list" onopen={() => onnav({ kind: "shot_list" })} />
      {:else if card.key === "storyboards"}
        <PaperworkCard {card} place="storyboards" onopen={() => onnav({ kind: "storyboards" })} />
      {:else if card.key === "equipment"}
        <PaperworkCard {card} place="equipment" onopen={() => onnav({ kind: "equipment" })} />
      {:else if card.key === "call_sheets"}
        <PaperworkCard {card} place="call_sheets" onopen={() => onnav({ kind: "call_sheets" })} />
      {:else if card.key === "people"}
        <PaperworkCard {card} place="people" onopen={() => onnav({ kind: "people" })} />
      {:else if card.key === "stripboard"}
        <PaperworkCard {card} place="stripboard" onopen={() => onnav({ kind: "stripboard" })} />
      {:else if card.key === "daily_report"}
        <PaperworkCard {card} place="daily_report" onopen={() => onnav({ kind: "daily_report" })} />
      {:else if card.key === "overheads"}
        <PaperworkCard {card} place="overheads" onopen={() => onnav({ kind: "overheads" })} />
      {:else if card.key === "exhibit_g"}
        <PaperworkCard {card} place="exhibit_g" onopen={() => onnav({ kind: "exhibit_g" })} />
      {:else if card.key === "day_out_of_days"}
        <PaperworkCard {card} place="day_out_of_days" onopen={() => onnav({ kind: "day_out_of_days" })} />
      {:else if card.key === "departments"}
        <PaperworkCard {card} place="department" onopen={() => onnav({ kind: "department" })} />
      {:else}
        <PaperworkCard {card} />
      {/if}
{/snippet}

<div class="home">
  {#if bannerUrl}<div class="banner pic" style:--pic="url({bannerUrl})"><img src={bannerUrl} alt="" /></div>{:else if info && !info.banner}<div class="banner plain" style:--c={look.color} aria-hidden="true"></div>{/if}
  <header>
    <div class="who">
      <!-- Just the production's icon: it's changed in Settings now. -->
      <span class="look" style:--c={look.color} style:--on={textOn(look.color)} aria-hidden="true">
        {#if photoUrl}<img src={photoUrl} alt="" />{:else}<LookIcon size={24} aria-hidden="true" />{/if}
      </span>
      <div>
      <p class="eyebrow">Production</p>
      <h1 title={s.path}>{s.title}</h1>
      </div>
    </div>
    <div class="right">
    <div class="you"><Me access={myAccess} onteam={() => (teamOpen = true)} /></div>
    </div>
    <nav class="tools" aria-label="Production tools">
      <div class="group">
        <UpdateButton />
        <button class="btn jump" data-tour="find" onclick={() => (jump.open = true)} title="Find a page, scene, person, shot, or anything else ({jumpKey})">
          <Search size={16} aria-hidden="true" /> Find <kbd>{jumpKey}</kbd>
        </button>
        {#if onbeside}
          <button class="btn icon-only" onclick={onbeside} aria-label="Side by side" title="Open a second page beside this one ({jumpKey.replace('K', '\\')}). Ctrl+click any page to open it beside.">
            <Columns2 size={17} aria-hidden="true" />
          </button>
        {/if}
      </div>
      <div class="group">
        <button class="btn" onclick={() => (sharing = true)} title="Share this production with your crew">
          <Users size={16} aria-hidden="true" /> {syncing ? "Shared" : "Work together"}{#if syncing}<span class="live" class:off={!live} aria-hidden="true" title={live ? "Connected" : "Not connected right now"}></span>{/if}
        </button>
        <PackageButton label />
      </div>
      <span class="grow"></span>
      <div class="group">
        <button class="btn" data-tour="settings" onclick={() => (settingsOpen = true)} title="This production's type, look, paperwork, and advanced tools, plus text size and theme">
          <SettingsIcon size={16} aria-hidden="true" /> Settings
        </button>
        <button class="btn ghost" onclick={close} title="Close this production"><X size={16} aria-hidden="true" /> Close</button>
      </div>
    </nav>
  </header>

  {#if teamOpen}
    <Team onclose={() => (teamOpen = false)} onshare={() => { teamOpen = false; sharing = true; }} />
  {/if}

  {#if cameFrom.path && cameFrom.path !== s.path}
    <p class="copy-note card">
      <History size={16} aria-hidden="true" />
      <span>This is a copy of the saved version “{cameFrom.version}”. Your production was saved before opening it.</span>
      <button class="btn small primary" onclick={goBack}>Back to {cameFrom.title}</button>
    </p>
  {/if}

  {#if lookOpen && info}
    <ProductionLook {info} title={s.title} readOnly={s.read_only.includes("catalog")} onchange={(n) => { info = n; setWallpaper(n.wallpaper ?? ""); }} onclose={() => (lookOpen = false)} />
  {/if}
  {#if proOpen}
    <ProToolsPanel summary={s} onchange={(n) => { current = n; onsummary?.(n); }} onclose={() => (proOpen = false)} onshow={showTool} />
  {/if}

  {#if sharing}
    <Sharing onclose={() => { sharing = false; checkSync(); }} />
  {/if}

  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if s.access && s.read_only.length}
    <p class="access-note small" role="note">
      Your access: <strong>{s.access}</strong>. You can open everything; paperwork you can't change says so when you try.
    </p>
  {/if}

  <div class="layout">
    <div class="stages" data-tour="stages">
      {#each STAGES as st, i (st.key)}
        {@const cards = PAPERWORK.filter((c) => c.stage === st.key && shown(c, s.pro))}
        {#if cards.length}
          <section class="stage" aria-labelledby="stage-{st.key}">
            <header class="stage-head">
              <span class="num" aria-hidden="true">{i + 1}</span>
              <div>
                <h2 id="stage-{st.key}">{st.title}</h2>
                <p class="small muted">{st.explains}</p>
              </div>
            </header>
            <div class="papers">
              {#each cards as card (card.key)}{@render paper(card)}{/each}
            </div>
          </section>
        {/if}
      {/each}
    </div>
    {#if touring && !typing && !retyping && !(askDetails && !welcomed)}<Tour onclose={() => { touring = false; prefs.tourSeen = true; prefs.apply(); }} />{/if}
    {#if settingsOpen}
      <Settings summary={s} {producer} onpick={pickSetting} onclose={() => (settingsOpen = false)} />
    {/if}
    {#if typing || retyping}
      <ProductionType current={retyping ? s.pro : undefined} onchange={(n) => { current = n; onsummary?.(n); }} onclose={() => { typing = false; retyping = false; }} />
    {/if}
    {#if askDetails && !typing && !welcomed}<ProductionDetails bare first ondone={() => (welcomed = true)} />{/if}
    {#if detailsOpen}<ProductionDetails bare ondone={() => (detailsOpen = false)} />{/if}
    {#if versionsOpen}<Versions bare current={s} onopen={(n) => { current = n; onsummary?.(n); settingsOpen = false; }} ondone={() => (versionsOpen = false)} />{/if}
    {#if aboutOpen}<About ondone={() => (aboutOpen = false)} />{/if}
    {#if accessOpen}<AccessibilityButton bare palette={s.categories.map((c) => c.category)} ondone={() => (accessOpen = false)} />{/if}
    {#if choosing}
      <ChoosePaperwork summary={s} onchange={(n) => { current = n; onsummary?.(n); }} onclose={() => (choosing = false)} />
    {/if}
    <aside>
      <div data-tour="next"><NextSteps steps={nextSteps(s.element_total, scripts.length, shootDays, sentDays, thread.shared)} /></div>
      <Palette categories={s.categories} />
    </aside>
  </div>

  <Catalog {palette} onchange={refresh} />
</div>

{#if pendingFile}
  {@const file = pendingFile}
  <Modal title="Import {file.name}" icon={FileUp} onclose={() => (pendingFile = null)}>
    <div class="choose">
      <label class="pick">
        <input type="radio" name="import-as" checked={!asNew} onchange={() => (asNew = false)} />
        <span>
          <strong>A new draft of</strong>
          <Select value={draftOf} label="Which script" options={scripts.map((d) => ({ value: d.id, label: d.title }))} onchange={(v) => { draftOf = v; asNew = false; }} />
          <span class="small muted">Tags stay where the words didn't change.</span>
        </span>
      </label>
      {#if proOn(s.pro, "tv_episodes")}
        <label class="pick">
          <input type="radio" name="import-as" checked={asNew} onchange={() => (asNew = true)} />
          <span><strong>A new episode</strong> <span class="small muted">Its own script, scheduled with the others.</span></span>
        </label>
      {/if}
    </div>
    <div class="modal-actions">
      <button class="btn primary" onclick={() => runImport(file, asNew ? null : draftOf)}>Import</button>
      <button class="btn ghost" onclick={() => (pendingFile = null)}>Cancel</button>
    </div>
  </Modal>
{/if}

{#if deleting}
  {@const d = deleting}
  <Modal title="Delete This Script?" icon={Trash2} onclose={() => (deleting = null)}>
    <p>“{d.title}” goes away for everyone on this production. Its scenes leave the schedule.</p>
    <p class="warn small">Everything you tagged in it (props, costumes, cast, and so on) stays in your Department Lists, Cast, and Equipment unless you also delete it here.</p>
    <label class="check small"><input type="checkbox" bind:checked={alsoTags} /> Also delete the things only this script tagged</label>
    <p class="small muted">A saved version from before keeps a copy.</p>
    <div class="modal-actions">
      <button class="btn danger" onclick={() => removeScript(d)}>{alsoTags ? "Delete script and its things" : "Delete script"}</button>
      <button class="btn ghost" onclick={() => (deleting = null)}>Keep it</button>
    </div>
  </Modal>
{/if}

<style>
  .right { display: contents; }
  .you { display: flex; position: relative; grid-area: you; justify-self: end; }
  .tools .btn { display: inline-flex; align-items: center; gap: 0.4rem; }
  .icon-only { padding: 0.45rem; }
  .live { width: 0.5rem; height: 0.5rem; border-radius: 50%; background: var(--good); }
  .live.off { background: var(--ink-3); }
  .home { container: home / inline-size; max-width: var(--page); margin: 0 auto; padding: 2rem 2rem 3rem; display: grid; gap: 1.5rem; }
  .access-note { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 0.5rem 0.8rem; margin: 0 0 1rem; }
  .warn { margin: 0.6rem 0 0.4rem; padding: 0.5rem 0.7rem; border-radius: var(--radius-sm); background: color-mix(in srgb, var(--warn, #e8a33d) 14%, var(--surface)); }
  .check { display: flex; align-items: center; gap: 0.45rem; margin-bottom: 0.4rem; }
  .banner { display: block; width: 100%; height: 9rem; border-radius: var(--radius); margin-bottom: -0.4rem; box-shadow: var(--shadow); }
  /* The picture fills the whole banner, cropped at the edges if its shape differs. */
  .banner.pic { position: relative; overflow: hidden; height: clamp(7rem, 16vw, 13rem); }
  .banner.pic img { position: relative; display: block; width: 100%; height: 100%; object-fit: cover; }
  .banner.plain { height: 5rem; background: linear-gradient(135deg, var(--c), color-mix(in srgb, var(--c) 55%, white)); }
  .who { display: flex; align-items: center; gap: 0.9rem; min-width: 0; }
  .look {
    width: 3.2rem; height: 3.2rem; border-radius: 14px; flex: none; display: grid; place-items: center; border: 0;
    background: var(--c); color: var(--on); box-shadow: var(--shadow); transition: transform 0.12s ease;
  }
  .look { overflow: hidden; padding: 0; }
  .look img { width: 100%; height: 100%; object-fit: cover; }
  /* Title on the left, you on the right; the tools get their own full-width row underneath, so they never cover the title. */
  header { display: grid; grid-template-columns: minmax(0, 1fr) auto; grid-template-areas: "who you" "tools tools"; gap: 0.9rem 1rem; align-items: start; }
  .who { grid-area: who; align-self: center; }
  .who h1 { overflow-wrap: anywhere; }
  .tools {
    grid-area: tools; display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem 0.9rem;
    padding: 0.45rem; border: 1px solid var(--border); border-radius: var(--radius); background: var(--surface);
  }
  .group { display: flex; flex-wrap: wrap; align-items: center; gap: 0.4rem; }
  /* Dividers sit in the middle of the gap. When a group wraps to a new
     row, its divider lands exactly on the bar's own edge and disappears. */
  .group + .group { position: relative; }
  .group + .group::before {
    content: ""; position: absolute; left: calc(-0.45rem - 1px); top: 0.3rem; bottom: 0.3rem; width: 1px; background: var(--border);
  }
  .grow + .group::before { display: none; }
  .grow { flex: 1; }
  .jump kbd { font-size: 0.72rem; padding: 0.05rem 0.35rem; border-radius: 5px; border: 1px solid var(--border); color: var(--muted); font-family: inherit; }
  @container home (max-width: 760px) {
    .group + .group::before { display: none; }
    .grow { display: none; }
  }
  .copy-note { display: flex; align-items: center; gap: 0.6rem; padding: 0.6rem 0.9rem; margin: 0 0 1rem; flex-wrap: wrap; }
  .copy-note span { flex: 1; min-width: 14rem; }
  .eyebrow { text-transform: uppercase; letter-spacing: 0.08em; font-size: 0.75rem; font-weight: 700; color: var(--accent); }
  /* Sizes follow Home's own width smoothly: the side column narrows before it
     drops below, and cards keep a steady size as columns come and go. */
  .layout { display: grid; grid-template-columns: minmax(0, 1fr) clamp(16rem, 26cqi, 21rem); gap: clamp(1rem, 2cqi, 1.5rem); align-items: start; }
  @container home (max-width: 820px) { .layout { grid-template-columns: minmax(0, 1fr); } }
  .stages { display: grid; gap: 1.6rem; min-width: 0; }
  .stage { display: grid; gap: 0.75rem; }
  .stage-head { display: flex; align-items: center; gap: 0.7rem; }
  .stage-head h2 { font-size: 1.1rem; margin: 0; }
  .stage-head p { margin: 0.1rem 0 0; }
  .num {
    width: 1.9rem; height: 1.9rem; flex: none; border-radius: 50%; display: grid; place-items: center; font-weight: 700; font-size: 0.9rem;
    background: color-mix(in srgb, var(--accent) 14%, transparent); color: var(--accent);
  }
  .papers { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 15rem), 1fr)); gap: clamp(0.7rem, 1.4cqi, 1rem); container: papers / inline-size; }
  /* The script is where everything starts, so its card takes two columns when there's room. */
  @container papers (min-width: 31rem) { .papers :global([data-card="script"]) { grid-column: span 2; } }
  aside { display: grid; gap: 1rem; }
  .error { color: var(--danger); font-weight: 600; }
  .script-actions { display: flex; flex-wrap: wrap; gap: 0.35rem; margin-top: 0.2rem; }
  .script-actions .btn { padding: 0.3rem 0.8rem; font-size: 0.85rem; }
  .script-actions .doc { border-color: #0090ff; color: #0090ff; }
  .doc-pair { display: inline-flex; align-items: center; gap: 0.1rem; }
  .script-actions .del { padding: 0.3rem; display: grid; place-items: center; }
  .choose { display: grid; gap: 0.6rem; margin-bottom: 0.9rem; }
  .pick { display: flex; gap: 0.6rem; align-items: start; padding: 0.7rem; border: 1px solid var(--border); border-radius: var(--radius-sm); cursor: var(--cur-pointer, pointer); }
  .pick > span { display: grid; gap: 0.35rem; flex: 1; }
  .modal-actions { display: flex; gap: 0.5rem; }
</style>
