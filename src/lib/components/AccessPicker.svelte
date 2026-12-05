<script lang="ts">
  // Who may change what. Nothing ticked means they can look but not change.
  import type { Access } from "$lib/types";

  let { value, onchange, compact = false, label = "Access" }: {
    value: Access;
    onchange: (a: Access) => void;
    compact?: boolean;
    label?: string;
  } = $props();

  const PARTS: Array<{ key: keyof Access; label: string; hint: string }> = [
    { key: "script", label: "Script", hint: "The screenplay text" },
    { key: "breakdown", label: "Breakdown and lists", hint: "Elements, cast, crew, locations, shot lists, equipment" },
    { key: "schedule", label: "Schedule and call sheets", hint: "The stripboard and every call sheet" },
    { key: "producer", label: "Producer", hint: "Everything, plus inviting people and changing their access" },
  ];

  function set(key: keyof Access, on: boolean) {
    const next = { ...value, [key]: on };
    if (key === "producer" && on) Object.assign(next, { script: true, breakdown: true, schedule: true });
    onchange(next);
  }

  const viewOnly = $derived(!value.producer && !value.script && !value.breakdown && !value.schedule);
</script>

<fieldset class="access" class:compact aria-label={label}>
  {#each PARTS as p (p.key)}
    <label title={p.hint}>
      <input type="checkbox" checked={value[p.key]} disabled={p.key !== "producer" && value.producer}
        onchange={(e) => set(p.key, (e.currentTarget as HTMLInputElement).checked)} />
      {p.label}
    </label>
  {/each}
  {#if viewOnly}<span class="small muted">View only</span>{/if}
</fieldset>

<style>
  .access { border: 0; padding: 0; margin: 0; display: flex; flex-wrap: wrap; gap: 0.3rem 0.9rem; align-items: center; }
  .access label { display: flex; gap: 0.35rem; align-items: center; font-weight: 500; font-size: 0.92rem; }
  .compact label { font-size: 0.82rem; }
</style>
