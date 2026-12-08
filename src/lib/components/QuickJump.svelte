<script lang="ts">
  // Ctrl+K (Cmd+K on a Mac): type a few letters to find anything in the
  // production: pages, scenes, people, places, shots, gear, comments, and
  // words in the script.
  import { Search, House } from "@lucide/svelte";
  import { onMount } from "svelte";
  import Modal from "./Modal.svelte";
  import SectionIcon from "./SectionIcon.svelte";
  import { api } from "$lib/api";
  import { jumpTargets, lineTargets, recordTargets, searchJump, type JumpItem, type JumpRecords } from "$lib/jump";
  import type { ProjectSummary, Scene, TextHit } from "$lib/types";

  let { summary, onjump, onclose }: {
    summary: ProjectSummary;
    onjump: (item: JumpItem) => void;
    onclose: () => void;
  } = $props();

  let query = $state("");
  let active = $state(0);
  let scenes = $state<Record<string, Scene[]>>({});
  let records = $state<JumpRecords>({});
  let lines = $state<JumpItem[]>([]);
  const items = $derived([...jumpTargets(summary, scenes), ...recordTargets(summary, records, scenes), ...lines]);
  const hits = $derived(searchJump(items, query));
  const scripts = $derived(summary.documents.filter((d) => d.kind === "script"));

  onMount(async () => {
    const lists = await Promise.all(scripts.map((d) => api.scenes(d.id).catch(() => [] as Scene[])));
    scenes = Object.fromEntries(scripts.map((d, i) => [d.id, lists[i]]));
    // Anything that can't be read (no access, nothing there yet) is just left out.
    const get = <T,>(p: Promise<T>) => p.catch(() => undefined);
    const [cast, crew, locations, shots, equipment, overheads, comments] = await Promise.all([
      get(api.castList()), get(api.crew()), get(api.locations()), get(api.shotList()), get(api.equipment()), get(api.overheads()), get(api.comments()),
    ]);
    records = { cast, crew, locations, shots, equipment, overheads, comments };
  });

  // Words in the script, looked up a moment after typing stops.
  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const q = query.trim();
    clearTimeout(timer);
    if (q.length < 3) {
      lines = [];
      return;
    }
    timer = setTimeout(async () => {
      const found = await Promise.all(scripts.map((d) => api.searchScript(d.id, q).catch(() => [] as TextHit[])));
      if (query.trim() !== q) return;
      lines = scripts.flatMap((d, i) => lineTargets(summary, d.id, found[i], scenes[d.id]));
    }, 180);
  });

  $effect(() => {
    void query;
    active = 0;
  });

  function onkey(e: KeyboardEvent) {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const n = hits.length;
      if (n) active = (active + (e.key === "ArrowDown" ? 1 : n - 1)) % n;
      document.getElementById(`jump-${active}`)?.scrollIntoView({ block: "nearest" });
    } else if (e.key === "Enter" && hits[active]) {
      e.preventDefault();
      onjump(hits[active]);
    }
  }
</script>

<Modal title="Find" icon={Search} {onclose} wide>
  <input
    class="field"
    type="search"
    placeholder="Search pages, scenes, people, gear, comments, or script lines…"
    aria-label="Search the production"
    aria-controls="jump-list"
    aria-activedescendant={hits[active] ? `jump-${active}` : undefined}
    bind:value={query}
    onkeydown={onkey}
  />
  {#if hits.length}
    <ul id="jump-list" role="listbox" aria-label="Matches">
      {#each hits as item, i (item.kind + item.label + i)}
        <li id="jump-{i}" role="option" aria-selected={i === active}>
          <button class:active={i === active} onclick={() => onjump(item)} onmousemove={() => (active = i)} tabindex="-1">
            {#if item.section}<SectionIcon page={item.section} />{:else}<span class="home" aria-hidden="true"><House size={17} /></span>{/if}
            <span class="label">{item.label}</span>
            <span class="muted small kind">{item.kind}</span>
          </button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="muted">Nothing matches “{query}”.</p>
  {/if}
  <p class="muted small keys"><kbd>↑</kbd> <kbd>↓</kbd> to choose, <kbd>Enter</kbd> to open, <kbd>Ctrl</kbd><kbd>Enter</kbd> beside</p>
</Modal>

<style>
  ul { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: minmax(0, 1fr); gap: 2px; max-height: 50vh; overflow: auto; }
  button {
    width: 100%; display: flex; align-items: center; gap: 0.65rem; text-align: left;
    padding: 0.4rem 0.5rem; border: 0; border-radius: 8px; background: none; color: inherit; font: inherit; cursor: var(--cur-pointer, pointer);
  }
  button.active { background: color-mix(in srgb, var(--accent) 12%, transparent); }
  .label { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .home {
    width: 30px; height: 30px; border-radius: 9px; display: grid; place-items: center; flex: none;
    background: color-mix(in srgb, var(--accent) 14%, transparent); color: var(--accent);
  }
  .keys { margin: 0; }
  .kind { flex: none; max-width: 45%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  kbd { font: inherit; font-size: 0.8em; padding: 0 0.3em; border: 1px solid var(--border); border-radius: 4px; }
</style>
