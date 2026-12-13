<script lang="ts">
  // Faces of the people on this page right now, in each page's top bar
  // (working together only). The page is found from the pane it sits in,
  // so it needs no props; `place` names it outright where that's simpler.
  import { presence } from "$lib/remote.svelte";
  import { personColor } from "$lib/personColor";
  import Avatar from "./Avatar.svelte";

  let { place = "" }: { place?: string } = $props();
  let el = $state<HTMLElement>();
  let found = $state("");
  $effect(() => {
    const link = el?.closest<HTMLElement>("[data-pin-link]")?.dataset.pinLink;
    try {
      found = link ? ((JSON.parse(link) as { kind?: string }).kind ?? "") : "";
    } catch {
      found = "";
    }
  });
  const here = $derived.by(() => {
    const p = place || found;
    if (!p) return [];
    const seen = new Set<string>();
    return presence.people.filter((x) => x.place === p && x.name !== presence.me && !seen.has(x.name) && !!seen.add(x.name));
  });
</script>

<span class="here" bind:this={el} hidden={!here.length} title={here.length ? `${here.map((p) => p.name).join(", ")} ${here.length === 1 ? "is" : "are"} here now` : ""}>
  {#each here.slice(0, 5) as p (p.name)}
    <span class="face" style:--c={personColor(p.name)}><Avatar name={p.name} size={24} /></span>
  {/each}
  {#if here.length > 5}<span class="more small">+{here.length - 5}</span>{/if}
</span>

<style>
  .here { display: inline-flex; align-items: center; padding-left: 0.3rem; }
  .here[hidden] { display: none; }
  .face { display: inline-flex; border-radius: 50%; box-shadow: 0 0 0 2px var(--surface), 0 0 0 3.5px var(--c); margin-left: -0.3rem; }
  .face:first-child { margin-left: 0; }
  .more { margin-left: 0.3rem; color: var(--ink-2); font-weight: 700; }
</style>
