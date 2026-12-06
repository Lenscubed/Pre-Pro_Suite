<script lang="ts">
  // Asks once, inside a lookup pop-up, before the app goes online for
  // addresses, hospitals, or weather. Lookups stay off until turned on here.
  import { Globe } from "@lucide/svelte";
  import { prefs } from "$lib/prefs.svelte";
</script>

{#if !prefs.onlineLookups}
  <div class="consent">
    <Globe size={18} aria-hidden={true} />
    <div>
      <p><b>Look this up online?</b> The app sends the address or map position to OpenStreetMap, and for weather to the US National Weather Service. Nothing else about your production leaves this computer.</p>
      <button class="btn primary small" onclick={() => { prefs.onlineLookups = true; prefs.apply(); }}>Turn on online lookups</button>
    </div>
  </div>
{/if}

<style>
  .consent { display: flex; gap: 0.6rem; align-items: flex-start; background: var(--surface-2); border-radius: 8px; padding: 0.7rem 0.8rem; margin-bottom: 0.8rem; }
  .consent p { margin: 0 0 0.5rem; font-size: 0.88rem; }
</style>
