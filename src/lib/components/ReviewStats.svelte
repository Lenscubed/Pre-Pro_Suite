<script lang="ts">
  // How suggestions fare in review, per category: accepted, accepted as
  // another category, or rejected, for the word list and the model apart.
  // The counts stay in the production; "Copy" puts them on the clipboard
  // for anyone who wants to share them.
  import { BarChart3, Copy, Sparkles } from "@lucide/svelte";
  import { onMount } from "svelte";
  import { api, errorText } from "$lib/api";
  import type { CategoryStyle, ReviewStat } from "$lib/types";
  import Modal from "./Modal.svelte";

  let { palette, onclose }: { palette: CategoryStyle[]; onclose: () => void } = $props();

  let stats = $state<ReviewStat[]>([]);
  let error = $state("");
  let copied = $state(false);
  onMount(async () => {
    try {
      stats = await api.reviewStats();
    } catch (e) {
      error = errorText(e);
    }
  });

  const label = (id: string) => palette.find((c) => c.id === id)?.label ?? id;
  const total = (s: ReviewStat) => s.accepted + s.changed + s.rejected;
  const rows = $derived(
    [...new Set(stats.map((s) => s.category))]
      .map((c) => ({ c, words: stats.find((s) => s.category === c && s.source === "words"), model: stats.find((s) => s.category === c && s.source === "model") }))
      .sort((a, b) => (b.words ? total(b.words) : 0) + (b.model ? total(b.model) : 0) - ((a.words ? total(a.words) : 0) + (a.model ? total(a.model) : 0))),
  );
  const pct = (n: number, of: number) => (of ? Math.round((n / of) * 100) : 0);

  async function copy() {
    const line = (s?: ReviewStat) => (s ? `${s.accepted} accepted, ${s.changed} moved, ${s.rejected} rejected` : "none");
    const text = rows.map((r) => `${label(r.c)}: word list ${line(r.words)}; model ${line(r.model)}`).join("\n");
    await navigator.clipboard.writeText(text).catch(() => {});
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }
</script>

{#snippet bar(s: ReviewStat | undefined, model: boolean)}
  {#if s && total(s)}
    {@const n = total(s)}
    <div class="cell">
      <span class="small">{model ? "Model" : "Word list"}{#if model}<Sparkles size={11} aria-hidden="true" />{/if} · {pct(s.accepted + s.changed, n)}% kept of {n}</span>
      <div class="meter" role="img" aria-label="{s.accepted} accepted, {s.changed} moved to another category, {s.rejected} rejected">
        {#if s.accepted}<span class="a" style:flex={s.accepted} title="{s.accepted} accepted"></span>{/if}
        {#if s.changed}<span class="m" style:flex={s.changed} title="{s.changed} accepted as another category"></span>{/if}
        {#if s.rejected}<span class="r" style:flex={s.rejected} title="{s.rejected} rejected"></span>{/if}
      </div>
    </div>
  {:else}
    <div class="cell"><span class="small muted">{model ? "Model" : "Word list"}: none yet</span></div>
  {/if}
{/snippet}

<Modal title="Suggestion Stats" icon={BarChart3} {onclose} wide>
  <p class="small muted">What happened to suggestions when people reviewed them in this production. It shows which kinds of suggestions work well and which need a better word list.</p>
  <div class="legend small">
    <span><i class="a"></i> Accepted</span><span><i class="m"></i> Accepted as another category</span><span><i class="r"></i> Rejected</span>
  </div>
  {#if !rows.length && !error}
    <p class="muted">Nothing reviewed yet. Accept or reject suggestions in the script and the counts show up here.</p>
  {/if}
  <table>
    <tbody>
      {#each rows as r (r.c)}
        <tr>
          <th scope="row">{label(r.c)}</th>
          <td>{@render bar(r.words, false)}</td>
          <td>{@render bar(r.model, true)}</td>
        </tr>
      {/each}
    </tbody>
  </table>
  {#if rows.length}
    <button class="btn small" onclick={copy}><Copy size={14} aria-hidden="true" /> {copied ? "Copied" : "Copy as text"}</button>
  {/if}
  {#if error}<p class="error small" role="alert">{error}</p>{/if}
</Modal>

<style>
  .legend { display: flex; gap: 1rem; flex-wrap: wrap; margin: 0.6rem 0; color: var(--ink-2, var(--muted)); }
  .legend span { display: inline-flex; align-items: center; gap: 0.35rem; }
  .legend i { width: 0.8rem; height: 0.8rem; border-radius: 3px; display: inline-block; }
  table { width: 100%; border-collapse: collapse; margin-bottom: 0.8rem; }
  th { text-align: left; font-size: 0.88rem; padding: 0.45rem 0.6rem 0.45rem 0; white-space: nowrap; width: 1%; }
  td { padding: 0.45rem 0.4rem; width: 49%; vertical-align: top; }
  tr + tr :is(th, td) { border-top: 1px solid var(--border); }
  .cell { display: grid; gap: 0.25rem; }
  .cell .small { display: inline-flex; align-items: center; gap: 0.25rem; }
  .meter { display: flex; gap: 2px; height: 0.7rem; border-radius: 4px; overflow: hidden; background: var(--surface-2); }
  .a { background: var(--good, #30a46c); }
  .m { background: #e2a336; }
  .r { background: color-mix(in srgb, var(--ink) 30%, var(--surface)); }
  .btn { display: inline-flex; align-items: center; gap: 0.35rem; justify-self: start; width: fit-content; }
  .error { color: var(--danger); }
</style>
