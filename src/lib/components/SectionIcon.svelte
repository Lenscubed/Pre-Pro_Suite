<script lang="ts">
  import { SECTION_ICONS, sectionCard } from "$lib/sections";
  import { withAlpha } from "$lib/color";

  /** The page's name, as Production Home's card key (or `department`). */
  let { page }: { page: string } = $props();
  const card = $derived(sectionCard(page));
  const Icon = $derived(card ? SECTION_ICONS[card.key] : undefined);
</script>

{#if card && Icon}
  <span class="section-icon" style:--c={card.accent} style:--t={withAlpha(card.accent, 0.14)} aria-hidden="true"><Icon size={17} /></span>
{/if}

<style>
  .section-icon {
    width: 30px; height: 30px; border-radius: 9px; display: grid; place-items: center; flex: none;
    background: var(--t); color: var(--c);
  }
</style>
