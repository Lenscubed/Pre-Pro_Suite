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

<!-- The Paper look's hand-drawn wobble for icons (looks-paper.css). -->
<svg class="filters" aria-hidden="true" width="0" height="0">
  <filter id="pp-rough" x="-15%" y="-15%" width="130%" height="130%">
    <feTurbulence type="fractalNoise" baseFrequency="0.07" numOctaves="2" seed="7" result="n" />
    <feDisplacementMap in="SourceGraphic" in2="n" scale="3.4" xChannelSelector="R" yChannelSelector="G" />
  </filter>
</svg>

{@render children()}

<style>
  .filters { position: absolute; width: 0; height: 0; overflow: hidden; }
</style>
