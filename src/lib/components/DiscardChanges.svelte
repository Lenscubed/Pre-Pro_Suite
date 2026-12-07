<script lang="ts">
  // Asked when someone closes an editor with changes they haven't saved.
  import { TriangleAlert } from "@lucide/svelte";
  import Modal from "./Modal.svelte";

  let { onkeep, ondiscard, onsave }: {
    onkeep: () => void;
    ondiscard: () => void;
    /** Offer to save first, when the editor can. */
    onsave?: () => void;
  } = $props();
</script>

<Modal title="Close Without Saving?" icon={TriangleAlert} onclose={onkeep}>
  <p>Your changes here aren't saved yet.</p>
  <div class="modal-actions">
    {#if onsave}<button class="btn primary" onclick={onsave}>Save</button>{/if}
    <button class="btn danger" onclick={ondiscard}>Close without saving</button>
    <button class="btn ghost" onclick={onkeep}>Keep editing</button>
  </div>
</Modal>

<style>
  p { margin: 0 0 1rem; }
  .modal-actions { display: flex; justify-content: flex-end; gap: 0.5rem; flex-wrap: wrap; }
</style>
