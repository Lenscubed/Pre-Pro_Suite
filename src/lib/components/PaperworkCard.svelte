<script lang="ts">
  import type { PaperworkCard } from "$lib/paperwork";
  import { withAlpha } from "$lib/color";

  import type { Snippet } from "svelte";

  import { presence } from "$lib/remote.svelte";
  import {
    CalendarDays, ClipboardCheck, ClipboardList, Clapperboard, FileText, LayoutList, ListChecks, Megaphone,
    PanelsTopLeft, Users, Wrench,
  } from "@lucide/svelte";

  const ICONS = {
    script: FileText, breakdown: ClipboardList, departments: ListChecks, stripboard: LayoutList,
    shot_list: Clapperboard, equipment: Wrench, call_sheets: Megaphone, people: Users,
    day_out_of_days: CalendarDays, daily_report: ClipboardCheck, storyboards: PanelsTopLeft,
  } as Record<string, typeof FileText>;

  let { card, onopen, children, place }: { card: PaperworkCard; onopen?: () => void; children?: Snippet; place?: string } = $props();
  const Icon = $derived(ICONS[card.key] ?? FileText);
  const here = $derived(place ? presence.people.filter((p) => p.place === place && p.name !== presence.me) : []);
</script>

<article class="card paper" style:--accent={card.accent} style:--tint={withAlpha(card.accent, 0.12)}>
  <div class="blob" aria-hidden="true"><Icon size={20} /></div>
  <h3>{card.title}</h3>
  {#if here.length}
    <p class="here small" title="Working in this now">
      {#each here.slice(0, 4) as p, i (i)}<span class="avatar" aria-hidden="true">{p.name.slice(0, 1).toUpperCase()}</span>{/each}
      {here.map((p) => p.name).join(", ")} {here.length === 1 ? "is" : "are"} in here
    </p>
  {/if}
  <p class="muted small">{card.explains}</p>
  {#if children}
    {@render children()}
  {:else if card.ready && onopen}
    <button class="btn open" onclick={onopen}>Open</button>
  {/if}
</article>

<style>
  .paper {
    padding: 1.1rem; display: grid; gap: 0.45rem; align-content: start;
    border-top: 4px solid var(--accent);
    transition: transform 0.15s ease, box-shadow 0.15s ease;
  }
  .paper:hover { transform: translateY(-2px); box-shadow: var(--shadow-lift); }
  .blob {
    width: 38px; height: 38px; border-radius: 12px; display: grid; place-items: center;
    background: var(--tint); color: var(--accent); font-weight: 800; font-size: 1.1rem;
  }
  h3 { font-size: 1.02rem; }
  .here { display: flex; align-items: center; gap: 0.25rem; margin: 0; color: var(--accent); font-weight: 600; }
  .avatar { width: 1.3rem; height: 1.3rem; border-radius: 50%; background: var(--accent); color: #fff; display: grid; place-items: center; font-size: 0.7rem; font-weight: 700; }
  .open { justify-self: start; margin-top: 0.2rem; padding: 0.3rem 0.9rem; border-color: var(--accent); color: var(--accent); }
</style>
