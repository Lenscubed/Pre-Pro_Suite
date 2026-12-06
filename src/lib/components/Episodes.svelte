<script lang="ts">
  // TV episodes (pro tool): give each script an episode number. Scenes then
  // show it ("101/12") and the stripboard can mix episodes (cross-boarding).
  import { onMount, untrack } from "svelte";
  import { api, errorText } from "$lib/api";
  import { remote } from "$lib/remote.svelte";
  import type { DocumentMeta, Episode } from "$lib/types";

  let { scripts, onopen }: { scripts: DocumentMeta[]; onopen: (d: DocumentMeta) => void } = $props();

  let episodes = $state<Episode[]>([]);
  let error = $state("");

  async function load() {
    try {
      episodes = await api.episodes();
    } catch (e) {
      error = errorText(e);
    }
  }
  onMount(load);
  $effect(() => {
    void scripts.length;
    if (remote.settled) untrack(load);
  });

  async function save(ep: Episode, value: string) {
    if (value.trim() === ep.number) return;
    error = "";
    try {
      episodes = await api.setEpisode(ep.script, value);
    } catch (e) {
      error = errorText(e);
      await load();
    }
  }
</script>

<p class="small muted explain">
  Give each script its episode number. Scene numbers then show the episode, like <b>101/12</b>, and the stripboard can
  mix scenes from several episodes (called cross-boarding).
</p>
<ul class="episodes">
  {#each episodes as ep (ep.script)}
    {@const doc = scripts.find((d) => d.id === ep.script)}
    <li>
      <input
        class="field num"
        value={ep.number}
        placeholder="Ep #"
        aria-label="Episode number for {ep.title}"
        onchange={(e) => save(ep, e.currentTarget.value)}
      />
      {#if doc}<button class="btn small doc" onclick={() => onopen(doc)}>{ep.title}</button>{:else}<span>{ep.title}</span>{/if}
    </li>
  {/each}
</ul>
{#if error}<p class="error small" role="alert">{error}</p>{/if}

<style>
  .explain { margin: 0.1rem 0 0.4rem; }
  .episodes { list-style: none; margin: 0 0 0.4rem; padding: 0; display: grid; gap: 0.3rem; }
  .episodes li { display: flex; gap: 0.4rem; align-items: center; }
  .num { width: 4.5rem; padding: 0.25rem 0.4rem; font-weight: 700; }
  .btn { padding: 0.3rem 0.8rem; font-size: 0.85rem; }
</style>
