<script lang="ts">
  // Everything tied to one scene, beside any page: its shoot day, cast, other
  // tagged things, shots, and storyboard frames. Each one opens its page.
  import { X, Calendar, FileText, ClipboardList, Users, Film, PanelsTopLeft } from "@lucide/svelte";
  import { api, errorText } from "$lib/api";
  import { pictureUrl } from "$lib/pictures.svelte";
  import { remote } from "$lib/remote.svelte";
  import { dayLabel, formatPages, sceneNum, shortDate } from "$lib/strips";
  import type { BoardDay, CategoryStyle as Category, DocumentMeta, Frame, Scene, SceneStrip, Shot } from "$lib/types";
  import type { Nav } from "./Home.svelte";
  import Mark from "./Mark.svelte";

  let { sid, palette, documents, onnav, onclose }: {
    sid: string;
    palette: Category[];
    documents: DocumentMeta[];
    /** Opens a page; focus = a scene to scroll to there. */
    onnav: (to: Nav, focus?: string) => void;
    onclose: () => void;
  } = $props();

  let strip = $state<SceneStrip | null>(null);
  let day = $state<BoardDay | null>(null);
  let scene = $state<Scene | null>(null);
  let sceneIndex = $state(-1);
  let shots = $state<Shot[]>([]);
  let frames = $state<Frame[]>([]);
  let urls = $state<Record<string, string>>({});
  let error = $state("");
  let loaded = $state(false);

  const doc = $derived(documents.find((d) => d.id === strip?.script) ?? null);
  const catById = $derived(new Map(palette.map((c, i) => [c.id, { c, i }])));
  /** Tagged things by category, palette order, cast first as on a breakdown sheet. */
  const groups = $derived.by(() => {
    if (!scene) return [];
    const by = new Map<string, { name: string; suggested: boolean }[]>();
    for (const t of scene.tags) {
      const list = by.get(t.category) ?? [];
      if (!list.some((x) => x.name.toLowerCase() === t.name.toLowerCase())) list.push({ name: t.name, suggested: t.status === "suggested" });
      by.set(t.category, list);
    }
    return [...by.entries()]
      .map(([id, items]) => ({ id, cat: catById.get(id), items }))
      .sort((a, b) => (a.cat?.i ?? 999) - (b.cat?.i ?? 999));
  });

  async function load(id: string) {
    error = "";
    try {
      const [board, list, allFrames] = await Promise.all([api.board(), api.shotList(), api.frames()]);
      day = board.days.find((d) => d.strips.some((s) => s.kind === "scene" && s.scene.sid === id)) ?? null;
      const entry = list.find((s) => s.scene.sid === id);
      strip =
        entry?.scene ??
        board.unscheduled.find((s) => s.sid === id) ??
        board.days.flatMap((d) => d.strips).flatMap((s) => (s.kind === "scene" && s.scene.sid === id ? [s.scene] : []))[0] ??
        null;
      shots = entry?.shots ?? [];
      const mine = new Set(shots.map((s) => s.id));
      frames = allFrames.filter((f) => mine.has(f.shot));
      for (const f of frames) if (f.available && !urls[f.blob]) pictureUrl(f.blob).then((u) => (urls[f.blob] = u), () => {});
      if (strip) {
        const scenes = await api.scenes(strip.script);
        sceneIndex = scenes.findIndex((s) => s.sid === id);
        scene = scenes[sceneIndex] ?? null;
      } else {
        scene = null;
        sceneIndex = -1;
      }
    } catch (e) {
      error = errorText(e);
    }
    loaded = true;
  }

  $effect(() => {
    void remote.settled;
    load(sid);
  });

  // The panel sits over the page, just under its top bar, so the page
  // doesn't jump sideways when it opens.
  let top = $state(72);
  function placeUnderBar() {
    const bar = document.querySelector(".pane.active .bar") ?? document.querySelector(".pane .bar");
    top = Math.max(8, Math.round((bar?.getBoundingClientRect().bottom ?? 64) + 8));
  }
  $effect(() => {
    placeUnderBar();
    const ro = new ResizeObserver(placeUnderBar);
    const bar = document.querySelector(".pane.active .bar") ?? document.querySelector(".pane .bar");
    if (bar) ro.observe(bar);
    addEventListener("scroll", placeUnderBar, true);
    return () => {
      ro.disconnect();
      removeEventListener("scroll", placeUnderBar, true);
    };
  });

  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape" && !document.querySelector("dialog[open]")) onclose();
  }
  /** It floats over the page, so a click anywhere else puts it away. */
  let panel = $state<HTMLElement>();
  function outside(e: PointerEvent) {
    const t = e.target as Element | null;
    if (!panel || !t || panel.contains(t)) return;
    // Its own buttons toggle it; pop-ups opened from it keep it.
    if (t.closest("button.linked, .modal, dialog, [role=dialog], .menu, [role=menu], [role=listbox]")) return;
    onclose();
  }
</script>

<svelte:window onkeydown={onkey} onresize={placeUnderBar} onpointerdowncapture={outside} />

<aside bind:this={panel} class="linked card side-panel" style:top="{Math.round(top)}px" aria-label="Everything tied to this scene">
  <header>
    <div>
      <p class="eyebrow">Linked to</p>
      <h3>{strip ? `Scene ${sceneNum(strip)}` : "Scene"}</h3>
      {#if strip}<p class="small muted">{strip.heading}</p>{/if}
    </div>
    <button class="btn ghost icon-only" onclick={onclose} aria-label="Close" title="Close (Esc)"><X size={16} /></button>
  </header>

  {#if error}<p class="error">{error}</p>{/if}
  {#if loaded && !strip && !error}<p class="small muted">This scene is no longer in the script.</p>{/if}

  {#if strip}
    {#if scene?.synopsis}<p class="synopsis">{scene.synopsis}</p>{/if}

    <section>
      <h4><Calendar size={14} aria-hidden="true" /> Shoot day</h4>
      <button class="row" onclick={() => onnav({ kind: "stripboard" }, sid)}>
        {#if day}
          <strong>{dayLabel(day)}</strong>{#if shortDate(day.date)}<span class="muted"> · {shortDate(day.date)}</span>{/if}
        {:else}
          <span class="muted">Not scheduled yet</span>
        {/if}
        <span class="muted end">{formatPages(strip.eighths)} pg</span>
      </button>
    </section>

    {#if doc}
      <section>
        <h4><FileText size={14} aria-hidden="true" /> Script</h4>
        <div class="pair">
          <button class="row" onclick={() => onnav({ kind: "script", doc: doc!, scene: sceneIndex >= 0 ? sceneIndex : undefined })}><FileText size={14} aria-hidden="true" /> Read it in the script</button>
          <button class="row" onclick={() => onnav({ kind: "breakdown", doc: doc!, sid })}><ClipboardList size={14} aria-hidden="true" /> Breakdown sheet</button>
        </div>
      </section>
    {/if}

    <section>
      <h4><Users size={14} aria-hidden="true" /> Cast and tagged things</h4>
      {#if groups.length === 0}
        <p class="small muted">Nothing tagged yet.</p>
      {:else}
        <ul class="groups">
          {#each groups as g (g.id)}
            <li>
              <button class="cat" onclick={() => onnav(g.id === "cast" ? { kind: "people", tab: "cast" } : { kind: "department", category: g.id })}
                title={g.id === "cast" ? "Open the cast list" : `Open the ${g.cat?.c.label ?? g.id} list`}>
                {g.cat?.c.label ?? g.id}
              </button>
              <span class="items">
                {#each g.items as it}
                  <span class:pending={it.suggested} title={it.suggested ? "Suggested, not reviewed yet" : undefined}>
                    {#if g.cat}<Mark category={g.cat.c} position={g.cat.i} text={it.name} />{:else}{it.name}{/if}
                  </span>
                {/each}
              </span>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <section>
      <h4><Film size={14} aria-hidden="true" /> Shots</h4>
      {#if shots.length === 0}
        <button class="row muted" onclick={() => onnav({ kind: "shot_list" }, sid)}>No shots planned yet</button>
      {:else}
        <ul class="shots">
          {#each shots as s (s.id)}
            <li>
              <button class="row" class:done={s.done} onclick={() => onnav({ kind: "shot_list" }, sid)}>
                <strong>{s.number}</strong>
                <span class="muted">{[s.size, s.angle, s.movement].filter(Boolean).join(" · ")}</span>
                {#if s.description}<span class="desc">{s.description}</span>{/if}
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    {#if shots.length}
      <section>
        <h4><PanelsTopLeft size={14} aria-hidden="true" /> Storyboards</h4>
        {#if frames.length === 0}
          <button class="row muted" onclick={() => onnav({ kind: "storyboards" }, sid)}>No frames yet</button>
        {:else}
          <div class="frames">
            {#each frames as f (f.id)}
              {@const shot = shots.find((s) => s.id === f.shot)}
              <button class="frame" onclick={() => onnav({ kind: "storyboards" }, sid)} title="Shot {shot?.number}{f.caption ? `: ${f.caption}` : ''}">
                {#if urls[f.blob]}<img src={urls[f.blob]} alt="Frame for shot {shot?.number}" />{:else}<span class="small muted">{shot?.number}</span>{/if}
              </button>
            {/each}
          </div>
        {/if}
      </section>
    {/if}
  {/if}
</aside>

<style>
  .linked {
    position: fixed; right: 1rem; top: 4.5rem; bottom: 1rem; width: min(22rem, calc(100vw - 2rem)); z-index: 14;
    padding: 1rem; display: flex; flex-direction: column; gap: 0.9rem; overflow: auto; box-shadow: var(--shadow-lift);
  }
  header { display: flex; justify-content: space-between; align-items: start; gap: 0.5rem; }
  header p { margin: 0.15rem 0 0; }
  .eyebrow { text-transform: uppercase; letter-spacing: 0.08em; font-size: 0.7rem; font-weight: 700; color: var(--accent); margin: 0; }
  h3 { font-size: 1.05rem; margin: 0; }
  h4 { display: flex; align-items: center; gap: 0.35rem; font-size: 0.78rem; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); margin: 0 0 0.35rem; }
  section { display: grid; }
  .synopsis { margin: 0; font-style: italic; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.3rem; }
  .row {
    display: flex; align-items: center; gap: 0.4rem; flex-wrap: wrap; width: 100%; text-align: left; font: inherit; color: inherit;
    background: none; border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 0.4rem 0.6rem; cursor: var(--cur-pointer, pointer);
  }
  .row:hover { border-color: var(--accent); }
  .row .end { margin-left: auto; }
  .row.done strong { text-decoration: line-through; }
  .desc { flex-basis: 100%; font-size: 0.85rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pair { display: grid; gap: 0.3rem; }
  .groups li { display: grid; gap: 0.2rem; }
  .cat { justify-self: start; background: none; border: 0; padding: 0; font: inherit; font-size: 0.8rem; font-weight: 700; color: var(--accent); cursor: var(--cur-pointer, pointer); }
  .cat:hover { text-decoration: underline; }
  .items { display: flex; flex-wrap: wrap; gap: 0.3rem 0.5rem; }
  .pending { opacity: 0.6; }
  .frames { display: grid; grid-template-columns: repeat(3, 1fr); gap: 0.35rem; }
  .frame { aspect-ratio: 16 / 9; padding: 0; border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--surface); overflow: hidden; cursor: var(--cur-pointer, pointer); display: grid; place-items: center; }
  .frame:hover { border-color: var(--accent); }
  .frame img { width: 100%; height: 100%; object-fit: cover; }
  .error { color: var(--danger); font-weight: 600; }
</style>
