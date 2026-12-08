<script lang="ts">
  // The second name after a page name, small, with a hover that explains the
  // film term: "Shooting Schedule  Stripboard". With "Use film terms" on,
  // pages go by the film term alone.
  import { FILM_TERMS, otherName } from "$lib/words";
  import { prefs } from "$lib/prefs.svelte";
  let { page }: { page: string } = $props();
  const t = $derived(FILM_TERMS[page]);
</script>

{#if t && !prefs.filmTerms}<abbr class="term" title={t.explains}>{otherName(page)}</abbr>{/if}

<style>
  .term {
    font-size: 0.72em; font-weight: 500; color: var(--ink-3); text-decoration: none; margin-left: 0.35em; white-space: nowrap;
    border-bottom: 1px dotted currentColor; cursor: var(--cur-help, help);
  }
</style>
