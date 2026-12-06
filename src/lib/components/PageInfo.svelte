<script lang="ts">
  // A small (i) button beside a screen's title. It opens a short plain-English
  // explanation, so screens don't start with paragraphs of text.
  import type { Snippet } from "svelte";
  import { Info } from "@lucide/svelte";
  import Modal from "./Modal.svelte";

  let { title, children }: { title: string; children: Snippet } = $props();
  let open = $state(false);
</script>

<button class="info no-print" title={title} aria-label={title} onclick={() => (open = true)}><Info size={17} /></button>
{#if open}
  <Modal {title} icon={Info} onclose={() => (open = false)}>
    <div class="text">{@render children()}</div>
  </Modal>
{/if}

<style>
  .info {
    background: none; border: 0; padding: 0.2rem; margin-left: -0.35rem; border-radius: 999px; cursor: pointer;
    color: var(--ink-3); display: inline-grid; place-items: center;
  }
  .info:hover { color: var(--accent); }
  .info:focus-visible { box-shadow: var(--focus); outline: none; }
  .text :global(p) { margin: 0 0 0.6rem; }
  .text :global(p:last-child) { margin: 0; }
</style>
