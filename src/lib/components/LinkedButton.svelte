<script lang="ts">
  // Opens the linked panel: everything tied to a scene.
  import { Link } from "@lucide/svelte";
  import { linked, showLinked } from "$lib/linked.svelte";

  let { sid, small = true, label = "Linked" }: { sid: string; small?: boolean; label?: string } = $props();
</script>

<button class="btn ghost linked" class:small class:on={linked.sid === sid} onclick={() => (linked.sid === sid ? (linked.sid = null) : showLinked(sid))}
  title="Everything tied to this scene: cast, props, shots, storyboards, and shoot day" aria-pressed={linked.sid === sid}>
  <Link size={14} aria-hidden="true" /> {label}
</button>

<style>
  .linked { display: inline-flex; gap: 0.3rem; align-items: center; }
  .on { color: var(--accent); font-weight: 700; }
</style>
