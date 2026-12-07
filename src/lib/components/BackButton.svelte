<script lang="ts">
  // The top bar's way back: to Home (with the app's icon) or to the page
  // that linked here.
  import { getContext } from "svelte";
  import { ArrowLeft } from "@lucide/svelte";
  import { back } from "$lib/nav.svelte";

  let { onback, label }: { onback: () => void; label?: string } = $props();
  // Each pane of the two-pane view has its own way back.
  const pane = getContext<{ label: string } | undefined>("back");
  const to = $derived(label ?? pane?.label ?? back.label);
</script>

<button class="btn ghost back" onclick={onback} aria-label="Back to {to}">
  <ArrowLeft size={16} aria-hidden="true" />
  {#if to === "Home"}<img src="/app-logo.svg" alt="" width="20" height="20" />{/if}
  {to}
</button>

<style>
  .back { display: inline-flex; align-items: center; gap: 0.35rem; white-space: nowrap; }
  .back img { display: block; }
</style>
