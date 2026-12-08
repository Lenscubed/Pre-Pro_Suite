<script lang="ts">
  // A five-step tour of Production Home, offered the first time the sample
  // production opens (and from Settings any time). Each step outlines one
  // part of the page and says what it's for in a sentence.
  import { Compass } from "@lucide/svelte";
  import { onMount } from "svelte";

  let { onclose }: { onclose: () => void } = $props();

  const STEPS = [
    { at: "stages", title: "Three Steps", text: "Your production goes in order: prepare the script, plan the shoot, then the shoot days. Start at the top." },
    { at: "script", title: "Start With the Script", text: "Import a script (or open the sample one). The app spots props, cast, and more for you to accept or reject." },
    { at: "next", title: "What's Next", text: "This list ticks itself off as you go, so you always know the next thing to do." },
    { at: "find", title: "Find Anything", text: "Find opens any page, scene, person, or shot. Ctrl+K works from everywhere." },
    { at: "settings", title: "Settings", text: "Production type, colors, which papers show, extra tools for bigger shoots, and text size all live here." },
  ];
  let i = $state(0);
  let box = $state<DOMRect | null>(null);
  const step = $derived(STEPS[i]);

  function place() {
    const el = document.querySelector<HTMLElement>(`[data-tour="${step.at}"]`);
    if (!el) return (box = null);
    el.scrollIntoView({ block: "nearest", behavior: "smooth" });
    box = el.getBoundingClientRect();
  }
  $effect(() => {
    void step;
    place();
    const t = setTimeout(place, 350);
    return () => clearTimeout(t);
  });
  onMount(() => {
    addEventListener("resize", place);
    addEventListener("scroll", place, true);
    return () => {
      removeEventListener("resize", place);
      removeEventListener("scroll", place, true);
    };
  });
  function key(e: KeyboardEvent) {
    if (e.key === "Escape") onclose();
    else if (e.key === "ArrowRight" && i < STEPS.length - 1) i++;
    else if (e.key === "ArrowLeft" && i > 0) i--;
  }
</script>

<svelte:window onkeydown={key} />

{#if box}
  <div class="spot" style:left="{box.left - 6}px" style:top="{box.top - 6}px" style:width="{box.width + 12}px" style:height="{box.height + 12}px"></div>
{/if}
<div class="tour card" role="dialog" aria-label="Tour, step {i + 1} of {STEPS.length}">
  <p class="eyebrow small"><Compass size={14} aria-hidden="true" /> Tour · {i + 1} of {STEPS.length}</p>
  <h3>{step.title}</h3>
  <p class="small">{step.text}</p>
  <div class="acts">
    <button class="btn ghost small" onclick={onclose}>{i === STEPS.length - 1 ? "Close" : "Skip"}</button>
    <span class="grow"></span>
    {#if i > 0}<button class="btn small" onclick={() => i--}>Back</button>{/if}
    {#if i < STEPS.length - 1}
      <button class="btn primary small" onclick={() => i++}>Next</button>
    {:else}
      <button class="btn primary small" onclick={onclose}>Done</button>
    {/if}
  </div>
</div>

<style>
  .spot {
    position: fixed; z-index: 40; pointer-events: none; border-radius: calc(var(--radius) + 6px); border: 2px solid var(--accent);
    box-shadow: 0 0 0 9999px color-mix(in srgb, var(--bg, #000) 55%, transparent); transition: all 0.25s ease;
  }
  .tour {
    position: fixed; z-index: 41; right: 1.2rem; bottom: 1.2rem; width: min(22rem, calc(100vw - 2.4rem)); padding: 1rem 1.1rem;
    display: grid; gap: 0.45rem; box-shadow: var(--shadow-lift);
  }
  .eyebrow { display: inline-flex; align-items: center; gap: 0.3rem; color: var(--accent); font-weight: 700; margin: 0; }
  h3 { margin: 0; font-size: 1.05rem; }
  p { margin: 0; }
  .acts { display: flex; gap: 0.4rem; align-items: center; margin-top: 0.3rem; }
  .grow { flex: 1; }
</style>
