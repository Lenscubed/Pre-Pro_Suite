<script lang="ts">
  import { back } from "$lib/nav.svelte";
  import SectionIcon from "./SectionIcon.svelte";
  // A department list: every accepted element of one category with the
  // scenes it appears in. Updates itself as tags are accepted in the script.
  import { remote } from "$lib/remote.svelte";
  import { api, errorText } from "$lib/api";
  import type { CategoryStyle, DepartmentItem } from "$lib/types";
  import Mark from "./Mark.svelte";
  import PdfButton from "./PdfButton.svelte";

  let { palette, category = "props", onback }: { palette: CategoryStyle[]; category?: string; onback: () => void } = $props();

  let selected = $state("");
  let items = $state<DepartmentItem[]>([]);
  let error = $state("");

  $effect(() => {
    if (!selected) selected = category;
  });

  $effect(() => {
    if (!selected) return;
    void remote.settled; // reload after changes from another computer
    api
      .department(selected)
      .then((d) => (items = d))
      .catch((e) => (error = errorText(e)));
  });

  const cat = $derived(palette.find((c) => c.id === selected));
  const position = $derived(palette.findIndex((c) => c.id === selected));
</script>

<div class="dept">
  <header class="bar no-print">
    <button class="btn ghost" onclick={onback}>← {back.label}</button>
    <SectionIcon page="department" />
    <h2>Department lists</h2>
    <PdfButton
      name={`${cat?.label ?? "Department"} list`}
      write={(path, paper) => api.exportDepartmentPdf(selected, path, paper)}
    />
  </header>
  <nav class="tabs no-print" aria-label="Departments">
    {#each palette as c}
      <button class:on={c.id === selected} style:--c={c.color} onclick={() => (selected = c.id)}>{c.label}</button>
    {/each}
  </nav>
  {#if error}<p class="error">{error}</p>{/if}

  <article class="card list">
    <h1 style:color={cat ? `color-mix(in srgb, ${cat.color} 70%, var(--ink))` : undefined}>{cat?.label ?? selected}</h1>
    {#if items.length === 0}
      <p class="muted">Nothing here yet. Accept {cat?.label.toLowerCase() ?? "tags"} in the script, or add them by hand in the catalog on Home.</p>
    {:else}
      <table>
        <thead><tr><th>Item</th><th>Notes</th><th>Scenes</th><th title="One total for all its scenes, in eighths of a page: 1 3/8 is one and three-eighths pages">Total pages</th></tr></thead>
        <tbody>
          {#each items as it (it.element.id)}
            <tr>
              <td>{#if cat}<Mark category={cat} {position} text={it.element.name} />{/if}</td>
              <td class="muted">{it.element.notes}</td>
              <td>{it.scenes.length ? it.scenes.join(", ") : "—"}</td>
              <td class="num">{it.eighths ? `${Math.floor(it.eighths / 8) || ""} ${it.eighths % 8 ? `${it.eighths % 8}/8` : ""}`.trim() : "—"}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </article>
</div>

<style>
  .tabs { display: flex; flex-wrap: wrap; gap: 0.35rem; padding: 1rem 1.2rem 0; max-width: 64rem; margin: 0 auto; }
  .tabs button {
    border: 1.5px solid var(--c); background: transparent; color: var(--ink); border-radius: 999px;
    padding: 0.2rem 0.7rem; font-weight: 600; font-size: 0.82rem; cursor: pointer;
  }
  .tabs button.on { background: color-mix(in srgb, var(--c) 22%, transparent); }
  .list { max-width: 64rem; margin: 1rem auto 3rem; padding: 1.5rem; display: grid; gap: 1rem; }
  table { width: 100%; border-collapse: collapse; }
  th { text-align: left; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.06em; color: var(--ink-3); padding: 0.4rem; border-bottom: 2px solid var(--border); }
  td { padding: 0.55rem 0.4rem; border-bottom: 1px solid var(--border); vertical-align: middle; }
  .num { font-variant-numeric: tabular-nums; white-space: nowrap; }
  .error { color: var(--danger); padding: 1rem; }
  @media print { .no-print { display: none; } .list { box-shadow: none; border: 0; } }
</style>
