<script lang="ts">
  import Select from "./Select.svelte";
  import { exampleFor } from "$lib/examples";
  import { Trash2 } from "@lucide/svelte";
  // Hand editing for the shared catalog of elements. The script breakdown
  // (Phase 1) fills the same catalog automatically; people can always add,
  // fix or remove entries here.
  import { remote } from "$lib/remote.svelte";
  import { api, errorText } from "$lib/api";
  import type { CategoryStyle, Element } from "$lib/types";
  import Mark from "./Mark.svelte";
  import PictureButton from "./PictureButton.svelte";

  let { palette, onchange }: { palette: CategoryStyle[]; onchange: () => void } = $props();

  let elements = $state<Element[]>([]);
  let category = $state("props");
  let name = $state("");
  let notes = $state("");
  let query = $state("");
  let error = $state("");
  let confirming = $state<string | null>(null);
  let justAdded = $state<string | null>(null);

  async function refresh() {
    try {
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
</script>

<section class="card catalog">
  <div class="head">
    <div>
      <h2>Catalog</h2>
      <p class="muted small">Every prop, costume, vehicle, and more, listed once and shared by every sheet.</p>
    </div>
    <input class="field search" type="search" placeholder="Search elements" bind:value={query} aria-label="Search elements" />
  </div>

  <form class="add" onsubmit={add}>
    <Select bind:value={category} label="Category" options={palette.map((c) => ({ value: c.id, label: c.label }))} />
    <input class="field" bind:value={name} placeholder={exampleFor(category) ? `Name, e.g. ${exampleFor(category)}` : "Name"} aria-label="Element name" required />
    <input class="field" bind:value={notes} placeholder="Notes (optional)" aria-label="Notes" />
    <button class="btn primary" disabled={!name.trim()}>Add</button>
  </form>
  {#if error}<p class="error" role="alert">{error}</p>{/if}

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
                <Mark category={g.c} position={g.position} text={e.name} />
                {#if e.notes}<span class="muted small notes">{e.notes}</span>{/if}
                <PictureButton target="element:{e.id}" title={e.name} />
                <button class="btn ghost small remove" class:confirm={confirming === e.id} onclick={() => remove(e.id)} onblur={() => (confirming = null)}>
                  {#if confirming === e.id}Remove?{:else}<Trash2 size={14} />{/if}
                  <span class="sr-only">Remove {e.name}</span>
                </button>
              </li>
            {/each}
          </ul>
        </div>
      {/each}
    </div>
  {/if}
</section>

<style>
  .catalog { padding: 1.2rem; display: grid; gap: 0.9rem; }
  .head { display: flex; justify-content: space-between; gap: 1rem; align-items: start; flex-wrap: wrap; }
  .search { width: 14rem; }
  .add { display: grid; grid-template-columns: 12rem 1fr 1fr auto; gap: 0.5rem; }
  @media (max-width: 900px) { .add { grid-template-columns: 1fr 1fr; } }
  .error { color: var(--danger); font-weight: 600; }
  .empty { padding: 1.5rem; text-align: center; border: 2px dashed var(--border); border-radius: var(--radius); }
  .groups { display: grid; grid-template-columns: repeat(auto-fill, minmax(16rem, 1fr)); gap: 1rem; }
  h3 { font-size: 0.85rem; text-transform: uppercase; letter-spacing: 0.05em; margin-bottom: 0.4rem; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.35rem; }
  li { display: flex; align-items: center; gap: 0.5rem; min-height: 2rem; }
  .notes { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 1; min-width: 0; }
  .remove { margin-left: auto; padding: 0.15rem 0.55rem; color: var(--ink-3); }
  .remove.confirm { color: var(--danger); }
  .pop { animation: pop 0.35s cubic-bezier(.2,.9,.3,1.5); }
  @keyframes pop { from { transform: scale(0.85); opacity: 0; } }
</style>
