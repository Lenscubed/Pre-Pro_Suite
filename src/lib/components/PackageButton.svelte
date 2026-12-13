<script lang="ts">
  // Save a package: every PDF for the whole production, or for one shoot
  // day, as separate PDFs in one zip or joined into one PDF. When working
  // together, it can send the call sheets to the crew instead: each send is
  // a numbered version ("Call sheet, Day 3, version 2"), kept apart from
  // script revisions.
  import { Package, Send } from "@lucide/svelte";
  import { thread } from "$lib/comments.svelte";
  import { presence } from "$lib/remote.svelte";
  import { api, errorText, inDesktopApp, savePackage } from "$lib/api";
  import { prefs } from "$lib/prefs.svelte";
  import { saveStatus } from "$lib/saveStatus.svelte";
  import { dayLabel, shortDate } from "$lib/strips";
  import type { BoardDay } from "$lib/types";
  import Modal from "./Modal.svelte";
  import { onMount, untrack } from "svelte";
  import Select from "./Select.svelte";
  import { proState } from "$lib/proState.svelte";
  import { proOn } from "$lib/pro";
  import { pageName } from "$lib/words";
  import { readableAccent, sectionCard, SECTION_ICONS } from "$lib/sections";

  let { label = false, bare = false, ondone, day = "", sending = false }: {
    label?: boolean;
    /** No button: opens right away (from a page's Save PDF menu), calls ondone when closed. */
    bare?: boolean;
    ondone?: () => void;
    /** Start with this shoot day picked. */
    day?: string;
    /** Start on "Send to the crew" (from the call sheet's Send button). */
    sending?: boolean;
  } = $props();
  /** Sending reaches the crew through sync, so it's only offered when working together. */
  let mode = $state<"pdf" | "send">(untrack(() => (sending ? "send" : "pdf")));
  const canSend = $derived(thread.shared);
  let open = $state(false);
  function close() {
    open = false;
    ondone?.();
  }
  onMount(() => {
    if (bare) void show();
  });
  let days = $state<BoardDay[]>([]);
  let pick = $state(untrack(() => day));
  let combined = $state(false);
  let busy = $state(false);
  let status = $state("");
  let error = $state("");

  /** The papers that go in, in the package's order, each in its page's color. */
  const papers = $derived.by(() => {
    const pro = proState.pro;
    const hidden = pro?.hidden ?? [];
    const whole = !pick;
    const list: { key: string; label: string }[] = [
      { key: "call_sheets", label: whole ? "Call sheets and sides, every day" : "Call sheet and sides" },
      ...(proOn(pro, "union_paperwork") ? [{ key: "exhibit_g", label: pageName("exhibit_g") }] : []),
      ...(whole ? [{ key: "script", label: "Script" }] : []),
      { key: "stripboard", label: pageName("stripboard") },
      { key: "shot_list", label: pageName("shot_list") },
      { key: "storyboards", label: pageName("storyboards") },
      { key: "overheads", label: pageName("overheads") },
      { key: "breakdown", label: pageName("breakdown") },
      { key: "departments", label: pageName("departments") },
      { key: "equipment", label: pageName("equipment") },
      { key: "people", label: proOn(pro, "location_packets") ? "Contact sheet and location packets" : "Contact sheet" },
      ...(whole && proOn(pro, "day_out_of_days") ? [{ key: "day_out_of_days", label: pageName("day_out_of_days") }] : []),
    ];
    return list
      .filter((x) => !hidden.includes(x.key))
      .map((x) => ({ ...x, color: readableAccent(sectionCard(x.key)?.accent ?? "#6e56cf", prefs.theme), Icon: SECTION_ICONS[x.key] }));
  });

  async function show() {
    open = true;
    status = error = "";
    try {
      days = (await api.board()).days;
    } catch {
      days = [];
    }
  }

  /** Sends each picked day's call sheet that changed (or was never sent) as its next version. */
  async function send() {
    busy = true;
    error = "";
    status = "Sending…";
    try {
      const targets = pick ? days.filter((d) => d.id === pick) : days;
      const sent: string[] = [];
      let same = 0;
      for (const d of targets) {
        const before = await api.callSheetPublishing(d.id);
        if (before.versions.length && !before.changed) {
          same++;
          continue;
        }
        const after = await api.publishCallSheet(d.id, presence.me || prefs.myName);
        sent.push(`Call sheet, ${dayLabel(d)}, version ${after.versions[0]?.version ?? 1}`);
      }
      const already = same ? ` ${same === 1 ? "One was" : `${same} were`} already up to date.` : "";
      status = sent.length === 1 ? `Sent ${sent[0]}.${already}` : sent.length ? `Sent ${sent.length} call sheets.${already}` : targets.length ? "Already sent: nothing changed since." : "No shoot days yet.";
      // Sent: close, and say so beside Saved in the top bar.
      if (sent.length) {
        saveStatus.stepped = { text: sent.length === 1 ? `Sent ${sent[0]}.` : `Sent ${sent.length} call sheets.`, redo: false, at: Date.now() };
        close();
      }
    } catch (e) {
      status = "";
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  async function save() {
    busy = true;
    error = "";
    status = "Saving package…";
    try {
      const d = days.find((x) => x.id === pick);
      const r = await savePackage(d ? `Package - ${dayLabel(d)}` : "Production package", d?.id ?? null, prefs.paper, d?.date ?? "", combined);
      status = r ? `Saved ${r.count} ${combined ? "papers" : "PDFs"} in ${r.path.split(/[\\/]/).pop()}` : "";
    } catch (e) {
      status = "";
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

{#if !bare}
<button class="btn" class:icon-only={!label} onclick={show} aria-label={label ? undefined : "Save everything"} title="Every paper at once: one zip of PDFs or one combined PDF">
  <Package size={label ? 16 : 17} aria-hidden="true" />{#if label} Save everything{/if}
</button>
{/if}

{#if open}
  <Modal title="Save Everything" icon={Package} brand onclose={close}>
    {#if canSend}
      <div class="mode" role="radiogroup" aria-label="What to do">
        <button role="radio" aria-checked={mode === "pdf"} class:on={mode === "pdf"} onclick={() => { mode = "pdf"; status = ""; }}><Package size={15} aria-hidden="true" /> Save as PDFs</button>
        <button role="radio" aria-checked={mode === "send"} class:on={mode === "send"} onclick={() => { mode = "send"; status = ""; }}><Send size={15} aria-hidden="true" /> Send to the crew</button>
      </div>
    {/if}
    {#if mode === "send" && canSend}
      <p class="small muted">Sends the call sheets to everyone's app and phone link. Each send is a numbered version, like "Call sheet, Day 3, version 2". If you change a call sheet later, send it again to make the next version. Everything else is already shared as you work.</p>
    {:else}
      <p class="small muted">Every paper as PDFs, ready to send or print.</p>
    {/if}
    <Select label={mode === "send" && canSend ? "Which call sheets" : "What to include"} value={pick} onchange={(v) => (pick = v)}
      options={[{ value: "", label: "The whole production" }, ...days.map((d) => ({ value: d.id, label: `${dayLabel(d)}${shortDate(d.date) ? ` · ${shortDate(d.date)}` : ""}` }))]} />
    {#if mode === "send" && canSend}
    <div class="acts">
      {#if status}<span class="small" role="status">{status}</span>{/if}
      <button class="btn primary" disabled={busy || !days.length} onclick={send}><Send size={15} aria-hidden="true" /> {busy ? "Sending…" : pick ? "Send call sheet" : "Send call sheets"}</button>
    </div>
    {:else}
    <ul class="papers" aria-label="What goes in">
      {#each papers as x (x.key)}
        <li style:--c={x.color}><span class="dot" aria-hidden="true">{#if x.Icon}<x.Icon size={14} />{/if}</span>{x.label}</li>
      {/each}
    </ul>
    <p class="small muted">Papers with nothing in them yet are left out.</p>
    <div class="as" role="radiogroup" aria-label="Save as">
      <label class:on={!combined}><input type="radio" name="pkg-as" checked={!combined} onchange={() => (combined = false)} /> <span><b>Separate PDFs in a zip</b><br /><span class="small muted">Easy to send each person just their papers.</span></span></label>
      <label class:on={combined}><input type="radio" name="pkg-as" checked={combined} onchange={() => (combined = true)} /> <span><b>One combined PDF</b><br /><span class="small muted">One file to print, with a bookmark for each paper.</span></span></label>
    </div>
    <div class="acts">
      {#if status}<span class="small" role="status">{status}</span>{/if}
      <button class="btn primary" disabled={busy || !inDesktopApp} title={inDesktopApp ? "" : "Needs the desktop app"} onclick={save}>{busy ? "Saving…" : combined ? "Save PDF" : "Save zip"}</button>
    </div>
    {/if}
    {#if error}<p class="small error" role="alert">{error}</p>{/if}
  </Modal>
{/if}

<style>
  .mode { display: grid; grid-template-columns: 1fr 1fr; gap: 0.3rem; padding: 0.25rem; margin-bottom: 0.6rem; border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--surface-2); }
  .mode button { display: inline-flex; align-items: center; justify-content: center; gap: 0.4rem; padding: 0.45rem 0.6rem; border: 0; border-radius: calc(var(--radius-sm) - 2px); background: transparent; color: var(--ink-2); font: inherit; font-weight: 600; cursor: var(--cur-pointer, pointer); }
  .mode button.on { background: var(--surface); color: var(--ink); box-shadow: 0 0 0 1px var(--border); }
  .as { display: grid; gap: 0.4rem; margin: 0.6rem 0; }
  .as label { display: flex; gap: 0.55rem; align-items: start; padding: 0.55rem 0.7rem; border: 1px solid var(--border); border-radius: var(--radius-sm); cursor: var(--cur-pointer, pointer); }
  .as label.on { border-color: var(--accent); }
  .as input { margin-top: 0.2rem; }
  .acts { display: flex; justify-content: flex-end; align-items: center; gap: 0.6rem; }
  .error { color: var(--danger); }
  .papers { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(12rem, 1fr)); gap: 0.3rem 0.8rem; }
  .papers li { display: flex; align-items: center; gap: 0.5rem; font-size: 0.88rem; min-width: 0; }
  .dot {
    flex: none; width: 1.5rem; height: 1.5rem; border-radius: 7px; display: grid; place-items: center;
    background: color-mix(in srgb, var(--c) 15%, transparent); color: var(--c);
  }
</style>
