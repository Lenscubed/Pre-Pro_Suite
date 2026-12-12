<script lang="ts">
  import Select from "./Select.svelte";
  import { exampleFor } from "$lib/examples";
  import { ChevronRight, FileX2, Trash2, WandSparkles } from "@lucide/svelte";
  // Hand editing for the shared catalog of elements. The script breakdown
  // (Phase 1) fills the same catalog automatically; people can always add,
  // fix or remove entries here.
  import { remote } from "$lib/remote.svelte";
  import { api, errorText } from "$lib/api";
  import type { CategoryStyle, Element } from "$lib/types";
  import Mark from "./Mark.svelte";
  import PictureButton from "./PictureButton.svelte";
  import { proOn } from "$lib/pro";
  import { proState } from "$lib/proState.svelte";

  let { palette, onchange }: { palette: CategoryStyle[]; onchange: () => void } = $props();

  let elements = $state<Element[]>([]);
  let category = $state("props");
  let name = $state("");
  let notes = $state("");
  let query = $state("");
  // Folded on Home until wanted; it opens by itself when something needs a look.
  let open = $state(false);
  const total = $derived(elements.length);
  let error = $state("");
  let confirming = $state<string | null>(null);
  let justAdded = $state<string | null>(null);
  // Elements that came from script tags no script uses any more.
  let unused = $state<Set<string>>(new Set());

  async function refresh() {
    try {
      unused = new Set(await api.unusedElements());
      if (unused.size) open = true;
      elements = query.trim() ? await api.searchElements(query) : await api.listElements();
    } catch (e) {
      error = errorText(e);
    }
  }

  $effect(() => {
    void query;
    void remote.settled; // reload after changes from another computer
    refresh();
  });

  async function add(e: Event) {
    e.preventDefault();
    error = "";
    try {
      const added = await api.addElement(category, name, notes);
      name = "";
      notes = "";
      justAdded = added.id;
      await refresh();
      onchange();
    } catch (err) {
      error = errorText(err);
    }
  }

  /** Done in post: off on-set lists, equipment, and call sheets; on the visual effects list. */
  async function togglePost(e: Element) {
    try {
      await api.updateElement(e.id, { in_post: !e.in_post });
      await refresh();
      onchange();
    } catch (err) {
      error = errorText(err);
    }
  }

  /** Keeps an element that's no longer in the script, and stops flagging it. */
  async function keep(id: string) {
    try {
      await api.updateElement(id, { from_script: false });
      await refresh();
      onchange();
    } catch (err) {
      error = errorText(err);
    }
  }

  async function remove(id: string) {
    if (confirming !== id) {
      confirming = id;
      return;
    }
    confirming = null;
    try {
      await api.removeElement(id);
      await refresh();
      onchange();
    } catch (err) {
      error = errorText(err);
    }
  }

  const groups = $derived(
    palette
      .map((c, position) => ({ c, position, items: elements.filter((e) => e.category === c.id) }))
      .filter((g) => g.items.length > 0),
  );
  // Searching shortens the list; keep the card's height while a search is
  // typed, so the page doesn't jump up under the search box.
  let box = $state<HTMLElement>();
  let held = $state(0);
  function hold() {
    if (query.trim() && !held && box) held = box.offsetHeight;
    else if (!query.trim()) held = 0;
  }
  // "Done in post" is part of the visual effects advanced tool.
  const vfxOn = $derived(proOn(proState.pro, "visual_effects"));
</script>

<section class="card catalog" bind:this={box} style:min-height={held && open ? `${held}px` : undefined}>
  <div class="head">
    <button class="fold" aria-expanded={open} onclick={() => (open = !open)}>
      <ChevronRight size={18} class={open ? "turned" : ""} aria-hidden="true" />
      <span>
        <h2>Catalog <span class="muted count">· {total}</span></h2>
        {#if open}<span class="muted small">Every prop, costume, vehicle, and more, listed once and shared by every sheet.</span>{/if}
      </span>
    </button>
    {#if open}<input class="field search" type="search" placeholder="Search elements" bind:value={query} onbeforeinput={() => { if (!held && box) held = box.offsetHeight; }} oninput={hold} aria-label="Search elements" />{/if}
  </div>
  {#if open}

  <form class="add" onsubmit={add}>
    <Select bind:value={category} label="Category" options={palette.map((c) => ({ value: c.id, label: c.label }))} />
    <input class="field" bind:value={name} placeholder={exampleFor(category) ? `Name, e.g. ${exampleFor(category)}` : "Name"} aria-label="Element name" required />
    <input class="field" bind:value={notes} placeholder="Notes (optional)" aria-label="Notes" />
    <button class="btn primary" disabled={!name.trim()}>Add</button>
  </form>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if unused.size}
    <p class="flagged small" role="note">
      <FileX2 size={16} aria-hidden="true" />
      {unused.size === 1 ? "1 element is" : `${unused.size} elements are`} no longer in the script, because the words were
      changed or the scene was cut. Keep or remove {unused.size === 1 ? "it" : "each one"} below.
    </p>
  {/if}

  {#if groups.length === 0}
    <div class="empty">
      <p><strong>{query ? "Nothing matches that search." : "Your catalog is empty."}</strong></p>
      <p class="muted small">
        {query ? "Try a shorter word." : "Add elements above, or import a script and they'll fill in."}
      </p>
    </div>
  {:else}
    <div class="groups">
      {#each groups as g (g.c.id)}
        <div class="group">
          <h3 style:color="color-mix(in srgb, {g.c.color} 72%, var(--ink))">{g.c.label} <span class="muted">· {g.items.length}</span></h3>
          <ul>
            {#each g.items as e (e.id)}
              <li class:pop={justAdded === e.id}>
                <span class="what">
                  <Mark category={g.c} position={g.position} text={e.name} />
                  {#if e.notes}<span class="muted small notes">{e.notes}</span>{/if}
                  {#if unused.has(e.id)}
                    <span class="gone small" title="No script tags this any more"><FileX2 size={13} aria-hidden="true" /> Not in script</span>
                    <button class="btn ghost small" onclick={() => keep(e.id)} title="Keep it anyway and stop flagging it">Keep</button>
                  {/if}
                  {#if e.in_post}<span class="post small" title="Done in post: on the visual effects list, off on-set lists and call sheets">Done in post</span>{/if}
                </span>
                <span class="acts">
                {#if g.c.id !== "cast" && g.c.id !== "visual_effects" && (vfxOn || e.in_post)}
                  <button class="btn ghost small post-btn quiet" class:on={e.in_post} onclick={() => togglePost(e)}
                    title={e.in_post ? "Back on set: show it on department lists and call sheets again" : "Done in post: move it to the visual effects list, off on-set lists and call sheets"}
                    aria-label={e.in_post ? `${e.name} is done on set` : `${e.name} is done in post`} aria-pressed={!!e.in_post}><WandSparkles size={14} aria-hidden="true" /></button>
                {/if}
                <PictureButton target="element:{e.id}" title={e.name} />
                <button class="btn ghost small remove quiet" class:confirm={confirming === e.id} onclick={() => remove(e.id)} onblur={() => (confirming = null)}>
                  {#if confirming === e.id}Remove?{:else}<Trash2 size={14} />{/if}
                  <span class="sr-only">Remove {e.name}</span>
                </button>
                </span>
              </li>
            {/each}
          </ul>
        </div>
      {/each}
    </div>
  {/if}
  {/if}
</section>

<style>
  .post { color: #00829f; font-weight: 600; white-space: nowrap; }
  .post-btn { color: var(--ink-3); }
  .post-btn.on { color: #00829f; }
  .catalog { padding: var(--pad-card); display: grid; gap: 0.9rem; }
  .fold { display: flex; gap: 0.5rem; align-items: start; background: none; border: 0; padding: 0; font: inherit; color: inherit; text-align: left; cursor: var(--cur-pointer, pointer); }
  .fold > span { display: grid; gap: 0.15rem; }
  .fold :global(svg) { margin-top: 0.2rem; transition: transform 0.15s; flex: none; }
  .fold :global(svg.turned) { transform: rotate(90deg); }
  .count { font-weight: 500; }
  .head { display: flex; justify-content: space-between; gap: 1rem; align-items: start; flex-wrap: wrap; }
  .search { width: 14rem; }
  .add { display: grid; grid-template-columns: 12rem 1fr 1fr auto; gap: 0.5rem; }
  @media (max-width: 900px) { .add { grid-template-columns: 1fr 1fr; } }
  .error { color: var(--danger); font-weight: 600; }
  .empty { padding: 1.5rem; text-align: center; border: 2px dashed var(--border); border-radius: var(--radius); }
  .groups { display: grid; grid-template-columns: repeat(auto-fill, minmax(16rem, 1fr)); gap: 1rem; }
  h3 { font-size: 0.85rem; text-transform: uppercase; letter-spacing: 0.05em; margin-bottom: 0.4rem; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.35rem; }
  li { display: flex; align-items: center; gap: 0.4rem; min-height: 2rem; }
  /* The name and its notes wrap; the buttons keep their own space on the right. */
  .what { flex: 1; min-width: 0; display: flex; flex-wrap: wrap; align-items: center; gap: 0.15rem 0.45rem; overflow-wrap: anywhere; }
  .what :global(.mark) { max-width: 100%; white-space: normal; }
  .acts { flex: none; display: flex; align-items: center; gap: 0.25rem; }
  .notes { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; max-width: 100%; }
  .remove { padding: 0.15rem 0.55rem; color: var(--ink-3); }
  .remove.confirm { color: var(--danger); }
  .flagged { display: flex; gap: 0.45rem; align-items: center; padding: 0.55rem 0.75rem; border-radius: var(--radius); background: color-mix(in srgb, #e6a700 16%, transparent); }
  .gone { display: inline-flex; align-items: center; gap: 0.2rem; color: color-mix(in srgb, #d18700 70%, var(--ink)); font-weight: 600; white-space: nowrap; }
  .pop { animation: pop 0.35s cubic-bezier(.2,.9,.3,1.5); }
  @keyframes pop { from { transform: scale(0.85); opacity: 0; } }
</style>
