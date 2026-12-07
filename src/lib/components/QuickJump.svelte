<script lang="ts">
  // Ctrl+K (Cmd+K on a Mac): type a few letters to jump to any page,
  // department list, or scene.
  import { Search, House } from "@lucide/svelte";
  import { onMount } from "svelte";
  import Modal from "./Modal.svelte";
  import SectionIcon from "./SectionIcon.svelte";
  import { api } from "$lib/api";
  import { jumpTargets, searchJump, type JumpItem } from "$lib/jump";
  import type { ProjectSummary, Scene } from "$lib/types";

  let { summary, onjump, onclose }: {
    summary: ProjectSummary;
    onjump: (item: JumpItem) => void;
    onclose: () => void;
  } = $props();

  let query = $state("");
  let active = $state(0);
  let scenes = $state<Record<string, Scene[]>>({});
  const items = $derived(jumpTargets(summary, scenes));
  const hits = $derived(searchJump(items, query));

  onMount(async () => {
    const scripts = summary.documents.filter((d) => d.kind === "script");
    const lists = await Promise.all(scripts.map((d) => api.scenes(d.id).catch(() => [] as Scene[])));
    scenes = Object.fromEntries(scripts.map((d, i) => [d.id, lists[i]]));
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

<Modal title="Jump To" icon={Search} {onclose}>
  <input
    class="field"
    type="search"
    placeholder="Page, department, or scene…"
    aria-label="Search pages, departments, and scenes"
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
            <span class="muted small">{item.kind}</span>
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
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 2px; max-height: 50vh; overflow: auto; }
  button {
    width: 100%; display: flex; align-items: center; gap: 0.65rem; text-align: left;
    padding: 0.4rem 0.5rem; border: 0; border-radius: 8px; background: none; color: inherit; font: inherit; cursor: pointer;
  }
  button.active { background: color-mix(in srgb, var(--accent) 12%, transparent); }
  .label { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .home {
    width: 30px; height: 30px; border-radius: 9px; display: grid; place-items: center; flex: none;
    background: color-mix(in srgb, var(--accent) 14%, transparent); color: var(--accent);
  }
  .keys { margin: 0; }
  kbd { font: inherit; font-size: 0.8em; padding: 0 0.3em; border: 1px solid var(--border); border-radius: 4px; }
</style>
