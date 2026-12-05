<script lang="ts">
  import type { PaperworkCard } from "$lib/paperwork";
  import { withAlpha } from "$lib/color";

  let { card }: { card: PaperworkCard } = $props();
</script>

<article class="card paper" style:--accent={card.accent} style:--tint={withAlpha(card.accent, 0.12)}>
  <div class="blob" aria-hidden="true">{card.title.slice(0, 1)}</div>
  <h3>{card.title}</h3>
  <p class="muted small">{card.explains}</p>
  <span class="badge">Arrives in phase {card.phase}</span>
</article>

<style>
  .paper {
    padding: 1.1rem; display: grid; gap: 0.45rem; align-content: start;
    border-top: 4px solid var(--accent);
    transition: transform 0.15s ease, box-shadow 0.15s ease;
  }
  .paper:hover { transform: translateY(-2px); box-shadow: var(--shadow-lift); }
  .blob {
    width: 38px; height: 38px; border-radius: 12px; display: grid; place-items: center;
    background: var(--tint); color: var(--accent); font-weight: 800; font-size: 1.1rem;
  }
  h3 { font-size: 1.02rem; }
  .badge {
    justify-self: start; font-size: 0.75rem; font-weight: 700; color: var(--accent);
    background: var(--tint); border-radius: 999px; padding: 0.15rem 0.6rem; margin-top: 0.2rem;
  }
</style>
