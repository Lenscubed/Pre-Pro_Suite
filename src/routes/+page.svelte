<script lang="ts">
  import Home from "$lib/components/Home.svelte";
  import Welcome from "$lib/components/Welcome.svelte";
  import type { ProjectSummary } from "$lib/types";

  let summary = $state<ProjectSummary | null>(null);
</script>

{#if summary}
  <Home {summary} onclose={() => (summary = null)} />
{:else}
  <Welcome onopen={(s) => (summary = s)} />
{/if}
