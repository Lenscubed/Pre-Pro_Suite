<script lang="ts">
  // Send out call sheets. Sending freezes a numbered copy of the day's call
  // sheet; crew phones show only sent copies, and when the production is
  // shared, the sync server records who opened each one.
  import { remote, presence } from "$lib/remote.svelte";
  import { api, errorText } from "$lib/api";
  import { prefs } from "$lib/prefs.svelte";
  import { thread } from "$lib/comments.svelte";
  import type { CallSheet, Publishing } from "$lib/types";
  import PdfButton from "./PdfButton.svelte";

  let { sheet, readOnly = false }: { sheet: CallSheet; readOnly?: boolean } = $props();

  // Sending reaches the crew through sync, so it only shows when working together.
  // Working alone, call sheets go out as PDFs (Save PDF in the top bar).
  const on = $derived(thread.shared);
  let info = $state<Publishing | null>(null);
  let error = $state("");
  let busy = $state(false);
  let showOpened = $state(false);

  $effect(() => {
    void remote.settled;
    const day = sheet.day;
    void sheet; // recheck "changed since" after every edit
    if (!on) return;
    api.callSheetPublishing(day).then((p) => (info = p), (e) => (error = errorText(e)));
  });

  const latest = $derived(info?.versions[0] ?? null);
  const people = $derived(latest ? latest.opened.length + (info?.not_opened.length ?? 0) : 0);

  async function publish() {
    busy = true;
    try {
      info = await api.publishCallSheet(sheet.day, presence.me || prefs.myName);
      error = "";
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  const when = (iso: string) => new Date(iso).toLocaleString(undefined, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
</script>

{#if on && info}
  <section class="publish card" class:stale={info.changed} aria-label="Publishing">
    <div class="row">
      <div class="status">
        {#if !latest}
          <strong>Not sent out yet.</strong>
          <span class="small muted">Sending freezes a copy as version 1. Crew phones show only sent copies.</span>
        {:else}
          <strong>Version {latest.version} sent {when(latest.published_at)}{latest.by ? ` by ${latest.by}` : ""}.</strong>
          {#if info.changed}
            <span class="small">You've changed this call sheet since then. Crew still see version {latest.version} until you send it again.</span>
          {:else}
            <span class="small muted">Crew see this version.</span>
          {/if}
        {/if}
      </div>
      {#if latest}
        <button class="btn ghost small" aria-expanded={showOpened} onclick={() => (showOpened = !showOpened)}>
          Opened by {latest.opened.length} of {people}
        </button>
        <PdfButton quiet date={sheet.date} what={`version ${latest.version}`} name={`Call sheet - ${sheet.second_unit ? "2nd unit day" : "Day"} ${sheet.day_number} - version ${latest.version}`} title="Save the sent copy as a PDF"
          write={(path, paper) => api.exportPublishedCallSheetPdf(sheet.day, latest!.version, path, paper)} />
      {/if}
      {#if !readOnly && (!latest || info.changed)}
        <button class="btn primary" disabled={busy} onclick={publish}>{latest ? `Send out version ${latest.version + 1}` : "Send out"}</button>
      {/if}
    </div>
    {#if latest && showOpened}
      <div class="opened">
        {#if latest.opened.length}
          <div>
            <h4>Opened</h4>
            <ul>{#each latest.opened as o (o.name)}<li>{o.name} <span class="small muted">{when(o.at)}</span></li>{/each}</ul>
          </div>
        {/if}
        {#if info.not_opened.length}
          <div>
            <h4>Not opened yet</h4>
            <ul>{#each info.not_opened as n (n)}<li>{n}</li>{/each}</ul>
          </div>
        {/if}
        <p class="small muted note">Opens are counted when people use their own phone link from your sync server. Names must match the cast and crew lists.</p>
      </div>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </section>
{/if}

<style>
  .publish { padding: 0.75rem 0.9rem; border-left: 4px solid var(--good); display: grid; gap: 0.5rem; }
  .publish.stale { border-left-color: #f5a524; }
  .row { display: flex; align-items: center; gap: 0.6rem; flex-wrap: wrap; }
  .status { flex: 1; display: grid; gap: 0.15rem; min-width: 16rem; }
  .opened { display: flex; gap: 2rem; flex-wrap: wrap; }
  .opened ul { margin: 0.2rem 0 0; padding-left: 1.1rem; }
  h4 { margin: 0; font-size: 0.9rem; }
  .note { flex-basis: 100%; margin: 0; }
</style>
