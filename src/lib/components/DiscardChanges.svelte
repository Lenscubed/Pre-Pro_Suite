<script lang="ts">
  // Editors save when they close. This asks before throwing changes away
  // on purpose, with "Discard changes".
  import { TriangleAlert } from "@lucide/svelte";
  import Modal from "./Modal.svelte";

  let { onkeep, ondiscard }: {
    onkeep: () => void;
    ondiscard: () => void;
  } = $props();
</script>

<Modal title="Discard Changes?" icon={TriangleAlert} onclose={onkeep}>
  <p>Everything you changed since opening this goes back to how it was.</p>
  <div class="modal-actions">
    <button class="btn danger" onclick={ondiscard}>Discard changes</button>
    <button class="btn ghost" onclick={onkeep}>Keep editing</button>
  </div>
</Modal>

<style>
  p { margin: 0 0 1rem; }
  .modal-actions { display: flex; justify-content: flex-end; gap: 0.5rem; flex-wrap: wrap; }
</style>
