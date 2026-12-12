<script lang="ts">
  import "../app.css";
  import "../looks.css";
  import "../looks-paper.css";
  import { prefs } from "$lib/prefs.svelte";
  import { applyZoom } from "$lib/zoom";

  let { children } = $props();

  $effect(() => {
    // Re-run whenever a preference changes.
    void prefs.theme;
    void prefs.look;
    void prefs.patterns;
    void prefs.paper;
    void prefs.autoUpdate;
    prefs.apply();
  });
  $effect(() => applyZoom(prefs.zoom));

  // Ctrl and plus, minus, or 0 change the size, like a web browser.
  function onkey(e: KeyboardEvent) {
    if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
    const dir = e.key === "+" || e.key === "=" ? 1 : e.key === "-" ? -1 : e.key === "0" ? 0 : null;
    if (dir === null) return;
    e.preventDefault();
    prefs.stepZoom(dir);
    prefs.apply();
  }
</script>

<svelte:window onkeydown={onkey} />

{@render children()}
