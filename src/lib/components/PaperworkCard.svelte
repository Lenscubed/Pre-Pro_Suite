<script lang="ts">
  import type { PaperworkCard } from "$lib/paperwork";
  import { withAlpha } from "$lib/color";

  import type { Snippet } from "svelte";

  import { presence } from "$lib/remote.svelte";
  import { SECTION_ICONS as ICONS } from "$lib/sections";
  import { FileText } from "@lucide/svelte";

  let { card, onopen, children, place, tour }: { card: PaperworkCard; onopen?: () => void; children?: Snippet; place?: string; tour?: string } = $props();
  const Icon = $derived(ICONS[card.key] ?? FileText);
  const here = $derived(place ? presence.people.filter((p) => p.place === place && p.name !== presence.me) : []);
  import { pageName } from "$lib/words";
</script>

<article class="card paper" data-card={card.key} class:clickable={!children && card.ready && !!onopen} data-tour={tour} style:--accent={card.accent} style:--tint={withAlpha(card.accent, 0.12)}>
  <div class="blob" aria-hidden="true"><Icon size={20} /></div>
  <div class="head">
    <h3>{pageName(card.key)}</h3>
  </div>
  {#if here.length}
    <p class="here small" title="Working in this now">
      {#each here.slice(0, 4) as p, i (i)}<span class="avatar" aria-hidden="true">{p.name.slice(0, 1).toUpperCase()}</span>{/each}
      {here.map((p) => p.name).join(", ")} {here.length === 1 ? "is" : "are"} in here
    </p>
  {/if}
  <p class="muted small">{card.explains}</p>
  {#if children}
    {@render children()}
  {:else if card.ready && onopen}
    <button class="btn open" onclick={onopen}>Open</button>
  {/if}
</article>

<style>
  .head { display: flex; align-items: center; gap: 0.5rem; }
  .head :global(.info) { margin-left: 0; }
  .paper {
    padding: 1.1rem; display: grid; gap: 0.45rem; align-content: start;
    border-top: 4px solid var(--accent);
    transition: box-shadow 0.15s ease;
  }
  /* No lift on hover: moving the card slid its buttons out from under the pointer. */
  .paper:hover { box-shadow: var(--shadow-lift); }
  .blob {
    width: 38px; height: 38px; border-radius: 12px; display: grid; place-items: center;
    background: var(--tint); color: var(--accent); font-weight: 800; font-size: 1.1rem;
  }
  h3 { font-size: 1.02rem; }
  /* The film term sits on its own small line under the name. */
  h3 :global(.term) { display: block; margin: 0.1rem 0 0; font-size: 0.72rem; width: fit-content; }
  .here { display: flex; align-items: center; gap: 0.25rem; margin: 0; color: var(--accent); font-weight: 600; }
  .avatar { width: 1.3rem; height: 1.3rem; border-radius: 50%; background: var(--accent); color: #fff; display: grid; place-items: center; font-size: 0.7rem; font-weight: 700; }
  /* The whole card opens the page: the Open button stretches over it. */
  .paper { position: relative; }
  .clickable { cursor: var(--cur-pointer, pointer); }
  .clickable .open::after { content: ""; position: absolute; inset: 0; border-radius: inherit; }
  /* The whole card is the button, so the Open button stays put (it bounced
     with every move of the pointer over the card). */
  .clickable .open, .clickable .open:hover, .clickable .open:active { transform: none; box-shadow: none; }
  .paper :global(.term) { position: relative; z-index: 1; }
  .open { justify-self: start; margin-top: 0.2rem; padding: 0.3rem 0.9rem; border-color: var(--accent); color: var(--accent); }
</style>
