<script lang="ts">
  // About Pre-Pro Suite: version, license, privacy in one line, and the
  // open source licenses of everything it's built on (their licenses ask
  // that these travel with the app).
  import { Info } from "@lucide/svelte";
  import { updates } from "$lib/updates.svelte";
  import Modal from "./Modal.svelte";

  let { ondone }: { ondone: () => void } = $props();

  const SOURCE = "github.com/Lenscubed/Pre-Pro_Suite";
  let licenses = $state<string | null>(null);
  let failed = $state(false);
  let copied = $state(false);

  async function showLicenses() {
    try {
      const r = await fetch("/third-party-licenses.txt");
      if (!r.ok) throw new Error(String(r.status));
      licenses = await r.text();
    } catch {
      failed = true;
    }
  }

  async function copySource() {
    try {
      await navigator.clipboard.writeText(`https://${SOURCE}`);
      copied = true;
      setTimeout(() => (copied = false), 2000);
    } catch {
      /* The address is on screen to type instead. */
    }
  }
</script>

<Modal title="About Pre-Pro Suite" icon={Info} wide={licenses !== null} onclose={ondone}>
  <p>
    {#if updates.version}<b>Version {updates.version}.</b>{/if}
    Free and open source under the Apache License 2.0. Free to use on any production, including paid ones.
  </p>
  <p class="small muted">No accounts, and nothing about you or your productions is sent to the people who make the app.</p>
  <p class="small muted">The app comes as is, with no warranty. Check safety and labor details yourself before you rely on them, such as the nearest hospital, hour limits, and weather.</p>
  <div class="row">
    <span class="small">Source code: <code>{SOURCE}</code></span>
    <button class="btn ghost small" onclick={copySource}>{copied ? "Copied" : "Copy link"}</button>
  </div>
  {#if licenses === null}
    <button class="btn" onclick={showLicenses}>Open source licenses</button>
    {#if failed}<p class="small muted">The license list isn't in this build. It's on the source code page.</p>{/if}
  {:else}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (so the list scrolls from the keyboard) -->
    <pre class="licenses" tabindex="0" aria-label="Open source licenses">{licenses}</pre>
  {/if}
  <div class="actions"><button class="btn primary" onclick={ondone}>Done</button></div>
</Modal>

<style>
  .row { display: flex; align-items: center; gap: 0.6rem; flex-wrap: wrap; margin: 0.4rem 0 0.9rem; }
  code { font-size: 0.85em; }
  .licenses {
    max-height: 50vh; overflow: auto; white-space: pre-wrap; font-size: 0.75rem; line-height: 1.4;
    border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 0.75rem; margin: 0;
  }
  .actions { display: flex; justify-content: flex-end; margin-top: 1rem; }
</style>
