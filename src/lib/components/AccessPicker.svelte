<script lang="ts">
  // Who may change what, as four toggle tiles. Nothing on means they can
  // look but not change.
  import { CalendarDays, ClipboardList, Crown, Eye, FileText, Lock } from "@lucide/svelte";
  import type { Access } from "$lib/types";

  let { value, onchange, compact = false, label = "Access" }: {
    value: Access;
    onchange: (a: Access) => void;
    compact?: boolean;
    label?: string;
  } = $props();

  const PARTS: Array<{ key: keyof Access; label: string; hint: string; icon: typeof FileText }> = [
    { key: "script", label: "Script", hint: "The screenplay", icon: FileText },
    { key: "breakdown", label: "Breakdown", hint: "Elements, cast, crew, shots, gear", icon: ClipboardList },
    { key: "schedule", label: "Schedule", hint: "Stripboard and call sheets", icon: CalendarDays },
    { key: "producer", label: "Producer", hint: "Everything, plus inviting people", icon: Crown },
  ];

  function set(key: keyof Access, on: boolean) {
    const next = { ...value, [key]: on };
    if (key === "producer" && on) Object.assign(next, { script: true, breakdown: true, schedule: true });
    onchange(next);
  }

  const viewOnly = $derived(!value.producer && !value.script && !value.breakdown && !value.schedule);
</script>

<div class="access" class:compact role="group" aria-label={label}>
  {#each PARTS as p (p.key)}
    {@const locked = p.key !== "producer" && value.producer}
    <button type="button" class="tile" class:on={value[p.key]} aria-pressed={value[p.key]} disabled={locked}
      title={locked ? "Producers can change everything" : p.hint} onclick={() => set(p.key, !value[p.key])}>
      <p.icon size={18} aria-hidden="true" />
      <span class="text"><strong>{p.label}</strong><span class="small muted">{p.hint}</span></span>
      {#if locked}<Lock size={13} class="lock" aria-hidden="true" />{/if}
    </button>
  {/each}
</div>
{#if value.producer}<p class="small muted view"><Crown size={14} aria-hidden="true" /> Producers can change everything, so the other parts stay on. Turn off Producer to pick parts.</p>{/if}
{#if viewOnly}<p class="small muted view"><Eye size={14} aria-hidden="true" /> View only: they can look at everything but change nothing.</p>{/if}

<style>
  .access { display: grid; grid-template-columns: 1fr 1fr; gap: 0.4rem; }
  .tile {
    all: unset; box-sizing: border-box; cursor: var(--cur-pointer, pointer); display: flex; gap: 0.55rem; align-items: flex-start;
    padding: 0.55rem 0.65rem; border: 1px solid var(--border); border-radius: var(--radius-sm); color: var(--ink-2);
  }
  .tile:focus-visible { box-shadow: var(--focus); }
  .tile.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 9%, transparent); color: var(--accent); }
  .tile.on strong { color: var(--ink); }
  .tile:disabled { cursor: var(--cur-default, default); opacity: 0.75; }
  .text { display: grid; gap: 0.05rem; flex: 1; }
  .tile :global(.lock) { flex: none; margin-top: 0.15rem; }
  .text strong { font-size: 0.9rem; }
  .compact .text .small { font-size: 0.75rem; }
  .view { display: flex; align-items: center; gap: 0.35rem; margin: 0.4rem 0 0; }
</style>
