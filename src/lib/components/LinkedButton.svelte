<script lang="ts">
  // Opens the linked panel: everything tied to a scene.
  import { Link } from "@lucide/svelte";
  import { linked, showLinked } from "$lib/linked.svelte";

  let { sid, small = true, label = "See linked" }: { sid: string; small?: boolean; label?: string } = $props();
</script>

<button class="btn ghost linked" class:small class:on={linked.sid === sid} onclick={() => (linked.sid === sid ? (linked.sid = null) : showLinked(sid))}
  title="Everything tied to this scene: cast, props, shots, storyboards, and shoot day" aria-pressed={linked.sid === sid}>
  <Link size={14} aria-hidden="true" /> {label}
</button>

<style>
  .linked { display: inline-flex; gap: 0.3rem; align-items: center; }
  .on { color: var(--accent); font-weight: 700; }
  /* On a scene's strip color (always light), in either theme. */
  :global([style*="--strip"]) .linked { color: #1c1c1c; background: rgb(255 255 255 / 0.55); border-color: rgb(0 0 0 / 0.18); }
  :global([style*="--strip"]) .linked:hover { background: rgb(255 255 255 / 0.8); }
  :global([style*="--strip"]) .linked.on { color: #1c1c1c; background: #fff; }
</style>
