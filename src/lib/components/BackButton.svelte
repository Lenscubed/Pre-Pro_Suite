<script lang="ts">
  // The top bar's way back: to Home (with the app's icon) or to the page
  // that linked here.
  import { back } from "$lib/nav.svelte";

  let { onback, label }: { onback: () => void; label?: string } = $props();
  const to = $derived(label ?? back.label);
</script>

<button class="btn ghost back" onclick={onback}>
  {#if to === "Home"}<img src="/app-logo.svg" alt="" width="20" height="20" />{:else}←{/if}
  {to}
</button>

<style>
  .back img { display: block; }
</style>
