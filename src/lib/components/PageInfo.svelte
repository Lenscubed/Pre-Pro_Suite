<script lang="ts">
  // A small (i) button beside a screen's title. It opens a short plain-English
  // explanation, so screens don't start with paragraphs of text.
  import type { Snippet } from "svelte";
  import { Info } from "@lucide/svelte";
  import Modal from "./Modal.svelte";
  import { PAGE_INFO } from "$lib/pageInfo";

  let { page, title: own, children }: {
    /** Use the shared text for this page (see pageInfo.ts). */
    page?: string;
    title?: string;
    children?: Snippet;
  } = $props();
  const shared = $derived(page ? PAGE_INFO[page] : undefined);
  const title = $derived(own ?? shared?.title ?? "About this page");
  let open = $state(false);
</script>

<button class="info no-print" title={title} aria-label={title} onclick={() => (open = true)}><Info size={17} /></button>
{#if open}
  <Modal {title} icon={Info} onclose={() => (open = false)}>
    <div class="text">
      {#if children}{@render children()}{:else if shared}{#each shared.html as p}<p>{@html p}</p>{/each}{/if}
    </div>
  </Modal>
{/if}

<style>
  .info {
    background: none; border: 0; padding: 0.2rem; margin-left: -0.35rem; border-radius: 999px; cursor: var(--cur-pointer, pointer);
    color: var(--ink-3); display: inline-grid; place-items: center;
  }
  .info:hover { color: var(--accent); }
  .info:focus-visible { box-shadow: var(--focus); outline: none; }
  .text :global(p) { margin: 0 0 0.6rem; }
  .text :global(p:last-child) { margin: 0; }
</style>
