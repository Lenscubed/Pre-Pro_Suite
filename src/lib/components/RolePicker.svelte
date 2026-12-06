<script lang="ts">
  import Select from "./Select.svelte";
  // Picks a crew role from the built-in list, grouped by department, or
  // lets people type any other job title.
  import { untrack } from "svelte";
  import { ROLE_GROUPS, findRole } from "$lib/roles";

  let { value, onchange, label = "Crew role", compact = false }: {
    value: string;
    onchange: (role: string) => void;
    label?: string;
    compact?: boolean;
  } = $props();

  const OTHER = "\u0000other";
  // "Other" stays open while someone types a title that isn't on the list.
  let typing = $state(false);
  const known = $derived(!!findRole(value));
  const other = $derived(typing || (!!value.trim() && !known));
  // Svelte keeps the first value; later typing is ours.
  let text = $state(untrack(() => (findRole(value) ? "" : value)));

  function pick(v: string) {
    if (v === OTHER) {
      typing = true;
      text = known ? "" : value;
      if (known) onchange("");
    } else {
      typing = false;
      onchange(v);
    }
  }

  function commit() {
    const t = text.trim();
    if (t !== value) onchange(t);
  }
</script>

<span class="role" class:compact>
  <Select {label} placeholder="Choose a role…" value={other ? OTHER : known ? (findRole(value)?.role ?? "") : ""} onchange={pick}
    options={[...ROLE_GROUPS.flatMap((g) => g.roles.map((r) => ({ value: r.role, label: r.role, group: g.department, title: r.explains }))), { value: OTHER, label: "Other role…" }]} />
  {#if other}
    <input class="field" aria-label="{label}, typed" placeholder="Job title, e.g. Drone pilot"
      value={text}
      oninput={(e) => (text = (e.currentTarget as HTMLInputElement).value)}
      onblur={commit}
      onkeydown={(e) => { if (e.key === "Enter") { e.preventDefault(); commit(); } }} />
  {/if}
</span>

<style>
  .role { display: inline-flex; gap: 0.4rem; flex-wrap: wrap; align-items: center; }
  .role .field { min-width: 0; flex: 1 1 10rem; }
  .compact .field { font-size: 0.85rem; padding-block: 0.2rem; }
</style>
