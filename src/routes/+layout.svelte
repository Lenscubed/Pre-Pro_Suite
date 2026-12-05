<script lang="ts">
  import "../app.css";
  import { prefs } from "$lib/prefs.svelte";

  let { children } = $props();

  $effect(() => {
    // Re-run whenever a preference changes.
    void prefs.theme;
    void prefs.patterns;
    void prefs.paper;
    prefs.apply();
  });
</script>

{@render children()}
