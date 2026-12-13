<script lang="ts">
  // Send out call sheets. Sending freezes a numbered copy of the day's call
  // sheet; crew phones show only sent copies, and when the production is
  // shared, the sync server records who opened each one.
  import { remote } from "$lib/remote.svelte";
  import { api, errorText } from "$lib/api";
  import { thread } from "$lib/comments.svelte";
  import type { CallSheet, Publishing } from "$lib/types";
  import PdfButton from "./PdfButton.svelte";
  import PackageButton from "./PackageButton.svelte";
  import { dayLabel } from "$lib/strips";

  let { sheet, readOnly = false }: { sheet: CallSheet; readOnly?: boolean } = $props();

  // Sending reaches the crew through sync, so it only shows when working together.
  // Working alone, call sheets go out as PDFs (Save PDF in the top bar).
  const on = $derived(thread.shared);
  let info = $state<Publishing | null>(null);
  let error = $state("");
  let showOpened = $state(false);
  /** Sending lives in Save everything; this opens it on this day. */
  let sendOpen = $state(false);
  const paper = $derived(`Call sheet, ${dayLabel({ second_unit: sheet.second_unit, number: sheet.day_number })}`);

  $effect(() => {
    void remote.settled;
    const day = sheet.day;
    void sheet; // recheck "changed since" after every edit
    if (!on) return;
    api.callSheetPublishing(day).then((p) => (info = p), (e) => (error = errorText(e)));
  });

  const latest = $derived(info?.versions[0] ?? null);
  const people = $derived(latest ? latest.opened.length + (info?.not_opened.length ?? 0) : 0);

  function sent() {
    sendOpen = false;
    api.callSheetPublishing(sheet.day).then((p) => (info = p), (e) => (error = errorText(e)));
  }

  const when = (iso: string) => new Date(iso).toLocaleString(undefined, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
</script>

{#if sendOpen}<PackageButton bare day={sheet.day} sending ondone={sent} />{/if}

{#if on && info}
  <section class="publish card" class:stale={info.changed} aria-label="Publishing">
    <div class="row">
      <div class="status">
        {#if !latest}
          <strong>Not sent to the crew yet.</strong>
          <span class="small muted">Sending freezes a copy as version 1. Crew phones show only sent copies.</span>
        {:else}
          <strong>{paper}, version {latest.version} sent {when(latest.published_at)}{latest.by ? ` by ${latest.by}` : ""}.</strong>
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
        <button class="btn primary" onclick={() => (sendOpen = true)} title="Opens Save everything, ready to send">{latest ? `Send version ${latest.version + 1}` : "Send to the crew"}</button>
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
