<script lang="ts">
  // A table cell you can type in. Saves when you leave it or press Enter.
  import { allowed, clean, type NumberKind } from "$lib/numeric";
  import DatePicker from "./DatePicker.svelte";
  import { suggest } from "$lib/suggest";
  import { contactWarning, type ContactKind } from "$lib/contactCheck";

  let { value, label, placeholder = "", width = "", options = [], type = "text", numeric, check, onsave }: {
    value: string;
    label: string;
    placeholder?: string;
    width?: string;
    /** Suggestions shown under the field as you type. */
    options?: readonly string[];
    type?: "text" | "date";
    /** Only takes numbers: whole numbers, or amounts of money. */
    numeric?: NumberKind;
    /** A gentle hint (never a block) when this doesn't look like a phone number or email. */
    check?: ContactKind;
    onsave: (v: string) => void;
  } = $props();

  let refused = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  function refuse(e: Event) {
    e.preventDefault();
    refused = true;
    clearTimeout(timer);
    timer = setTimeout(() => (refused = false), 1600);
  }

  function onbeforeinput(e: InputEvent) {
    if (!numeric || !e.data || allowed(numeric, e.data)) return;
    // A paste with some numbers in it keeps just the numbers.
    const kept = e.inputType === "insertFromPaste" ? clean(numeric, e.data) : "";
    refuse(e);
    if (kept) document.execCommand("insertText", false, kept);
  }

  const warning = $derived(check ? contactWarning(check, value) : "");

  function commit(e: Event) {
    const v = (e.currentTarget as HTMLInputElement).value;
    if (v.trim() !== value) onsave(v);
  }
</script>

{#snippet field()}
<input
  class="cell"
  size="1"
  {value}
  {placeholder}
  {type}
  use:suggest={options}
  inputmode={numeric === "whole" ? "numeric" : numeric ? "decimal" : undefined}
  aria-label={label}
  aria-invalid={refused || undefined}
  class:warn={!!warning}
  data-help={warning || undefined}
  onbeforeinput={onbeforeinput}
  style:width={width || undefined}
  onchange={commit}
  onkeydown={(e) => e.key === "Enter" && (e.currentTarget as HTMLInputElement).blur()}
/>
{/snippet}

{#if numeric}
  <span class="numbox">
    {@render field()}
    {#if refused}<span class="hint" role="status">Numbers only</span>{/if}
  </span>
{:else if type === "date"}
  <DatePicker cell {value} {label} onchange={(v) => v !== value && onsave(v)} />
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
  .numbox { position: relative; display: block; }
  .hint {
    position: absolute; left: 0; top: calc(100% + 2px); z-index: 3; white-space: nowrap;
    font-size: 0.75rem; padding: 0.15rem 0.45rem; border-radius: 6px; background: var(--ink); color: var(--surface);
  }
  .cell[aria-invalid="true"] { border-color: var(--danger); }
  .cell.warn { border-color: transparent; border-bottom: 1px dashed var(--warn, #d68a00); border-radius: 6px 6px 0 0; }
  .cell::placeholder { color: var(--ink-3); }
</style>
