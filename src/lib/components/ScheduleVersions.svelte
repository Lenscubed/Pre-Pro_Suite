<script lang="ts">
  // Schedule versions (pro tool): saved copies of the schedule, like a rain
  // plan, that people compare with the live one and switch to. Switching
  // swaps them, so the schedule you leave is kept in the list.
  import { remote } from "$lib/remote.svelte";
  import { api, errorText } from "$lib/api";
  import { proOn } from "$lib/pro";
  import { proState } from "$lib/proState.svelte";
  import { shortDate } from "$lib/strips";
  import type { Board, ScheduleCompare, ScheduleVersions } from "$lib/types";

  let { version = null, onboard }: {
    /** Anything that changes when the schedule does, to reload. */
    version?: unknown;
    /** Called with the new board after switching versions. */
    onboard: (b: Board) => void;
  } = $props();

  const on = $derived(proOn(proState.pro, "schedule_versions"));
  let data = $state<ScheduleVersions | null>(null);
  let open = $state(false);
  let error = $state("");
  let newName = $state("");
  let compare = $state<ScheduleCompare | null>(null);
  let comparing = $state<string | null>(null);
  let confirmDelete = $state<string | null>(null);

  $effect(() => {
    void version;
    void remote.settled;
    if (!on) return;
    api.scheduleVersions().then((d) => (data = d), (e) => (error = errorText(e)));
  });

  async function act<T>(p: Promise<T>, then: (v: T) => void) {
    try {
      then(await p);
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  function save() {
    void act(api.saveScheduleVersion(newName), (d) => {
      data = d;
      newName = "";
    });
  }

  function use(id: string) {
    compare = null;
    comparing = null;
    void act(api.switchScheduleVersion(id), (b) => {
      onboard(b);
      open = false;
    });
  }

  // Clicking anywhere else (or Escape) closes the menu.
  let toggle = $state<HTMLElement>();
  let panel = $state<HTMLElement>();
  function outside(e: PointerEvent) {
    const t = e.target as Node;
    if (open && !toggle?.contains(t) && !panel?.contains(t)) open = false;
  }
  function onkey(e: KeyboardEvent) {
    if (open && e.key === "Escape") open = false;
  }

  function toggleCompare(id: string) {
    if (comparing === id) {
      comparing = null;
      compare = null;
      return;
    }
    comparing = id;
    void act(api.compareScheduleVersion(id), (c) => (compare = c));
  }

  function remove(id: string) {
    if (confirmDelete !== id) {
      confirmDelete = id;
      return;
    }
    confirmDelete = null;
    if (comparing === id) {
      comparing = null;
      compare = null;
    }
    void act(api.deleteScheduleVersion(id), (d) => (data = d));
  }

  function rename(id: string | null, name: string, old: string) {
    if (name.trim() === old) return;
    void act(api.renameScheduleVersion(id, name), (d) => (data = d));
  }

  const dayText = (n: number | null) => (n === null ? "not scheduled" : `Day ${n}`);
  const savedText = (iso: string) => new Date(iso).toLocaleString(undefined, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
</script>

<svelte:window onpointerdown={outside} onkeydown={onkey} />

{#if on && data}
  <span class="anchor">
  <button bind:this={toggle} class="btn ghost vbtn" aria-expanded={open} onclick={() => (open = !open)} title="Other versions of the schedule, like a rain plan">
    Version: <b>{data.current}</b> ▾
  </button>
  {#if open}
  <section bind:this={panel} class="versions card" aria-label="Schedule versions">
    <p class="small muted">
      Keep other schedules here, like a rain plan. Switching saves the one you leave, so nothing is lost.
    </p>
    <div class="row live">
      <label class="name">
        <span class="small muted">You're editing</span>
        <input class="field" value={data.current} aria-label="Name of the schedule you're editing" onchange={(e) => rename(null, e.currentTarget.value, data!.current)} />
      </label>
      <form class="save" onsubmit={(e) => { e.preventDefault(); save(); }}>
        <input class="field" placeholder="Rain plan" bind:value={newName} aria-label="Name for the copy" />
        <button class="btn" disabled={!newName.trim()}>Save a copy</button>
      </form>
    </div>

    {#if data.versions.length}
      <ul>
        {#each data.versions as v (v.id)}
          <li>
            <div class="row">
              <input class="field vname" value={v.name} aria-label="Version name" onchange={(e) => rename(v.id, e.currentTarget.value, v.name)} />
              <span class="small muted">{v.days} {v.days === 1 ? "day" : "days"} · {v.scenes} {v.scenes === 1 ? "scene" : "scenes"} · saved {savedText(v.saved)}</span>
              <span class="spacer"></span>
              <button class="btn ghost small" aria-expanded={comparing === v.id} onclick={() => toggleCompare(v.id)}>{comparing === v.id ? "Hide" : "Compare"}</button>
              <button class="btn small" onclick={() => use(v.id)}>Switch to this</button>
              <button class="btn ghost small danger" onclick={() => remove(v.id)} onblur={() => confirmDelete === v.id && (confirmDelete = null)}>{confirmDelete === v.id ? "Really delete?" : "Delete"}</button>
            </div>
            {#if comparing === v.id && compare}
              <div class="compare" aria-label="Comparison">
                <table>
                  <thead><tr><th></th><th>{compare.current}</th><th>{compare.other}</th></tr></thead>
                  <tbody>
                    <tr><th>Shoot days</th><td>{compare.current_days}</td><td>{compare.other_days}</td></tr>
                    <tr><th>Last day</th><td>{compare.current_end ? shortDate(compare.current_end) : "no date"}</td><td>{compare.other_end ? shortDate(compare.other_end) : "no date"}</td></tr>
                  </tbody>
                </table>
                {#if compare.changes.length}
                  <h4>{compare.changes.length} {compare.changes.length === 1 ? "scene is" : "scenes are"} on a different day</h4>
                  <table>
                    <thead><tr><th>Scene</th><th>{compare.current}</th><th>{compare.other}</th></tr></thead>
                    <tbody>
                      {#each compare.changes as c (c.sid)}
                        <tr><td><b>{c.number}</b> {c.heading}</td><td>{dayText(c.current_day)}</td><td>{dayText(c.other_day)}</td></tr>
                      {/each}
                    </tbody>
                  </table>
                {:else}
                  <p class="small muted">Every scene is on the same day in both.</p>
                {/if}
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    {:else}
      <p class="small muted">No saved versions yet. Save a copy, then change either one.</p>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </section>
  {/if}
  </span>
{/if}

<style>
  /* The panel floats below the bar, so opening it doesn't push the bar around. */
  .anchor { position: relative; display: inline-flex; }
  .vbtn[aria-expanded="true"] { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 14%, var(--surface)); }
  .versions {
    position: absolute; top: calc(100% + 0.5rem); right: 0; z-index: 40;
    width: min(44rem, calc(100vw - 2rem)); max-height: calc(var(--pane-h, 100vh) - 8rem); overflow: auto;
    padding: 0.75rem 0.9rem; display: grid; gap: 0.6rem; box-shadow: var(--shadow-lg, var(--shadow));
    text-align: left; font-weight: normal;
  }
  .row { display: flex; align-items: center; gap: 0.6rem; flex-wrap: wrap; }
  .live { justify-content: space-between; }
  .name { display: flex; align-items: center; gap: 0.5rem; }
  .save { display: flex; gap: 0.4rem; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.5rem; }
  li { border-top: 1px solid var(--border); padding-top: 0.5rem; }
  .vname { max-width: 14rem; font-weight: 600; }
  .spacer { flex: 1; }
  .danger { color: var(--danger); }
  .compare { margin-top: 0.5rem; display: grid; gap: 0.4rem; }
  table { border-collapse: collapse; font-size: 0.9rem; width: auto; }
  th, td { text-align: left; padding: 0.2rem 0.8rem 0.2rem 0; }
  thead th { font-weight: 600; opacity: 0.7; }
  h4 { margin: 0.3rem 0 0; font-size: 0.95rem; }
</style>
