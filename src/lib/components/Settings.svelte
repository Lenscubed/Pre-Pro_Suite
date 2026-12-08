<script lang="ts">
  // One place for every setting: this production's kind, look, details,
  // paperwork, advanced tools, and versions, then this computer's display.
  // Each row opens its own pop-up beside the list; closing that comes back here.
  import {
    Accessibility, BookOpen, Building2, ChevronRight, Clapperboard, Compass, EyeOff, History, Moon, Palette, Printer, Settings as Gear, SlidersHorizontal, Sparkles, Sun,
  } from "@lucide/svelte";
  import type { ProjectSummary } from "$lib/types";
  import { PRODUCTION_TYPES } from "$lib/productionTypes";
  import { prefs, type Look } from "$lib/prefs.svelte";

  const LOOKS: { value: Look; label: string }[] = [
    { value: "classic", label: "Classic" }, { value: "studio", label: "Slate" },
    { value: "studio-graphite", label: "Graphite" }, { value: "studio-fog", label: "Fog" }, { value: "studio-ink", label: "Ink" },
  ];
  import Modal from "./Modal.svelte";

  export type SettingsRow = "type" | "look" | "details" | "paperwork" | "advanced" | "versions" | "accessibility" | "tour";

  let { summary, producer, onpick, onclose }: {
    summary: ProjectSummary;
    /** Only producers choose which paperwork the production uses. */
    producer: boolean;
    onpick: (row: SettingsRow) => void;
    onclose: () => void;
  } = $props();

  const kind = $derived(PRODUCTION_TYPES.find((t) => t.kind === summary.pro.kind)?.title ?? "Not set");
  const hidden = $derived(summary.pro.hidden?.length ?? 0);
  const tools = $derived(summary.pro.enabled ? summary.pro.features.length : 0);

  const production = $derived([
    { row: "type" as const, icon: Clapperboard, title: "Production type", value: kind },
    { row: "look" as const, icon: Palette, title: "Icon, color, and wallpaper", value: "" },
    { row: "details" as const, icon: Building2, title: "Company and office", value: "" },
    ...(producer ? [{ row: "paperwork" as const, icon: EyeOff, title: "Paperwork shown", value: hidden ? `${hidden} hidden` : "All" }] : []),
    { row: "advanced" as const, icon: SlidersHorizontal, title: "Advanced production tools", value: tools ? `${tools} on` : "Off" },
    { row: "versions" as const, icon: History, title: "Saved versions", value: "" },
  ]);
</script>

<Modal title="Settings" icon={Gear} list {onclose}>
  <h3 class="group">This production</h3>
  <ul class="rows">
    {#each production as r (r.row)}
      {@const I = r.icon}
      <li>
        <button class="row" onclick={() => onpick(r.row)}>
          <I size={18} aria-hidden="true" />
          <span class="title">{r.title}</span>
          {#if r.value}<span class="value small muted">{r.value}</span>{/if}
          <ChevronRight size={16} aria-hidden="true" />
        </button>
      </li>
    {/each}
  </ul>
  <h3 class="group">This computer</h3>
  <ul class="rows">
    <li>
      <button class="row" onclick={() => onpick("tour")}>
        <Compass size={18} aria-hidden="true" />
        <span class="title">Take the tour</span>
        <ChevronRight size={16} aria-hidden="true" />
      </button>
    </li>
    <li>
      <button class="row" onclick={() => onpick("accessibility")}>
        <Accessibility size={18} aria-hidden="true" />
        <span class="title">Text size, colors, and pointer</span>
        <ChevronRight size={16} aria-hidden="true" />
      </button>
    </li>
    <li>
      <div class="row static">
        <Printer size={18} aria-hidden="true" />
        <span class="title">Paper size</span>
        <div class="seg" role="radiogroup" aria-label="Paper size">
          <button role="radio" aria-checked={prefs.paper === "us-letter"} class:on={prefs.paper === "us-letter"} onclick={() => { prefs.paper = "us-letter"; prefs.apply(); }}>US Letter</button>
          <button role="radio" aria-checked={prefs.paper === "a4"} class:on={prefs.paper === "a4"} onclick={() => { prefs.paper = "a4"; prefs.apply(); }}>A4</button>
        </div>
      </div>
    </li>
    <li>
      <label class="row static">
        <BookOpen size={18} aria-hidden="true" />
        <span class="title">Use film terms <span class="small muted">Stripboard, Breakdown Sheets, and so on, first</span></span>
        <input type="checkbox" class="switch" bind:checked={prefs.filmTerms} onchange={() => prefs.apply()} />
      </label>
    </li>
    <li>
      <div class="row static">
        {#if prefs.theme === "dark"}<Moon size={18} aria-hidden="true" />{:else}<Sun size={18} aria-hidden="true" />{/if}
        <span class="title">Theme</span>
        <div class="seg" role="radiogroup" aria-label="Theme">
          <button role="radio" aria-checked={prefs.theme !== "dark"} class:on={prefs.theme !== "dark"} onclick={() => prefs.theme === "dark" && prefs.toggleTheme()}>Light</button>
          <button role="radio" aria-checked={prefs.theme === "dark"} class:on={prefs.theme === "dark"} onclick={() => prefs.theme !== "dark" && prefs.toggleTheme()}>Dark</button>
        </div>
      </div>
    </li>
    <li>
      <div class="row static">
        <Sparkles size={18} aria-hidden="true" />
        <span class="title">Look</span>
        <div class="seg" role="radiogroup" aria-label="Look">
          {#each LOOKS as l (l.value)}
            <button role="radio" aria-checked={prefs.look === l.value} class:on={prefs.look === l.value} onclick={() => { prefs.look = l.value; prefs.apply(); }}>{l.label}</button>
          {/each}
        </div>
      </div>
    </li>
  </ul>
</Modal>

<style>
  .group { font-size: 0.75rem; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); margin: 0.2rem 0 0.35rem; }
  .group + .rows { margin-bottom: 1rem; }
  .rows { list-style: none; margin: 0; padding: 0; border: 1px solid var(--border); border-radius: var(--radius-sm); overflow: hidden; }
  .rows li + li { border-top: 1px solid var(--border); }
  .row {
    display: flex; align-items: center; gap: 0.7rem; width: 100%; padding: 0.65rem 0.8rem; border: 0; background: none;
    color: var(--ink); font: inherit; text-align: left; cursor: var(--cur-pointer, pointer);
  }
  .row.static { cursor: var(--cur-default, default); }
  button.row:hover, button.row:focus-visible { background: color-mix(in srgb, var(--accent) 8%, transparent); outline: none; }
  .row :global(svg:first-child) { color: var(--muted); flex: none; }
  .title { flex: 1; display: grid; }
  .value { white-space: nowrap; }
  .seg { display: flex; border: 1px solid var(--border); border-radius: 999px; padding: 2px; }
  .seg button { border: 0; background: none; color: var(--muted); font: inherit; font-size: 0.85rem; padding: 0.2rem 0.75rem; border-radius: 999px; cursor: var(--cur-pointer, pointer); }
  .seg button.on { background: var(--accent); color: var(--accent-ink, #fff); }
</style>
