<script lang="ts">
  import { lastSameAs, rememberSameAs } from "$lib/sameAs";
  import HereNow from "./HereNow.svelte";
  import { PAGES_HELP } from "$lib/words";
  import { tidyName } from "$lib/tidyName";
  import { matchKey } from "$lib/matchKey";
  import ScenePane from "./ScenePane.svelte";
  import LinkedButton from "./LinkedButton.svelte";
  import BackButton from "./BackButton.svelte";
  import ShotCoverage from "./ShotCoverage.svelte";
  import PageInfo from "./PageInfo.svelte";
  import Select from "./Select.svelte";
  import { back } from "$lib/nav.svelte";
  import SectionIcon from "./SectionIcon.svelte";
  // The screenplay editor with breakdown review. The writer's text is only
  // ever changed by the writer; the app adds and removes tag marks on it.
  import TaggingModel from "./TaggingModel.svelte";
  import { onDestroy, onMount, untrack } from "svelte";
  import { presence, remote } from "$lib/remote.svelte";
  import { liveCursors, type LiveCursors } from "$lib/cursors";
  import { prefs } from "$lib/prefs.svelte";
  import * as Y from "yjs";
  import { EditorState, Plugin, TextSelection } from "prosemirror-state";
  import { EditorView } from "prosemirror-view";
  import { undo, ySyncPlugin, ySyncPluginKey, yUndoPlugin, yUndoPluginKey } from "y-prosemirror";
  import { setBlockType } from "prosemirror-commands";
  import "@fontsource/courier-prime/400.css";
  import "@fontsource/courier-prime/700.css";

  import { api, errorText, inDesktopApp, saveFinalDraft } from "$lib/api";
  import { BarChart3, Check, ChevronDown, Tag, FileDown, Maximize2, Minimize2, MoreHorizontal, Pencil, Sparkles, Undo2 } from "@lucide/svelte";
  import { Node as PMNode } from "prosemirror-model";
  import Modal from "./Modal.svelte";
  import SplitMenu from "./SplitMenu.svelte";
  import ReviewStats from "./ReviewStats.svelte";
  import { SvelteSet } from "svelte/reactivity";
  import { fromBase64, toBase64 } from "$lib/base64";
  import { withAlpha } from "$lib/color";
  import { BLOCKS, BLOCK_LABELS, schema, type BlockType } from "$lib/screenplay";
  import { currentBlockType, focusKey, popKey, revisionKey, revisionMarks, sceneNumbers, screenplayKeymap, tagFocus, tagPop, tagsIn, type TagHit } from "$lib/editorPlugins";
  import type { CategoryStyle, DocumentMeta, Element as CatalogElement, PagesInfo, Revision, Scene } from "$lib/types";
  import Mark from "./Mark.svelte";
  import ScriptPrint from "./ScriptPrint.svelte";
  import ProgressRing from "./ProgressRing.svelte";

  let { doc: meta, palette, onback, onbreakdown, onshots, onstoryboards, readOnly = false, revisionsOn = false, scene: startScene }: {
    doc: DocumentMeta;
    /** Scene to open at (by position), e.g. from the quick jump. */
    scene?: number;
    palette: CategoryStyle[];
    /** The "Script revisions" pro tool is on for this production. */
    revisionsOn?: boolean;
    /** View only: the producer gave this person no access to the script. */
    readOnly?: boolean;
    onback: () => void;
    onbreakdown: (sceneSid: string) => void;
    /** Open the full Shot List or Storyboards at a scene (from split view). */
    onshots?: (sceneSid: string) => void;
    onstoryboards?: (sceneSid: string) => void;
  } = $props();
  const SIDES = [
    { value: "suggestions", label: "Suggestions" },
    { value: "shots", label: "Shots" },
    { value: "storyboards", label: "Storyboards" },
  ] as const;

  let host: HTMLDivElement;
  let reviewPanel = $state<HTMLElement>();
  let view: EditorView | null = null;
  const ydoc = new Y.Doc();

  let version = $state(0); // bumps on every editor change, so derived values refresh
  let scenes = $state<Scene[]>([]);
  let error = $state("");
  let notice = $state("");
  let saving = $state(false);
  let reviewIndex = $state(0);
  let reviewMode = $state(false);
  /** Split view: shots or storyboards beside the script instead of suggestions. Review always shows suggestions. */
  const split = $derived(reviewMode ? null : prefs.scriptSide === "suggestions" ? null : prefs.scriptSide);
  let blockType = $state<BlockType>("action");
  let selectionText = $state("");
  let cursorPos = $state(0);

  const catById = $derived(new Map(palette.map((c, i) => [c.id, { c, i }])));
  const tags = $derived.by(() => {
    void version;
    return view ? tagsIn(view.state.doc) : [];
  });
  // Suggestions the model set aside stay hidden.
  const suggestions = $derived(tags.filter((t) => t.status === "suggested" && t.check !== "dropped"));
  const accepted = $derived(tags.filter((t) => t.status === "accepted").length);
  const current = $derived(suggestions[Math.min(reviewIndex, suggestions.length - 1)] ?? null);
  /** How many times the words under review are tagged in the script, suggested or accepted. */
  const appears = $derived(current ? tags.filter((t) => matchKey(t.text) === matchKey(current.text)).length : 0);
  const acceptedTags = $derived(tags.filter((t) => t.status === "accepted"));
  /** Which list the side panel shows: what's left to review, or what's accepted. */
  let listing = $state<"review" | "accepted">("review");
  /** The model found or double-checked it ("smarter" suggestions), versus the word list alone. */
  const smart = (t: TagHit) => t.check === "kept" || t.check === "moved";

  // Suggestions grouped by the scene they're in, for the side panel.
  const closedScenes = new SvelteSet<number>();
  // Just the page, for writing or reading without the panels.
  let focus = $state(false);
  let statsOpen = $state(false);
  const byScene = $derived.by(() => {
    void version;
    if (!view) return [];
    const heads: number[] = [];
    view.state.doc.forEach((node, pos) => {
      if (node.type === schema.nodes.scene_heading) heads.push(pos);
    });
    const out: Array<{ i: number; items: Array<{ t: TagHit; k: number }> }> = [];
    (listing === "accepted" ? acceptedTags : suggestions).forEach((t, k) => {
      let i = -1;
      while (i + 1 < heads.length && heads[i + 1] < t.from) i++;
      const g = out.at(-1);
      if (g && g.i === i) g.items.push({ t, k });
      else out.push({ i, items: [{ t, k }] });
    });
    return out;
  });
  function pickSuggestion(k: number) {
    if (listing === "accepted") return goToTag(acceptedTags[k]);
    if (!reviewMode) startReview();
    reviewIndex = k;
    reviewPanel?.focus();
  }
  /** Jumps to a tag on the page and opens its bar. */
  function goToTag(t: TagHit | undefined) {
    if (!view || !t) return;
    picked = true;
    view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, t.from + 1 > t.to ? t.from : t.from + 1)));
    // Scroll the paper itself (scrollIntoView on the paragraph was a no-op
    // inside the nested scroller), centring the tag.
    requestAnimationFrame(() => {
      if (!view || view.isDestroyed || !paperWrap) return;
      const at = view.coordsAtPos(Math.min(t.from, view.state.doc.content.size));
      const w = paperWrap.getBoundingClientRect();
      const top = at.top - w.top + paperWrap.scrollTop - paperWrap.clientHeight / 2;
      paperWrap.scrollTo({ top: Math.max(0, top), behavior: "smooth" });
    });
  }

  // Which scene the cursor is in, by counting headings before it.
  const sceneIndex = $derived.by(() => {
    void version;
    if (!view) return -1;
    let n = -1;
    view.state.doc.forEach((node, pos) => {
      if (node.type === schema.nodes.scene_heading && pos <= cursorPos) n++;
    });
    return n;
  });
  const scene = $derived(scenes[sceneIndex] ?? null);
  // The tag the cursor sits in (no selection), so it can be changed or removed.
  // Only after a click (or a jump from the list), so typing past a tag doesn't pop the bar up.
  let picked = $state(false);
  /** While writing, the tag bar for selected words starts as one small button. */
  let tagOpen = $state(false);
  $effect(() => {
    void selectionText;
    tagOpen = false;
  });
  const tagHere = $derived(
    selectionText || readOnly || !picked ? null : (tags.find((t) => t.from <= cursorPos && cursorPos <= t.to && t.from < t.to && !(reviewMode && t.status === "suggested")) ?? null),
  );
  const tagHereKey = $derived(tagHere ? `${tagHere.from}:${tagHere.to}` : "");
  // Outside review, the tag the bar is about gets the same outline as a suggestion under review.
  $effect(() => {
    void tagHereKey;
    const on = reviewMode;
    untrack(() => {
      if (!view || on) return;
      const f = focusKey.getState(view.state);
      const want = tagHere ? { from: tagHere.from, to: tagHere.to } : null;
      if ((f?.from ?? -1) !== (want?.from ?? -1) || (f?.to ?? -1) !== (want?.to ?? -1)) view.dispatch(view.state.tr.setMeta(focusKey, want));
    });
  });

  // The tag bar floats just above its words, so the page never moves for it.
  // It stays centered over the script page; only its little pointer slides
  // left or right to point at the middle of the words.
  let barAt = $state<{ x: number; y: number; below: boolean; tail: number } | null>(null);
  let barH = $state(0);
  let barW = $state(0);
  function placeBar() {
    if (!view || view.isDestroyed || !paperWrap) return void (barAt = null);
    const from = tagHere ? tagHere.from : view.state.selection.from;
    const to = tagHere ? tagHere.to : view.state.selection.to;
    if (!tagHere && !selectionText) return void (barAt = null);
    try {
      const a = view.coordsAtPos(from, 1);
      const b = view.coordsAtPos(to, -1);
      const w = paperWrap.getBoundingClientRect();
      const top = Math.min(a.top, b.top) - w.top + paperWrap.scrollTop;
      const bottom = Math.max(a.bottom, b.bottom) - w.top + paperWrap.scrollTop;
      const below = top - barH - 10 < paperWrap.scrollTop;
      const wordX = (a.left + (a.top === b.top ? b.right : a.left)) / 2;
      const page = view.dom.getBoundingClientRect();
      const pageX = page.left + page.width / 2;
      // Keep the pointer inside the bar's rounded corners.
      const room = Math.max(0, barW / 2 - 16);
      const tail = Math.max(-room, Math.min(room, wordX - pageX));
      // The small Tag button (while writing) sits right over the words instead.
      const small = !tagHere && !reviewMode && !tagOpen;
      const x = small ? wordX : pageX;
      barAt = { x: x - w.left + paperWrap.scrollLeft, y: below ? bottom + 8 : top - barH - 8, below, tail: small ? 0 : tail };
    } catch {
      barAt = null;
    }
  }
  $effect(() => {
    void tagHereKey;
    void selectionText;
    void barH;
    void barW;
    void tagOpen;
    void reviewMode;
    void version;
    const f = requestAnimationFrame(placeBar);
    return () => cancelAnimationFrame(f);
  });

  // --- Sync with the core ---------------------------------------------------
  let pending: Uint8Array[] = [];
  let timer: ReturnType<typeof setTimeout> | null = null;

  function flush() {
    timer = null;
    if (!pending.length) return;
    const update = Y.mergeUpdates(pending);
    pending = [];
    saving = true;
    api
      .applyUpdate(meta.id, toBase64(update))
      .then(refreshScenes)
      .catch((e) => (error = errorText(e)))
      .finally(() => (saving = false));
  }

  ydoc.on("update", (update: Uint8Array, origin: unknown) => {
    if (origin === "core") return;
    pending.push(update);
    if (timer) clearTimeout(timer);
    timer = setTimeout(flush, 350);
  });

  async function refreshScenes() {
    scenes = await api.scenes(meta.id);
    if (revisionsOn) {
      revisions = await api.revisions(meta.id);
      redrawRevisions();
    }
  }

  // --- Revisions (pro tool) ---------------------------------------------------
  let revisions = $state<Revision[]>([]);
  // Printed pages: whether page numbers are locked (with script revisions on).
  let pages = $state<PagesInfo | null>(null);

  $effect(() => {
    if (!revisionsOn) return;
    void version; // recount after edits, once typing pauses
    const t = setTimeout(() => api.pagesInfo(meta.id).then((p) => (pages = p), () => {}), 800);
    return () => clearTimeout(t);
  });

  async function lockPages(lock: boolean) {
    try {
      pages = await api.lockPages(meta.id, lock);
      notice = lock ? `Page numbers locked across ${pages.count} pages. Changes now go on A and B pages instead of renumbering.` : "Page numbers unlocked.";
    } catch (e) {
      error = errorText(e);
    }
  }
  // Plain copies the editor plugin reads without tracking.
  let revCurrent: string | null = null;
  let revColors = new Map<string, { name: string; color: string }>();
  const currentRevision = $derived(revisions.at(-1) ?? null);
  const nextRevisionName = $derived(nextName(revisions.length));

  function nextName(n: number): string {
    const names = ["Blue", "Pink", "Yellow", "Green", "Goldenrod", "Buff", "Salmon", "Cherry", "Double white"];
    return n < names.length ? names[n] : "next";
  }

  function redrawRevisions() {
    revCurrent = revisionsOn ? (revisions.at(-1)?.id ?? null) : null;
    revColors = revisionsOn ? new Map(revisions.map((r) => [r.id, { name: r.name, color: r.color }])) : new Map();
    view?.dispatch(view.state.tr.setMeta(revisionKey, true));
  }

  async function startRevision() {
    try {
      // A copy of the script as it is now, so cancelling can go back to it.
      flush();
      const before = view ? JSON.stringify(view.state.doc.toJSON()) : undefined;
      revisions = await api.startRevision(meta.id, before);
      redrawRevisions();
      notice = `Started the ${revisions.at(-1)?.name} revision. Paragraphs you change now get a ${revisions.at(-1)?.name.toLowerCase()} star.`;
    } catch (e) {
      error = errorText(e);
    }
  }

  /** Asking how to cancel the newest revision: go back to the words before it, or keep them. */
  let cancelling = $state(false);
  let revert = $state(true);

  /** Takes back the newest revision: either the script goes back to how it
   *  was when the revision started, or its stars go and the words stay. */
  async function cancelRevision() {
    const r = currentRevision;
    cancelling = false;
    if (!view || !r) return;
    const before = revert && r.can_revert ? await api.revisionBefore(meta.id).catch(() => null) : null;
    if (before) {
      const doc = PMNode.fromJSON(schema, JSON.parse(before));
      view.dispatch(view.state.tr.replaceWith(0, view.state.doc.content.size, doc.content).setMeta(revisionKey, true));
    } else {
      let tr = view.state.tr;
      view.state.doc.forEach((node, pos) => {
        if (node.attrs.rev === r.id) tr = tr.setNodeMarkup(pos, undefined, { ...node.attrs, rev: null });
      });
      view.dispatch(tr.setMeta(revisionKey, true));
    }
    flush();
    try {
      revisions = await api.cancelRevision(meta.id);
      redrawRevisions();
      notice = before ? `Cancelled the ${r.name} revision. The script is back to how it was when it started.` : `Cancelled the ${r.name} revision. Your changes stay.`;
    } catch (e) {
      error = errorText(e);
    }
  }

  function short(date: string): string {
    const [y, m, d] = date.split("-").map(Number);
    return y && m && d ? new Date(y, m - 1, d).toLocaleDateString(undefined, { month: "short", day: "numeric" }) : date;
  }

  // Changes to this script from another computer: merge them into the open
  // editor. Yjs keeps everyone's edits and the cursor stays put.
  $effect(() => {
    if (!remote.tick) return;
    untrack(async () => {
      if (!remote.docs.includes(meta.id)) return;
      try {
        Y.applyUpdate(ydoc, fromBase64(await api.docState(meta.id)), "core");
        await refreshScenes();
      } catch (e) {
        error = errorText(e);
      }
    });
  });

  let cursors: LiveCursors | null = null;
  // The name on this person's cursor, once the server says who they are.
  $effect(() => {
    const n = presence.me || prefs.myName;
    untrack(() => cursors?.setName(n));
  });

  onMount(async () => {
    try {
      Y.applyUpdate(ydoc, fromBase64(await api.docState(meta.id)), "core");
    } catch (e) {
      error = errorText(e);
      return;
    }
    const fragment = ydoc.getXmlFragment("script");
    cursors = liveCursors(ydoc, meta.id, presence.me || prefs.myName);
    view = new EditorView(host, {
      state: EditorState.create({
        schema,
        plugins: [
          ySyncPlugin(fragment), cursors.plugin, yUndoPlugin(), ...screenplayKeymap(), sceneNumbers(), tagFocus(), tagPop(),
          revisionMarks({ current: () => revCurrent, colors: () => revColors }),
          reviewLock,
        ],
      }),
      attributes: { class: "page", spellcheck: "true", "aria-label": "Screenplay" },
      // Reviewing locks the words (see reviewLock) but the page still takes
      // clicks, selections, and the review keys.
      editable: () => !readOnly,
      dispatchTransaction(this: EditorView, tr) {
        // `this` is the view; y-prosemirror dispatches during construction,
        // before our `view` variable is assigned.
        const v = this;
        // Collaboration plugins can still send a change while the page closes.
        if (v.isDestroyed) return;
        v.updateState(v.state.apply(tr));
        blockType = currentBlockType(v.state);
        const { from, to } = v.state.selection;
        cursorPos = from;
        selectionText = v.state.doc.textBetween(from, to, " ").trim();
        version++;
      },
      handleKeyDown(_v, e) {
        if (!["Shift", "Control", "Alt", "Meta"].includes(e.key)) picked = false;
        // Alt+1..9,0,-,= tags the selected words with that category.
        const i = keyIndex(e);
        if (e.altKey && i >= 0 && selectionText) {
          e.preventDefault();
          tagSelection(palette[i]);
          return true;
        }
        // While reviewing, the review keys work here too (after a click on the page).
        if (reviewMode && reviewKey(e)) {
          e.preventDefault();
          return true;
        }
        return false;
      },
      handleClick(_v, pos) {
        picked = true;
        // While reviewing, clicking a suggestion makes it the one under review.
        if (!reviewMode) return false;
        const k = suggestions.findIndex((t) => t.from <= pos && pos <= t.to);
        if (k >= 0) reviewIndex = k;
        return false;
      },
    });
    version++;
    await refreshScenes();
    if (startScene !== undefined) requestAnimationFrame(() => goToScene(startScene));
  });

  onDestroy(() => {
    if (timer) clearTimeout(timer);
    flush();
    view?.destroy();
    cursors?.destroy();
    ydoc.destroy();
  });

  // --- Review ---------------------------------------------------------------
  /** While reviewing, the words can't change: only tags go on and off (and
   *  changes from other people or undo still come in). */
  const reviewLock = new Plugin({
    filterTransaction(tr) {
      if (!reviewMode || !tr.docChanged || tr.getMeta(ySyncPluginKey) || tr.getMeta(revisionKey)) return true;
      return tr.steps.every((st) => ["addMark", "removeMark"].includes(st.toJSON().stepType));
    },
  });

  const keyLabels = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "-", "="];
  function keyIndex(e: KeyboardEvent): number {
    const keys = keyLabels;
    const code = e.code.startsWith("Digit") ? e.code.slice(5) : e.code === "Minus" ? "-" : e.code === "Equal" ? "=" : e.key;
    return keys.indexOf(code);
  }

  function show(hit: TagHit | null) {
    if (!view) return;
    const tr = view.state.tr.setMeta(focusKey, hit ? { from: hit.from, to: hit.to } : null);
    if (hit) tr.setSelection(TextSelection.create(tr.doc, hit.from));
    view.dispatch(tr);
    // The editor only scrolls itself while it has focus, and during review the
    // keys go to the side panel, so bring the outlined suggestion into view here.
    if (hit) requestAnimationFrame(() => view?.dom.querySelector(".tag-focus")?.scrollIntoView({ block: "center", behavior: "smooth" }));
  }

  // A stable key, so editor changes that don't move the current suggestion
  // don't re-run the effect below (showing it dispatches, which bumps `version`).
  const currentKey = $derived(current ? `${current.from}:${current.to}:${current.category}` : "");

  $effect(() => {
    // Keep the outline on the suggestion being reviewed.
    void currentKey;
    const on = reviewMode;
    untrack(() => show(on ? current : null));
  });

  function sameTag(a: TagHit, b: { category: string; name: string }) {
    return a.category === b.category && a.name.toLowerCase() === b.name.toLowerCase();
  }
  /** The same thing in the script: same category and the same script words
   *  (ignoring capitals, "'s", and extensions), whatever its tag name. */
  function sameWords(a: TagHit, b: TagHit) {
    return a.category === b.category && (matchKey(a.text) === matchKey(b.text) || a.name.toLowerCase() === b.name.toLowerCase());
  }

  const reduceMotion = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

  /** How much of a scene's breakdown is reviewed: accepted out of all tags. */
  function reviewed(s: Scene): { done: number; total: number } {
    const done = s.tags.filter((t) => t.status === "accepted").length;
    return { done, total: s.tags.length };
  }

  // Review steps that Ctrl+Z can take back, newest last. Each remembers where
  // the suggestion was, and the rejection it saved, if any.
  let reviewSteps = $state<{ from: number; rejected?: string }[]>([]);

  /** Ends the undo step, so each accept or reject undoes on its own. */
  function endStep(step: { from: number; rejected?: string }) {
    if (!view) return;
    yUndoPluginKey.getState(view.state)?.undoManager?.stopCapturing();
    reviewSteps = [...reviewSteps, step];
  }

  function undoReview() {
    const step = reviewSteps.at(-1);
    if (!view || !step) return;
    reviewSteps = reviewSteps.slice(0, -1);
    undo(view.state);
    if (step.rejected) ydoc.getMap("rejected").delete(step.rejected);
    // Back to the suggestion that was undone.
    const back = tagsIn(view.state.doc).filter((t) => t.status === "suggested").findIndex((t) => t.from === step.from);
    if (back >= 0) reviewIndex = back;
    notice = "";
  }

  /** Counts a review step for the suggestion stats (review_stats.rs). */
  function count(t: TagHit, outcome: "accepted" | "changed" | "rejected") {
    const key = `${smart(t) ? "model" : "words"}|${t.category}|${outcome}`;
    const m = ydoc.getMap<number>("review_stats");
    m.set(key, (m.get(key) ?? 0) + 1);
  }

  /** Accepts one suggestion (or every matching one), as `category`. */
  async function accept(hit: TagHit, all = false, category = hit.category, existing: CatalogElement | null = null) {
    if (!view) return;
    if (existing) category = existing.category;
    // A character is a name: accepting one accepts them everywhere. (Other
    // words can mean different things in different places, so not those.)
    if (category === "cast" && hit.category === "cast") all = true;
    try {
      const element = existing ?? (await api.resolveElement(category, hit.name || hit.text));
      // Positions may have moved while we waited: find the targets again.
      const now = tagsIn(view.state.doc).filter((t) => t.status === "suggested");
      const exact = now.find((t) => t.from === hit.from && sameTag(t, hit));
      const nearest = now.filter((t) => sameTag(t, hit)).sort((a, b) => Math.abs(a.from - hit.from) - Math.abs(b.from - hit.from))[0];
      const one = exact ?? nearest;
      const targets = all ? now.filter((t) => sameWords(t, hit)) : one ? [one] : [];
      const tr = view.state.tr;
      for (const t of targets) {
        tr.removeMark(t.from, t.to, schema.marks.tag);
        tr.addMark(t.from, t.to, schema.marks.tag.create({ category, name: existing ? existing.name : hit.name || hit.text, element: element.id, status: "accepted" }));
      }
      for (const t of targets) count(t, t.category === category ? "accepted" : "changed");
      if (!reduceMotion()) tr.setMeta(popKey, targets.map((t) => ({ from: t.from, to: t.to })));
      view.dispatch(tr);
      if (targets.length) endStep({ from: targets[0].from });
      setTimeout(() => view && !view.isDestroyed && view.dispatch(view.state.tr.setMeta(popKey, [])), 500);
      notice = targets.length > 1 ? `Accepted ${targets.length} × ${element.name}` : "";
    } catch (e) {
      error = errorText(e);
    }
  }

  function reject(hit: TagHit, all = false) {
    if (!view) return;
    const now = tagsIn(view.state.doc).filter((t) => t.status === "suggested");
    const targets = all ? now.filter((t) => sameWords(t, hit)) : now.filter((t) => t.from === hit.from).slice(0, 1);
    const tr = view.state.tr;
    for (const t of targets) tr.removeMark(t.from, t.to, schema.marks.tag);
    view.dispatch(tr);
    for (const t of targets) count(t, "rejected");
    // Remember, so "Find suggestions" doesn't bring it back.
    const key = `${hit.category}|${hit.name.trim().toLowerCase()}`;
    const already = ydoc.getMap("rejected").has(key);
    ydoc.getMap("rejected").set(key, true);
    if (targets.length) endStep({ from: targets[0].from, rejected: already ? undefined : key });
  }

  /** The selected paragraphs, counted from their scene's heading, for the lined script. */
  function selectedParagraphs(): { sid: string; from: number; to: number } | null {
    if (!view) return null;
    const { doc, selection } = view.state;
    const a = doc.resolve(selection.from).index(0);
    const b = doc.resolve(selection.to).index(0);
    let h = a;
    while (h > 0 && doc.child(h).type.name !== "scene_heading") h--;
    const heading = doc.child(h);
    if (heading.type.name !== "scene_heading" || !heading.attrs.sid) return null;
    let end = b;
    for (let i = h + 1; i <= b && i < doc.childCount; i++) if (doc.child(i).type.name === "scene_heading") { end = i - 1; break; }
    return { sid: heading.attrs.sid, from: a - h, to: Math.max(a, end) - h };
  }

  async function tagSelection(category: CategoryStyle) {
    if (!view || !selectionText) return;
    const { from, to } = view.state.selection;
    try {
      const element = await api.resolveElement(category.id, selectionText);
      const tr = view.state.tr.removeMark(from, to, schema.marks.tag);
      tr.addMark(from, to, schema.marks.tag.create({ category: category.id, name: selectionText, element: element.id, status: "accepted" }));
      view.dispatch(tr);
    } catch (e) {
      error = errorText(e);
    }
  }

  /** Changes the tag under the cursor to `category` (accepting it if it was a suggestion). */
  async function retag(t: TagHit, category: string) {
    if (!view) return;
    try {
      const element = await api.resolveElement(category, t.name || t.text);
      const now = tagsIn(view.state.doc).find((x) => x.from === t.from && x.to === t.to);
      if (!now) return;
      const tr = view.state.tr.removeMark(t.from, t.to, schema.marks.tag);
      tr.addMark(t.from, t.to, schema.marks.tag.create({ category, name: t.name || t.text, element: element.id, status: "accepted" }));
      view.dispatch(tr);
    } catch (e) {
      error = errorText(e);
    }
  }

  function untagAtCursor() {
    if (!view) return;
    const hit = tags.find((t) => t.from <= cursorPos && cursorPos <= t.to);
    if (hit) view.dispatch(view.state.tr.removeMark(hit.from, hit.to, schema.marks.tag));
  }

  function startReview() {
    reviewMode = true;
    prefs.scriptSide = "suggestions";
    prefs.apply();
    reviewSteps = [];
    reviewIndex = 0;
    reviewPanel?.focus();
  }

  function stopReview() {
    reviewMode = false;
    renaming = false;
    show(null);
    view?.focus();
  }

  /** The review keys. Returns whether the key was one of them. */
  function reviewKey(e: KeyboardEvent): boolean {
    const undoKey = (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z" && !e.shiftKey;
    if (e.key === "Escape") {
      if (renaming) renaming = false;
      else stopReview();
      return true;
    }
    if (undoKey) {
      undoReview();
      return true;
    }
    if (!current || e.altKey || e.ctrlKey || e.metaKey) return false;
    const i = keyIndex(e);
    if (e.key === "ArrowDown" || e.key === "j") reviewIndex = Math.min(reviewIndex + 1, suggestions.length - 1);
    else if (e.key === "ArrowUp" || e.key === "k") reviewIndex = Math.max(reviewIndex - 1, 0);
    else if (e.key === "Enter") void acceptCurrent(e.shiftKey);
    else if (e.key === "Backspace" || e.key === "Delete") reject(current, e.shiftKey);
    else if (e.key === "F2" || e.key === "r") startRename();
    else if (i >= 0 && palette[i]) void accept(current, e.shiftKey, palette[i].id);
    else return false;
    return true;
  }

  function onReviewKey(e: KeyboardEvent) {
    // Typing a new name: the keys are the field's.
    if ((e.target as HTMLElement).closest("input, textarea")) return;
    if (reviewKey(e)) e.preventDefault();
  }

  // --- Changing tags by hand while reviewing ------------------------------
  /** Renaming the suggestion under review: what the side panel and the
   *  breakdown call it ("bag" → "Mara's gym bag"), so two different bags
   *  become two things. */
  let renaming = $state(false);
  let newName = $state("");
  function startRename() {
    if (!current) return;
    newName = current.name || current.text;
    renaming = true;
  }
  function rename(t: TagHit, name: string) {
    renaming = false;
    const n = name.trim();
    if (!view || !n || n === t.name) return;
    const now = tagsIn(view.state.doc).find((x) => x.from === t.from && x.to === t.to);
    if (!now) return;
    const tr = view.state.tr.removeMark(t.from, t.to, schema.marks.tag);
    tr.addMark(t.from, t.to, schema.marks.tag.create({ category: t.category, name: n, element: null, status: t.status, check: t.check }));
    view.dispatch(tr);
    reviewPanel?.focus();
  }
  /** Renames an accepted tag here only: it becomes its own thing in the breakdown. */
  async function renameTag(t: TagHit, name: string) {
    renamingTag = false;
    const n = name.trim();
    if (!view || !n || n === t.name) return;
    try {
      const element = await api.resolveElement(t.category, n);
      const now = tagsIn(view.state.doc).find((x) => x.from === t.from && x.to === t.to);
      if (!now) return;
      const tr = view.state.tr.removeMark(t.from, t.to, schema.marks.tag);
      tr.addMark(t.from, t.to, schema.marks.tag.create({ category: t.category, name: n, element: element.id, status: "accepted" }));
      view.dispatch(tr);
    } catch (e) {
      error = errorText(e);
    }
  }
  let renamingTag = $state(false);
  let newTagName = $state("");
  // A different tag closes the name field (not a redraw of the same one,
  // such as clicking into the field).
  $effect(() => {
    void tagHereKey;
    renamingTag = false;
  });

  /** Moves the suggestion under review onto the selected words ("computer" → "computer chair"). */
  function moveCurrentToSelection() {
    if (!view || !current || !selectionText) return;
    const { from, to } = view.state.selection;
    setCurrentRange(from, to);
  }

  /** Puts the suggestion under review on the words from `from` to `to`. */
  function setCurrentRange(from: number, to: number) {
    if (!view || !current || to <= from) return;
    const t = current;
    if (t.from === from && t.to === to) return;
    const words = view.state.doc.textBetween(from, to, " ").trim();
    if (!words) return;
    const tr = view.state.tr.removeMark(t.from, t.to, schema.marks.tag).removeMark(from, to, schema.marks.tag);
    // Suggestions the new range covers, even partly, are replaced whole.
    for (const o of tagsIn(view.state.doc)) {
      if (o.status === "suggested" && o.from < to && o.to > from && !(o.from === t.from && o.to === t.to)) tr.removeMark(o.from, o.to, schema.marks.tag);
    }
    tr.addMark(from, to, schema.marks.tag.create({ category: t.category, name: words, element: null, status: "suggested", check: t.check === "dropped" ? null : t.check }));
    view.dispatch(tr);
    const k = tagsIn(view.state.doc).filter((x) => x.status === "suggested" && x.check !== "dropped").findIndex((x) => x.from === from);
    if (k >= 0) reviewIndex = k;
  }

  // --- Drag handles on the suggestion under review -------------------------
  // Two handles sit at the start and end of the outlined words on the page;
  // dragging one moves that end, a whole word at a time, within its paragraph.
  let paperWrap = $state<HTMLElement>();
  type Spot = { x: number; y: number; h: number };
  let handles = $state<{ a: Spot; b: Spot } | null>(null);
  let dragRange: { from: number; to: number } | null = null;
  let drag: { end: "a" | "b"; start: number; stop: number } | null = null;

  /** The outline around the focused words, one box per line. It's drawn
   *  above the page so tag colors and outlines never cover it. */
  let outline = $state<Array<{ x: number; y: number; w: number; h: number }>>([]);
  function placeOutline() {
    if (!view || view.isDestroyed || !paperWrap) return void (outline = []);
    const w = paperWrap.getBoundingClientRect();
    const lines = new Map<number, { left: number; right: number; top: number; bottom: number }>();
    for (const el of view.dom.querySelectorAll(".tag-focus")) {
      for (const r of el.getClientRects()) {
        if (!r.width) continue;
        const key = Math.round(r.top);
        const l = lines.get(key);
        if (l) Object.assign(l, { left: Math.min(l.left, r.left), right: Math.max(l.right, r.right), bottom: Math.max(l.bottom, r.bottom) });
        else lines.set(key, { left: r.left, right: r.right, top: r.top, bottom: r.bottom });
      }
    }
    outline = [...lines.values()].map((l) => ({
      x: l.left - w.left + paperWrap!.scrollLeft, y: l.top - w.top + paperWrap!.scrollTop, w: l.right - l.left, h: l.bottom - l.top,
    }));
  }

  function placeHandles() {
    placeOutline();
    if (!view || view.isDestroyed || !reviewMode || !current || !paperWrap) return void (handles = null);
    const r = dragRange ?? current;
    try {
      const s = view.coordsAtPos(r.from, 1);
      const e = view.coordsAtPos(r.to, -1);
      const w = paperWrap.getBoundingClientRect();
      const at = (x: number, c: { top: number; bottom: number }): Spot => ({
        x: x - w.left + paperWrap!.scrollLeft, y: c.top - w.top + paperWrap!.scrollTop, h: c.bottom - c.top,
      });
      handles = { a: at(s.left, s), b: at(e.right, e) };
    } catch {
      handles = null;
    }
  }
  $effect(() => {
    void version;
    void currentKey;
    void reviewMode;
    void focus;
    const f = requestAnimationFrame(placeHandles);
    return () => cancelAnimationFrame(f);
  });
  // The page reflows when the window changes size, so the outline follows.
  $effect(() => {
    const again = () => requestAnimationFrame(placeHandles);
    window.addEventListener("resize", again);
    return () => window.removeEventListener("resize", again);
  });

  const wordChar = (c: string | undefined) => !!c && /[\p{L}\p{N}'’-]/u.test(c);

  function grab(e: PointerEvent, end: "a" | "b") {
    if (!view || !current) return;
    e.preventDefault();
    e.stopPropagation();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    const rp = view.state.doc.resolve(current.from);
    // Stop at the paragraph's edges and at the next accepted tag either side.
    // Other suggestions can be covered: dropping there replaces them (a model
    // that tagged each word of one phrase gets fixed in one drag).
    const cur = current;
    const others = tagsIn(view.state.doc).filter(
      (t) => t.status !== "suggested" && t.from >= rp.start() && t.to <= rp.end() && !(t.from === cur.from && t.to === cur.to),
    );
    const start = Math.max(rp.start(), ...others.filter((t) => t.to <= cur.from).map((t) => t.to));
    const stop = Math.min(rp.end(), ...others.filter((t) => t.from >= cur.to).map((t) => t.from));
    drag = { end, start, stop };
    dragRange = { from: current.from, to: current.to };
  }

  function dragMove(e: PointerEvent) {
    if (!drag || !dragRange || !view) return;
    const hit = view.posAtCoords({ left: e.clientX, top: e.clientY });
    if (!hit) return;
    const text = view.state.doc.textBetween(drag.start, drag.stop, "\n");
    let i = Math.min(Math.max(hit.pos, drag.start), drag.stop) - drag.start;
    if (drag.end === "a") {
      while (i > 0 && wordChar(text[i - 1])) i--;
      while (i < text.length && text[i] === " ") i++;
      dragRange = { from: Math.min(drag.start + i, dragRange.to - 1), to: dragRange.to };
    } else {
      while (i < text.length && wordChar(text[i])) i++;
      while (i > 0 && text[i - 1] === " ") i--;
      dragRange = { from: dragRange.from, to: Math.max(drag.start + i, dragRange.from + 1) };
    }
    view.dispatch(view.state.tr.setMeta(focusKey, dragRange));
    placeHandles();
  }

  function drop() {
    if (!drag) return;
    const r = dragRange;
    drag = null;
    dragRange = null;
    if (r) setCurrentRange(r.from, r.to);
    if (view && current) view.dispatch(view.state.tr.setMeta(focusKey, { from: current.from, to: current.to }));
    placeHandles();
    reviewPanel?.focus({ preventScroll: true });
  }
  const selectionTouchesCurrent = $derived.by(() => {
    void version;
    if (!view || !reviewMode || !current || !selectionText) return false;
    const { from, to } = view.state.selection;
    const ra = view.state.doc.resolve(from);
    const rc = view.state.doc.resolve(current.from);
    // Same paragraph, overlapping or right next to it.
    return ra.parent === rc.parent && from <= current.to + 1 && to >= current.from - 1;
  });

  /** Things already in the breakdown, so selected words can join one
   *  ("car" → the existing "beat-up car"). */
  let known = $state<CatalogElement[]>([]);
  $effect(() => {
    if ((!selectionText && !reviewMode) || readOnly) return;
    void accepted;
    untrack(() => api.listElements().then((els) => (known = els), () => {}));
  });
  const knownOptions = $derived(
    known
      .map((e) => ({ value: e.id, label: e.name, group: catById.get(e.category)?.c.label ?? e.category }))
      .sort((a, b) => (a.group ?? "").localeCompare(b.group ?? "") || a.label.localeCompare(b.label)),
  );
  /** "Same as": picked for you when the same script words went into a tag
   *  before: the one you picked last for those words, else the last one
   *  they were accepted into. */
  let sameAs = $state("");
  function guessSameAs(c: TagHit | null): string {
    if (!c) return "";
    const key = matchKey(c.text);
    const mine = lastSameAs()[key];
    if (mine && known.some((e) => e.id === mine)) return mine;
    const before = acceptedTags.findLast((t) => t.element && matchKey(t.text) === key);
    return before?.element && known.some((e) => e.id === before.element) ? before.element : "";
  }
  $effect(() => {
    void currentKey;
    untrack(() => {
      sameAs = guessSameAs(current);
      // Moving on closes a name field left open on the last one.
      renaming = false;
    });
  });
  $effect(() => {
    // Once the list arrives, pick again.
    void known;
    untrack(() => {
      if (current && !sameAs) sameAs = guessSameAs(current);
    });
  });
  const sameAsElement = $derived(known.find((e) => e.id === sameAs) ?? null);
  /** Accept, into the "Same as" pick when there is one. */
  const acceptCurrent = (all = false) => {
    if (!current) return;
    rememberSameAs(current.text, sameAsElement?.id ?? "");
    return accept(current, all, current.category, sameAsElement);
  };
  async function tagAsExisting(id: string) {
    if (!view || !selectionText) return;
    const e = known.find((x) => x.id === id);
    if (!e) return;
    const { from, to } = view.state.selection;
    rememberSameAs(selectionText, e.id);
    const tr = view.state.tr.removeMark(from, to, schema.marks.tag);
    tr.addMark(from, to, schema.marks.tag.create({ category: e.category, name: e.name, element: e.id, status: "accepted" }));
    view.dispatch(tr);
  }

  /** A short fingerprint of the script's words. */
  function textKey(text: string): string {
    let h = 5381;
    for (let i = 0; i < text.length; i++) h = ((h << 5) + h + text.charCodeAt(i)) | 0;
    return `${text.length}:${h >>> 0}`;
  }
  /** Whether Find suggestions ran, and whether the words changed since. */
  const scan = $derived.by(() => {
    void version;
    const m = ydoc.getMap<string>("scan");
    const at = m.get("at");
    if (!at || !view) return null;
    return { at: new Date(at), changed: m.get("text") !== textKey(view.state.doc.textContent) };
  });

  let model = $state<TaggingModel>();
  let modelInstalled = $state<boolean | null>(null);
  let finding = $state(false);

  /**
   * The word list, then the model: one step. In the desktop app the model is
   * needed (the word list alone guesses too much), so the first time this
   * offers the download, then carries on.
   */
  async function findSuggestions() {
    if (inDesktopApp && !modelInstalled) {
      model?.openDialog();
      return;
    }
    flush();
    finding = true;
    const key = (t: TagHit) => `${t.from}:${t.to}:${t.category}:${t.name}`;
    const before = new Set(view ? tagsIn(view.state.doc).map(key) : []);
    try {
      const r = await api.suggestTags(meta.id);
      Y.applyUpdate(ydoc, fromBase64(r.update), "core");
      let count = r.count;
      if (inDesktopApp && model) {
        flush();
        const m = await model.run();
        if (m) {
          Y.applyUpdate(ydoc, fromBase64(m.update), "core");
          count += m.count;
          count -= m.dropped;
        } else if (view) {
          // Stopped or failed: take back the word list's unchecked guesses
          // from this run, so only checked suggestions ever show.
          const tr = view.state.tr;
          for (const t of tagsIn(view.state.doc)) {
            if (t.status === "suggested" && !t.check && !before.has(key(t))) tr.removeMark(t.from, t.to, schema.marks.tag);
          }
          view.dispatch(tr);
          notice = "Stopped. Nothing new was added.";
          return;
        }
      }
      notice = count > 0 ? `Found ${count} new suggestion${count === 1 ? "" : "s"}` : "No new suggestions";
      if (view) {
        // Remember the run, so the button can say whether the script changed since.
        const m = ydoc.getMap("scan");
        ydoc.transact(() => {
          m.set("at", new Date().toISOString());
          m.set("text", textKey(view!.state.doc.textContent));
        });
      }
      await refreshScenes();
    } catch (e) {
      error = errorText(e);
    } finally {
      finding = false;
    }
  }

  function setType(type: BlockType) {
    if (!view) return;
    setBlockType(schema.nodes[type])(view.state, view.dispatch);
  }

  function goToScene(i: number) {
    if (!view) return;
    let n = -1;
    let target = -1;
    view.state.doc.forEach((node, pos) => {
      if (node.type === schema.nodes.scene_heading && ++n === i && target < 0) target = pos + 1;
    });
    if (target < 0) return;
    view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, target)));
    // Put the heading near the top of the page, every time (the editor's own
    // scrolling only moves as little as needed, so it often stayed put).
    (view.nodeDOM(target - 1) as HTMLElement | null)?.scrollIntoView({ block: "start", behavior: "smooth" });
  }

  // A hand-drawn line in one color, as a tile that repeats along a tag's bottom edge.
  function handLine(color: string): string {
    const svg = `<svg xmlns='http://www.w3.org/2000/svg' width='40' height='3' viewBox='0 0 40 3' preserveAspectRatio='none'><path d='M0 1.9C8 1.6 14 2.1 22 1.8S34 1.6 40 1.9' fill='none' stroke='${color}' stroke-width='2'/></svg>`;
    return `url("data:image/svg+xml,${encodeURIComponent(svg)}")`;
  }

  // Tag colors and markings for the editor, from the project palette.
  const tagCss = $derived(
    palette
      .map((c) => {
        const sel = `.page .tag[data-category="${c.id}"]`;
        const base = `${sel}{--c:${c.color};--soft:${withAlpha(c.color, 0.28)}}`;
        const look: Record<string, string> = {
          // Lines are drawn by hand (the Paper look): nearly straight, with a slight wobble.
          highlight: `${sel}.tag-accepted{background:${handLine(c.color)} left bottom / 40px 3px repeat-x,var(--soft)}`,
          circle: `${sel}.tag-accepted{outline:2px solid var(--c);border-radius:999px;outline-offset:1px}`,
          box: `${sel}.tag-accepted{outline:2px solid var(--c);outline-offset:1px}`,
          underline: `${sel}.tag-accepted{background:${handLine(c.color)} left bottom / 40px 3px repeat-x;padding-bottom:2px}`,
          asterisk: `${sel}.tag-accepted::after{content:"*";color:var(--c);font-weight:700}`,
        };
        return base + look[c.marking];
      })
      .join("\n"),
  );

  let savedFdx = $state("");
  async function saveFdx() {
    try {
      const path = await saveFinalDraft(meta.id, meta.title);
      if (path) {
        savedFdx = `Saved ${path.split(/[\\/]/).pop()}`;
        setTimeout(() => (savedFdx = ""), 4000);
      }
    } catch (e) {
      error = errorText(e);
    }
  }
</script>

<svelte:window onresize={placeBar} />

<svelte:head>
  {@html `<style>${tagCss}</style>`}
</svelte:head>

<div class="script-view">
  <header class="bar">
    <BackButton {onback} />
    <SectionIcon page="script" />
    <h2>{meta.title}</h2>
    <PageInfo page="script" />
    <Select class="type" value={blockType} onchange={(v) => setType(v as BlockType)} label="Paragraph type" title="Tab cycles paragraph types"
      options={BLOCKS.map((b) => ({ value: b, label: BLOCK_LABELS[b] }))} />
    <button class="btn icon-only" class:on={focus} onclick={() => (focus = !focus)} aria-pressed={focus}
      aria-label="Focus on the page" title={focus ? "Show the scene list and side panel again" : "Hide the scene list and side panel, just the page"}>
      {#if focus}<Minimize2 size={16} aria-hidden="true" />{:else}<Maximize2 size={16} aria-hidden="true" />{/if}
    </button>
    <HereNow place="script" />
    <span class="muted small status">{saving ? "Saving…" : savedFdx || "Saved"}</span>
    <ScriptPrint scriptId={meta.id} title={meta.title}
      more={inDesktopApp ? [{ label: "Final Draft file", icon: FileDown, title: "Accepted tags carry over", run: saveFdx }] : []} />
    {#if inDesktopApp && !readOnly}<TaggingModel bind:this={model} bind:installed={modelInstalled} scriptId={meta.id} ondownloaded={findSuggestions} />{/if}
    {#if !readOnly}
      <span class="find">
        <button class="btn" class:has-menu={inDesktopApp} class:done={scan && !scan.changed} onclick={findSuggestions} disabled={finding}
          title={!scan ? "Read the script and mark what each scene needs, for you to review"
            : scan.changed ? `The script changed since suggestions were found (${scan.at.toLocaleDateString()}). Read it again for new ones.`
            : `Suggestions found ${scan.at.toLocaleString([], { dateStyle: "medium", timeStyle: "short" })}. You can run it again any time.`}>
          {#if scan && !scan.changed && !finding}<Check size={15} aria-hidden="true" />{:else}<Sparkles size={15} aria-hidden="true" />{/if}
          {finding ? "Finding…" : !scan ? "Find suggestions" : scan.changed ? "Find new suggestions" : "Suggestions found"}
        </button>
        {#if inDesktopApp}<SplitMenu label="Suggestions model" items={[{ label: "Suggestions model…", icon: Sparkles, title: "Download or delete the model that reads the script", run: () => model?.openDialog() }]} />{/if}
      </span>
    {/if}
    {#if reviewMode}
      <button class="btn primary reviewing" onclick={stopReview} aria-pressed="true" title="Stop reviewing and go back to writing (Esc)"><Check size={15} aria-hidden="true" /> Reviewing · Done</button>
    {:else}
      <button class="btn primary" onclick={startReview} disabled={!suggestions.length} aria-pressed="false">Review {suggestions.length}</button>
    {/if}
  </header>

  {#if revisionsOn}
    <div class="revbar" role="region" aria-label="Script revisions">
      {#if currentRevision}
        <span class="chip" style:--rev={currentRevision.color}>{currentRevision.name} revision</span>
        <span class="small muted">started {short(currentRevision.started)}. Changed paragraphs get a star in its color.</span>
      {:else}
        <span class="chip white">White draft</span>
        <span class="small muted">The original. When this script goes out to the crew, start a revision so later changes are starred.</span>
      {/if}
      {#if revisions.length > 1}
        <span class="history small" aria-label="Earlier revisions">
          {#each revisions.slice(0, -1) as r (r.id)}<span class="dot" style:--rev={r.color} title="{r.name}, started {short(r.started)}"></span>{/each}
        </span>
      {/if}
      {#if !readOnly}
        <button class="btn small" onclick={startRevision} title="Start the next round of changes">Start {nextRevisionName} revision</button>

      {/if}
      {#if pages}
        {#if pages.locked_at}
          <span class="small muted" title="Revised pages keep their numbers; text that grows past a page goes on A and B pages">Page numbers locked {short(pages.locked_at)}{pages.added.length ? ` · added ${pages.added.join(", ")}` : ""}</span>
          {#if !readOnly}<button class="btn ghost small" onclick={() => lockPages(false)} title="Number pages 1, 2, 3 again">Unlock</button>{/if}
        {:else if !readOnly}
          <button class="btn ghost small" onclick={() => lockPages(true)} title="Once the script goes out, lock page numbers so changes never renumber pages: new text goes on pages like 12A">Lock page numbers</button>
        {/if}
      {/if}
      {#if currentRevision}
        <label class="small tint"><input type="checkbox" bind:checked={prefs.revisionTint} onchange={() => prefs.apply()} /> Tint the page</label>
        {#if !readOnly}
          <Select class="rev-more" label="More for the {currentRevision.name} revision" value=""
            options={[{ value: "cancel", label: "Cancel this revision…" }]}
            onchange={(v) => { if (v === "cancel") { revert = !!currentRevision?.can_revert; cancelling = true; } }}>
            {#snippet trigger()}<MoreHorizontal size={16} aria-hidden="true" />{/snippet}
          </Select>
        {/if}
      {/if}
    </div>
  {/if}

  {#if cancelling && currentRevision}
    <Modal title="Cancel the {currentRevision.name} Revision?" icon={Undo2} onclose={() => (cancelling = false)}>
      <div class="choices" role="radiogroup" aria-label="What happens to the script">
        <label class="choice" class:on={revert} class:off={!currentRevision.can_revert}>
          <input type="radio" name="rev-cancel" checked={revert} disabled={!currentRevision.can_revert} onchange={() => (revert = true)} />
          <span><b>Go back to before it started</b><br />
            <span class="small muted">{currentRevision.can_revert ? `The script goes back to how it was when you started the ${currentRevision.name} revision. Changes since then are undone.` : "This revision was started before the app kept a copy, so it can't go back."}</span></span>
        </label>
        <label class="choice" class:on={!revert}>
          <input type="radio" name="rev-cancel" checked={!revert} onchange={() => (revert = false)} />
          <span><b>Keep my changes</b><br /><span class="small muted">The revision and its stars go. The words stay as they are now.</span></span>
        </label>
      </div>
      <div class="acts">
        <button class="btn" onclick={() => (cancelling = false)}>Keep the revision</button>
        <button class="btn primary" onclick={cancelRevision}>Cancel revision</button>
      </div>
    </Modal>
  {/if}

  {#if readOnly}<p class="notice" role="note">View only: you can read the script but not change it. Ask your producer for script access.</p>{/if}
  {#if error}<p class="error" role="alert">{error} <button class="btn ghost small" onclick={() => (error = "")}>Dismiss</button></p>{/if}

  <div class="cols" class:focus>
    <nav class="scenes" aria-label="Scenes">
      <h3 class="muted small">Scenes · {scenes.length}</h3>
      <ol>
        {#each scenes as s, i (s.sid || i)}
          <li>
            <button class:active={i === sceneIndex} onclick={() => goToScene(i)}>
              <span class="num">{s.number}{#if revisionsOn && s.revised.length}{@const r = revisions.find((x) => x.id === s.revised.at(-1))}{#if r}<span class="star" style:color={r.color} title="Changed in the {r.name} revision">*</span>{/if}{/if}</span>
              <span class="head">{s.set || s.heading}</span>
              <span class="meta" title={PAGES_HELP}>{s.int_ext ?? ""} {s.time ?? ""} · {Math.floor(s.eighths / 8) ? `${Math.floor(s.eighths / 8)} ` : ""}{s.eighths % 8 ? `${s.eighths % 8}/8` : ""}</span>
              {#if s.tags.length}
                {@const r = reviewed(s)}
                <ProgressRing done={r.done} total={r.total} label="Scene {s.number}: {r.done} of {r.total} tags reviewed" />
              {/if}
              <span class="dots" aria-hidden="true">
                {#each s.tags.filter((t) => t.status === "accepted").slice(0, 10) as t}
                  <i style:background={catById.get(t.category)?.c.color}></i>
                {/each}
              </span>
            </button>
          </li>
        {/each}
      </ol>
    </nav>

    <main
      bind:this={paperWrap}
      class="paper-wrap"
      class:reviewing={reviewMode}
      class:tinted={revisionsOn && prefs.revisionTint && !!currentRevision}
      style:--rev-tint={currentRevision?.color}
    >
      {#if tagHere}
        {@const here = tagHere}
        <div class="tagbar card" class:below={barAt?.below} role="toolbar" aria-label="Change this tag" bind:clientHeight={barH} bind:clientWidth={barW}
          style:--tail="{Math.round(barAt?.tail ?? 0)}px" style:left="{Math.round(barAt?.x ?? 0)}px" style:top="{Math.round(barAt?.y ?? 0)}px" style:visibility={barAt ? "visible" : "hidden"}>
          <span class="tag-name" style:--c={catById.get(here.category)?.c.color}>{here.name || here.text}</span>
          {#if here.name && matchKey(here.name) !== matchKey(here.text)}<span class="small muted">for “{here.text.length > 24 ? here.text.slice(0, 24) + "…" : here.text}”</span>{/if}
          {#if here.status === "suggested"}<span class="small muted">(suggested)</span>{/if}
          <Select class="cat-pick" label="Category" value={here.category} options={palette.map((c) => ({ value: c.id, label: c.label, color: c.color }))}
            onchange={(v) => v !== here.category && retag(here, v)} />
          {#if renamingTag}
            <form class="rename" onsubmit={(e) => { e.preventDefault(); renameTag(here, newTagName); }}>
              <!-- svelte-ignore a11y_autofocus -->
              <input class="field small" bind:value={newTagName} aria-label="New name" autofocus
                onkeydown={(e) => { if (e.key === "Escape") { e.stopPropagation(); renamingTag = false; } }} />
              <button class="btn small primary" aria-label="Save name"><Check size={14} aria-hidden="true" /></button>
            </form>
          {:else if here.status === "accepted"}
            <button class="btn ghost small" onmousedown={(e) => e.preventDefault()} onclick={() => { newTagName = here.name || here.text; renamingTag = true; }}
              title="Give this one its own name, so it's a different thing in the breakdown"><Pencil size={13} aria-hidden="true" /> Rename</button>
          {/if}
          <button class="btn ghost small" onmousedown={(e) => e.preventDefault()} onclick={untagAtCursor}>Remove tag</button>
        </div>
      {:else if selectionText && !readOnly}
        <div class="tagbar card" class:below={barAt?.below} class:small-bar={!reviewMode && !tagOpen} role="toolbar" aria-label="Tag the selected words" bind:clientHeight={barH} bind:clientWidth={barW}
          style:--tail="{Math.round(barAt?.tail ?? 0)}px" style:left="{Math.round(barAt?.x ?? 0)}px" style:top="{Math.round(barAt?.y ?? 0)}px" style:visibility={barAt ? "visible" : "hidden"}>
          {#if !reviewMode && !tagOpen}
            <!-- While writing, just a small button: selecting words to cut or move them isn't interrupted. -->
            <button class="btn ghost small" onmousedown={(e) => e.preventDefault()} onclick={() => (tagOpen = true)} title="Tag these words for the breakdown (Alt+1 to Alt+0 picks a category straight away)">
              <Tag size={14} aria-hidden="true" /> Tag</button>
          {:else}
          {#if selectionTouchesCurrent && current}
            <button class="btn small primary" onmousedown={(e) => e.preventDefault()} onclick={moveCurrentToSelection}
              title="Make the suggestion cover exactly these words">Use for this suggestion</button>
            <span class="small muted">or</span>
          {/if}
          <span class="small muted">Tag “{selectionText.length > 24 ? selectionText.slice(0, 24) + "…" : selectionText}” as</span>
          {#each palette as c, i}
            <button class="chip" style:--c={c.color} onmousedown={(e) => e.preventDefault()} onclick={() => tagSelection(c)} title="Alt+{['1','2','3','4','5','6','7','8','9','0','-','='][i]}">{c.label}</button>
          {/each}
          {#if known.length}
            <Select class="same-as" label="Add to a tag that's already in the breakdown" placeholder="Same as…" value=""
              options={knownOptions}
              title="Add these words to something already tagged, like “car” to “beat-up car”"
              onchange={tagAsExisting} />
          {/if}
          {/if}
        </div>
      {/if}
      <div bind:this={host} class="editor-host"></div>
      {#each outline as o, i (i)}
        <span class="focus-box" aria-hidden="true" style:left="{o.x - 2}px" style:top="{o.y - 2}px" style:width="{o.w + 4}px" style:height="{o.h + 4}px"></span>
      {/each}
      {#if reviewMode && handles && current && !readOnly}
        {#each [["a", handles.a], ["b", handles.b]] as const as [end, h] (end)}
          <span class="grip {end}" role="slider" aria-label={end === "a" ? "Move the start of this suggestion" : "Move the end of this suggestion"}
            aria-valuenow={end === "a" ? current.from : current.to} tabindex="-1" title="Drag to change which words this suggestion covers"
            style:left="{h.x}px" style:top="{h.y}px" style:height="{h.h}px"
            onpointerdown={(e) => grab(e, end)} onpointermove={dragMove} onpointerup={drop} onpointercancel={drop}></span>
        {/each}
      {/if}
    </main>

    <aside class="side" class:wide={!!split}>
      <div class="side-tabs" role="tablist" aria-label="Beside the script">
        {#each SIDES as t (t.value)}
          <button role="tab" aria-selected={(split ?? "suggestions") === t.value} class:on={(split ?? "suggestions") === t.value}
            onclick={() => { prefs.scriptSide = t.value; prefs.apply(); }}>{t.label}</button>
        {/each}
      </div>
      {#if split}
        <ScenePane sid={scene?.sid ?? null} mode={split} onopen={() => scene && (split === "shots" ? onshots : onstoryboards)?.(scene.sid)} />
      {/if}
      <!-- The panel takes keys while it has focus; buttons inside do the same by mouse. -->
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <div
        class="card review"
        class:on={reviewMode}
        class:gone={!!split}
        bind:this={reviewPanel}
        tabindex="-1"
        role="application"
        onkeydown={onReviewKey}
        aria-label="Review suggestions"
      >
        <div class="row">
          <h3>Suggestions</h3>
          <span class="muted small">{suggestions.length} to review · {accepted} accepted</span>
        </div>
        {#if reviewMode && current}
          {@const cat = catById.get(current.category)}
          <p class="small muted">{reviewIndex + 1} of {suggestions.length}</p>
          {#if renaming}
            <form class="rename" onsubmit={(e) => { e.preventDefault(); if (current) rename(current, newName); }}>
              <!-- svelte-ignore a11y_autofocus -->
              <input class="field" bind:value={newName} aria-label="Name in the breakdown" autofocus onkeydown={(e) => { if (e.key === "Escape") { e.stopPropagation(); renaming = false; reviewPanel?.focus(); } }} />
              <button class="btn small primary" aria-label="Save name"><Check size={14} aria-hidden="true" /></button>
            </form>
          {:else}
            <p class="current">
              {#if cat}<Mark category={cat.c} position={cat.i} text={tidyName(current.category, current.name || current.text)} />{:else}{tidyName(current.category, current.name || current.text)}{/if}
              <button class="btn ghost small icon-only" onclick={startRename} title="Rename what it's called in the breakdown (R)" aria-label="Rename"><Pencil size={13} aria-hidden="true" /></button>
            </p>
          {/if}
          {#if appears > 1}<p class="small muted appears">Appears {appears} times in the script. <kbd>Shift</kbd> + Accept does them all.</p>{/if}
          {#if smart(current)}<p class="small smart-note"><Sparkles size={13} aria-hidden="true" /> Smarter suggestion: the model {current.check === "moved" ? "moved it to this category" : "read the scene and picked it"}.</p>{/if}
          <div class="as">
            <span class="muted small">as</span>
            <Select
              class="as-cat"
              label="Category for this suggestion"
              value={current.category}
              options={palette.map((c, i) => ({ value: c.id, label: `${keyLabels[i] ?? ""}  ${c.label}`.trim() }))}
              onchange={(v) => current && accept(current, false, v)}
            />
          </div>
          {#if knownOptions.length}
            <div class="as">
              <span class="muted small">same as</span>
              <Select class="same-as" label="Add to a tag that's already in the breakdown" placeholder="Nothing yet: a new tag"
                value={sameAs} options={[{ value: "", label: "Nothing: a new tag" }, ...knownOptions]}
                title="Add these words to a tag you already have, by its tag name"
                onchange={(v) => (sameAs = v)} />
            </div>
          {/if}
          <div class="actions">
            <button class="btn primary" onclick={() => acceptCurrent()}>{sameAsElement ? `Add to ${sameAsElement.name}` : "Accept"} <kbd>Enter</kbd></button>
            <button class="btn" onclick={() => reject(current)}>Reject <kbd>⌫</kbd></button>
            {#if reviewSteps.length}
              <button class="btn ghost" onclick={undoReview} title="Undo the last accept or reject (Ctrl+Z)"><Undo2 size={16} /> Undo</button>
            {/if}
          </div>
          <p class="small muted keys">
            <kbd>Shift</kbd> with either does every “{tidyName(current.category, current.name || current.text)}”. <kbd>↑</kbd><kbd>↓</kbd> move.
            Number keys pick a different category: <kbd>1</kbd> {palette[0]?.label}, <kbd>6</kbd> {palette[5]?.label}…
            <kbd>R</kbd> rename. <kbd>Ctrl</kbd><kbd>Z</kbd> undo. <kbd>Esc</kbd> back to writing.
            Drag the dots at either end to change its words, or select words on the page to tag them.
          </p>
        {:else if reviewMode}
          <p><strong>All caught up.</strong></p>
          {#if reviewSteps.length}
            <button class="btn ghost" onclick={undoReview} title="Undo the last accept or reject (Ctrl+Z)"><Undo2 size={16} /> Undo</button>
          {/if}
          <p class="small muted">Every suggestion is reviewed. Select words in the script to tag more by hand.</p>
          <button class="btn" onclick={stopReview}>Back to writing</button>
        {:else}
          <p class="small muted">
            {#if suggestions.length}Dotted words are suggestions. Press Review to go through them, or select any words to tag them yourself.
            {:else}Press Find suggestions and the app reads the script and marks what each scene needs. Or select any words to tag them yourself.{/if}
          </p>
          {#if notice}<p class="small notice">{notice}</p>{/if}
        {/if}
        {#if accepted}
          <div class="list-tabs" role="tablist" aria-label="Which tags to list">
            <button role="tab" aria-selected={listing === "review"} class:on={listing === "review"} onclick={() => (listing = "review")}>To review · {suggestions.length}</button>
            <button role="tab" aria-selected={listing === "accepted"} class:on={listing === "accepted"} onclick={() => (listing = "accepted")}>Accepted · {accepted}</button>
          </div>
        {/if}
        {#if byScene.length}
          <div class="by-scene" aria-label={listing === "accepted" ? "Accepted tags by scene" : "Suggestions by scene"}>
            {#each byScene as g (g.i)}
              {@const sc = scenes[g.i]}
              {@const open = !closedScenes.has(g.i)}
              <section class="sgroup">
                <button class="sgroup-head" aria-expanded={open} onclick={() => (open ? closedScenes.add(g.i) : closedScenes.delete(g.i))}>
                  <ChevronDown size={14} class={open ? "" : "shut"} aria-hidden="true" />
                  <span class="sname">{sc ? `${sc.number}. ${sc.heading}` : "Before the first scene"}</span>
                  <span class="scount">{g.items.length}</span>
                </button>
                {#if open}
                  <ul>
                    {#each g.items as it (it.k)}
                      {@const cat = catById.get(it.t.category)}
                      <li>
                        <button class="sitem" class:here={listing === "review" && reviewMode && current === it.t} onclick={() => pickSuggestion(it.k)}>
                          {#if cat}<Mark category={cat.c} position={cat.i} text={tidyName(it.t.category, it.t.name || it.t.text)} />{:else}{tidyName(it.t.category, it.t.name || it.t.text)}{/if}
                          <span class="small muted">{cat?.c.label ?? it.t.category}</span>
                          {#if smart(it.t)}<span class="spark" title="Smarter suggestion (from the model)"><Sparkles size={13} aria-label="Smarter suggestion" /></span>{/if}
                        </button>
                      </li>
                    {/each}
                  </ul>
                {/if}
              </section>
            {/each}
          </div>
        {/if}
        <button class="btn ghost small stats-btn" onclick={() => (statsOpen = true)} title="How suggestions fared in review"><BarChart3 size={14} aria-hidden="true" /> Suggestion stats</button>
      </div>

      {#if scene}
        <section class="card scene-box" class:gone={!!split}>
          <div class="row">
            <h3>Scene {scene.number}</h3>
            <span><LinkedButton sid={scene.sid} /><button class="btn ghost small" onclick={() => onbreakdown(scene.sid)}>Breakdown sheet →</button></span>
          </div>
          <p class="small muted">{scene.heading}</p>
          {#if scene.tags.length === 0}
            <p class="small muted">Nothing tagged in this scene yet.</p>
          {:else}
            <ul>
              {#each scene.tags as t}
                {@const cat = catById.get(t.category)}
                <li class:pending={t.status === "suggested"}>
                  {#if cat}<Mark category={cat.c} position={cat.i} text={tidyName(t.category, t.name)} />{/if}
                  <span class="small muted">{cat?.c.label ?? t.category}{t.status === "suggested" ? " · suggested" : ""}</span>
                </li>
              {/each}
            </ul>
          {/if}
          {#if scene.tags.length}<button class="btn ghost small" onclick={untagAtCursor}>Remove tag at cursor</button>{/if}
          <ShotCoverage selection={selectedParagraphs} speaking={scene.speaking} />
        </section>
      {/if}
    </aside>
  </div>
</div>


{#if statsOpen}<ReviewStats {palette} onclose={() => (statsOpen = false)} />{/if}

<style>
  /* Live cursors of other people editing the script at the same time. */
  :global(.ProseMirror-yjs-cursor) { position: relative; margin-left: -1px; margin-right: -1px; border-left: 2px solid; border-right: 0; word-break: normal; pointer-events: none; }
  :global(.ProseMirror-yjs-cursor > div) { position: absolute; top: -1.35em; left: -2px; font: 600 0.7rem/1 var(--font-ui, sans-serif); color: #fff; padding: 0.15rem 0.35rem; border-radius: 4px 4px 4px 0; white-space: nowrap; user-select: none; }
  .revbar { display: flex; gap: 0.6rem; align-items: center; flex-wrap: wrap; padding: 0.4rem 1.2rem; border-bottom: 1px solid var(--border); }
  .revbar .chip { font-weight: 700; font-size: 0.85rem; padding: 0.15rem 0.6rem; border-radius: 999px; border: 2px solid var(--rev, var(--border)); background: color-mix(in srgb, var(--rev, #fff) 18%, transparent); }
  .revbar .chip.white { --rev: #c8c8c8; }
  .revbar .history { display: inline-flex; gap: 0.2rem; }
  .revbar .dot { width: 0.7rem; height: 0.7rem; border-radius: 50%; background: var(--rev); display: inline-block; }
  .star { font-weight: 800; margin-left: 0.1rem; }
  .editor-host :global(.revised) { position: relative; }
  .editor-host :global(.revised)::after { content: "*"; position: absolute; right: -2.2rem; top: 0; font-weight: 800; font-size: 1.15em; color: var(--rev); }
  .script-view { height: var(--pane-h, 100vh); display: flex; flex-direction: column;  container-type: inline-size; }
  .script-view > .cols { flex: 1; min-height: 0; }
  :global(.select.type) { padding: 0.35rem 0.5rem; }
  .find { display: inline-flex; }
  .find .has-menu { border-top-right-radius: 0; border-bottom-right-radius: 0; }
  .status { min-width: 4.5rem; text-align: right; }
  .error { color: var(--danger); font-weight: 600; padding: 0.4rem 1.2rem; }
  .cols { display: grid; grid-template-columns: 15rem 1fr auto; min-height: 0; }
  /* Focus: just the page. The scene list and side panel come back with the same button. */
  .cols.focus { grid-template-columns: minmax(0, 1fr); }
  .cols.focus > .scenes, .cols.focus > .side { display: none; }
  .side { width: 20rem; }
  .side.wide { width: clamp(20rem, 32vw, 30rem); }
  .gone { display: none !important; }
  .side-tabs { display: flex; gap: 0.2rem; padding: 0.2rem; border: 1px solid var(--btn-edge); border-radius: 999px; }
  .side-tabs button {
    flex: 1; border: 0; background: none; font: inherit; font-size: 0.82rem; font-weight: 600; padding: 0.3rem 0.4rem;
    border-radius: 999px; cursor: var(--cur-pointer, pointer); color: var(--muted);
  }
  .side-tabs button:hover { color: var(--ink); }
  .side-tabs button.on { background: color-mix(in srgb, var(--accent) 16%, transparent); color: var(--ink); }
  .scenes { border-right: 1px solid var(--border); overflow: auto; padding: 0.8rem 0.5rem; }
  .scenes h3 { padding: 0 0.6rem 0.4rem; text-transform: uppercase; letter-spacing: 0.05em; }
  .scenes ol { list-style: none; margin: 0; padding: 0; }
  .scenes button {
    width: 100%; text-align: left; background: none; border: 0; border-radius: var(--radius-sm); padding: 0.45rem 0.6rem;
    display: grid; grid-template-columns: 2.4rem minmax(0, 1fr) auto; gap: 0 0.3rem; cursor: var(--cur-pointer, pointer);
  }
  .scenes button:hover { background: var(--surface-2); }
  .scenes button.active { background: color-mix(in srgb, var(--accent) 14%, transparent); }
  .num { font-weight: 800; color: var(--accent); grid-row: span 3; }
  .head { font-weight: 600; font-size: 0.88rem; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .meta { font-size: 0.75rem; color: var(--ink-3); grid-column: 2; }
  .dots { grid-column: 2; }
  .dots { display: flex; gap: 3px; margin-top: 3px; }
  .dots i { width: 7px; height: 7px; border-radius: 50%; }

  .paper-wrap { overflow: auto; padding: 2rem 1.5rem 6rem; background: var(--surface-2); position: relative; }
  /* Floats over the page just above (or below) its words: the page never moves for it. */
  .tagbar {
    position: absolute; z-index: 4; display: flex; flex-wrap: wrap; gap: 0.3rem; align-items: center;
    padding: 0.5rem 0.7rem; width: max-content; max-width: min(42rem, calc(100% - 2rem));
    translate: -50% 0; box-shadow: var(--shadow-lift);
  }
  .tagbar::after {
    content: ""; position: absolute; left: calc(50% + var(--tail, 0px)); bottom: -6px; width: 10px; height: 10px; translate: -50% 0; rotate: 45deg;
    background: var(--surface); border-right: 1px solid var(--border); border-bottom: 1px solid var(--border);
  }
  .tagbar.below::after { bottom: auto; top: -6px; rotate: 225deg; }
  .tag-name {
    font-weight: 800; font-size: 1rem; color: var(--ink); padding: 0.05rem 0.55rem; border-radius: 6px;
    background: color-mix(in srgb, var(--c, var(--accent)) 18%, transparent); border-left: 3px solid var(--c, var(--accent));
  }
  .tagbar :global(.cat-pick) { min-width: 9rem; }
  .tagbar.small-bar { padding: 0.15rem; }
  .appears { margin: 0.2rem 0 0; }
  .find .btn.done { color: var(--ink-2); }
  .reviewing { box-shadow: inset 0 0 0 2px var(--accent-ink), 0 0 0 2px var(--accent); }
  .list-tabs { display: flex; gap: 0.25rem; margin: 0.6rem 0 0.2rem; }
  .list-tabs button {
    flex: 1; border: 1px solid var(--border); background: transparent; color: var(--ink-2); border-radius: 999px;
    font: inherit; font-size: 0.78rem; font-weight: 650; padding: 0.2rem 0.5rem; cursor: var(--cur-pointer, pointer);
  }
  .list-tabs button.on { background: var(--accent); color: var(--accent-ink); border-color: var(--accent); }
  .chip {
    border: 1.5px solid var(--c); color: var(--ink); background: color-mix(in srgb, var(--c) 16%, transparent);
    border-radius: 999px; font-size: 0.75rem; font-weight: 650; padding: 0.1rem 0.55rem; cursor: var(--cur-pointer, pointer);
  }
  .chip.on { background: var(--c); color: #fff; }
  .as { display: flex; align-items: center; gap: 0.45rem; }
  /* Drag handles at each end of the suggestion under review. */
  .grip { position: absolute; width: 2px; margin-left: -1px; background: var(--accent); z-index: 3; touch-action: none; cursor: var(--cur-ew-resize, ew-resize); }
  .grip::before { content: ""; position: absolute; left: 50%; width: 12px; height: 12px; border-radius: 50%; background: var(--accent); border: 2px solid var(--border); transform: translateX(-50%); box-shadow: var(--shadow); }
  .grip.a::before { top: -10px; }
  .grip.b::before { bottom: -10px; }
  .grip::after { content: ""; position: absolute; inset: -6px -8px; }
  .rename { display: flex; gap: 0.35rem; align-items: center; }
  .rename input { flex: 1; min-width: 0; }
  .current { display: flex; align-items: center; gap: 0.3rem; }
  :global(.select.same-as) { padding: 0.15rem 0.5rem; font-size: 0.8rem; }
  :global(.select.as-cat) { flex: 1; min-width: 0; }

  /* minmax(0, 1fr) lets long words wrap instead of widening the panel past its
     column, which showed a sideways scroll bar next to a vertical one. */
  .side {
    border-left: 1px solid var(--border); overflow-y: auto; overflow-x: hidden; padding: 1rem;
    display: grid; grid-template-columns: minmax(0, 1fr); gap: 1rem; align-content: start;
  }
  .review, .scene-box { padding: 1rem; display: grid; grid-template-columns: minmax(0, 1fr); gap: 0.55rem; overflow-wrap: break-word; }
  .review:focus { outline: none; }
  .stats-btn { justify-self: start; display: inline-flex; align-items: center; gap: 0.3rem; }
  /* The icon sits on the first line when the note wraps. */
  .smart-note { display: flex; align-items: flex-start; gap: 0.35rem; color: var(--accent); margin: 0; line-height: 1.4; }
  .smart-note :global(svg) { flex: none; margin-top: calc((1.4em - 13px) / 2); }
  .by-scene { display: grid; gap: 0.35rem; max-height: 22rem; overflow: auto; border-top: 1px solid var(--border); padding-top: 0.6rem; }
  .sgroup ul { list-style: none; margin: 0.15rem 0 0.3rem; padding: 0 0 0 1.2rem; display: grid; gap: 0.1rem; }
  .sgroup-head {
    width: 100%; display: flex; align-items: center; gap: 0.35rem; background: none; border: 0; font: inherit; color: var(--ink);
    font-size: 0.8rem; font-weight: 700; padding: 0.2rem; border-radius: 6px; cursor: var(--cur-pointer, pointer); text-align: left;
  }
  .sgroup-head:hover { background: var(--surface-2); }
  .sgroup-head :global(svg) { flex: none; transition: transform 0.15s ease; }
  .sgroup-head :global(svg.shut) { transform: rotate(-90deg); }
  .sname { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; text-transform: uppercase; letter-spacing: 0.02em; }
  .scount { font-size: 0.72rem; color: var(--muted); background: var(--surface-2); border-radius: 999px; padding: 0 0.45rem; }
  .sitem {
    width: 100%; display: flex; align-items: center; gap: 0.45rem; background: none; border: 1px solid transparent; font: inherit; color: inherit;
    padding: 0.2rem 0.35rem; border-radius: 6px; cursor: var(--cur-pointer, pointer); text-align: left; font-size: 0.86rem;
  }
  .sitem:hover { background: var(--surface-2); }
  .sitem.here { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 8%, transparent); }
  .spark { margin-left: auto; color: var(--accent); display: inline-flex; }
  /* Smarter (model) suggestions get a small sparkle in the script too. */
  .editor-host :global(.tag-suggested[data-check="kept"]:not(:has(+ .tag-suggested[data-check="kept"]))::after),
  .editor-host :global(.tag-suggested[data-check="moved"]:not(:has(+ .tag-suggested[data-check="moved"]))::after) {
    content: ""; display: inline-block; width: 0.62em; height: 0.62em; margin-left: 1px; vertical-align: super; background: var(--c);
    -webkit-mask: url("/sparkle.svg") center / contain no-repeat; mask: url("/sparkle.svg") center / contain no-repeat;
    pointer-events: none;
  }
  .review.on { border-color: var(--accent); box-shadow: var(--focus); }
  .row { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: baseline; gap: 0.2rem 0.5rem; }
  h3 { font-size: 0.98rem; }
  .current { font-size: 1.1rem; display: flex; flex-wrap: wrap; gap: 0.5rem; align-items: center; }
  .actions { display: flex; gap: 0.4rem; flex-wrap: wrap; }
  .keys { line-height: 1.8; }
  kbd {
    font: 600 0.72rem var(--font-ui); border: 1px solid var(--border); border-bottom-width: 2px; border-radius: 5px;
    padding: 0 0.3rem; background: var(--surface-2); color: var(--ink); margin: 0 0.1rem;
  }
  .btn.primary kbd { background: rgb(255 255 255 / 0.2); border-color: rgb(255 255 255 / 0.45); color: inherit; }
  .notice { color: var(--good); font-weight: 600; }
  .scene-box ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.35rem; }
  .scene-box li { display: flex; flex-wrap: wrap; gap: 0.15rem 0.4rem; align-items: center; }
  .scene-box li.pending { opacity: 0.7; }

  /* The page: standard screenplay layout in Courier. */
  .editor-host :global(.page) {
    background: #fff; color: #111; max-width: 50rem; margin: 0 auto; min-height: 60rem;
    padding: 4rem 4rem 4rem 6rem; box-shadow: var(--shadow); border-radius: 4px;
    font: 12pt/1.25 var(--font-script); outline: none; white-space: pre-wrap;
  }
  /* Revision pages are printed on colored paper; tint the page to match. */
  .tinted .editor-host :global(.page) { background: color-mix(in srgb, var(--rev-tint) 14%, #fff); }
  .revbar .tint { display: inline-flex; align-items: center; gap: 0.3rem; margin-left: auto; }
  .revbar :global(.rev-more) { padding: 0.25rem 0.45rem; }
  .choices { display: grid; gap: 0.45rem; }
  .choice { display: flex; gap: 0.55rem; align-items: start; padding: 0.6rem 0.75rem; border: 1px solid var(--border); border-radius: var(--radius-sm); cursor: var(--cur-pointer, pointer); }
  .choice.on { border-color: var(--accent); }
  .choice.off { opacity: 0.6; cursor: var(--cur-default, default); }
  .choice input { margin-top: 0.2rem; }
  .acts { display: flex; justify-content: flex-end; gap: 0.5rem; }
  .editor-host :global(.sp) { margin: 0 0 1.25em; }
  .editor-host :global(.sp-scene_heading) { text-transform: uppercase; font-weight: 700; margin-top: 2.2em; position: relative; scroll-margin-top: 1.5rem; }
  .editor-host :global(.sp-scene_heading::before) {
    content: attr(data-number); position: absolute; left: -4.5rem; width: 3.5rem; text-align: right; color: var(--accent);
  }
  .editor-host :global(.sp-character) { margin: 0 0 0 22ch; text-transform: uppercase; }
  .editor-host :global(.sp-parenthetical) { margin: 0 0 0 16ch; max-width: 25ch; }
  .editor-host :global(.sp-dialogue) { margin: 0 0 1.25em 10ch; max-width: 35ch; }
  .editor-host :global(.sp-dialogue + .sp-parenthetical), .editor-host :global(.sp-parenthetical + .sp-dialogue) { margin-top: 0; }
  .editor-host :global(.sp-transition) { text-align: right; text-transform: uppercase; }
  .editor-host :global(.sp-centered) { text-align: center; }
  .editor-host :global(.tag) { border-radius: 3px; }
  .editor-host :global(.tag-suggested) {
    background: color-mix(in srgb, var(--c) 10%, transparent);
    text-decoration: underline dotted 2px var(--c); text-underline-offset: 4px;
  }
  .editor-host :global(.tag-dropped) { background: none; text-decoration: none; }
  .editor-host :global(.tag-pop) { animation: tag-pop 0.45s ease-out; display: inline-block; }
  @keyframes tag-pop {
    0% { transform: scale(1); }
    40% { transform: scale(1.12); box-shadow: 0 0 0 4px color-mix(in srgb, var(--accent) 30%, transparent); }
    100% { transform: scale(1); }
  }
  /* Top and bottom only, so words split by other marks still read as one outlined run. */
  .editor-host :global(.tag-focus) { background: color-mix(in srgb, var(--accent) 14%, transparent); }
  /* The page is its own layer, so the focus outline and drag handles always sit on top of it. */
  .editor-host { isolation: isolate; }
  .focus-box { position: absolute; z-index: 2; pointer-events: none; border-top: 2.5px solid var(--accent); border-bottom: 2.5px solid var(--accent); }
  .reviewing .editor-host :global(.page) { caret-color: transparent; }
  /* Half a screen in the two-pane view: the scene list folds away and the side panel narrows, so the page keeps its shape. */
  @container (max-width: 1100px) {
    .cols { grid-template-columns: minmax(0, 1fr) auto; }
    .scenes { display: none; }
    .side { width: 16.5rem; }
    .side.wide { width: 19rem; }
    .paper-wrap { padding-left: 1rem; padding-right: 1rem; }
    .side-tabs button { font-size: 0.76rem; padding: 0.3rem 0.15rem; }
  }
</style>
