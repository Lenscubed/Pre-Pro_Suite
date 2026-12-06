<script lang="ts">
  // A table cell you can type in. Saves when you leave it or press Enter.
  let { value, label, placeholder = "", width = "", list, type = "text", onsave }: {
    value: string;
    label: string;
    placeholder?: string;
    width?: string;
    /** Id of a <datalist> with suggestions. */
    list?: string;
    type?: "text" | "date";
    onsave: (v: string) => void;
  } = $props();

  function commit(e: Event) {
    const v = (e.currentTarget as HTMLInputElement).value;
    if (v.trim() !== value) onsave(v);
  }
</script>

{#snippet field()}
<input
  class="cell"
  {value}
  {placeholder}
  {list}
  {type}
  aria-label={label}
  style:width={width || undefined}
  onchange={commit}
  onkeydown={(e) => e.key === "Enter" && (e.currentTarget as HTMLInputElement).blur()}
/>
{/snippet}

{#if type === "date"}
  <span class="datebox" class:empty={!value} data-empty="Not set">{@render field()}</span>
{:else}
  {@render field()}
{/if}

<style>
  .cell {
    width: 100%; min-width: 0; border: 1px solid transparent; background: transparent; color: inherit; font: inherit;
    border-radius: 6px; padding: 0.3rem 0.4rem;
  }
  .cell:hover { border-color: var(--border); }
  .cell:focus { outline: none; border-color: var(--accent); background: var(--surface); box-shadow: var(--focus); }
  .cell::placeholder { color: var(--ink-3); }
</style>
