<script lang="ts">
  // Lined script: which part of a scene each shot films, and who is off
  // camera in it. Select the paragraphs in the script, then pick the shot.
  import { Clapperboard } from "@lucide/svelte";
  import { api, errorText } from "$lib/api";
  import type { Shot } from "$lib/types";
  import Modal from "./Modal.svelte";
  import Select from "./Select.svelte";

  let { selection, speaking }: {
    /** The scene and the paragraphs selected in it, counted from its heading (0). */
    selection: () => { sid: string; from: number; to: number } | null;
    /** Characters who speak in the scene. */
    speaking: string[];
  } = $props();

  let open = $state(false);
  let picked = $state<{ sid: string; from: number; to: number } | null>(null);
  let shots = $state<Shot[]>([]);
  let shotId = $state("");
  let off = $state<string[]>([]);
  let error = $state("");
  const shot = $derived(shots.find((s) => s.id === shotId));

  async function show() {
    error = "";
    picked = selection();
    if (!picked) return;
    open = true;
    try {
      shots = (await api.shotList()).find((s) => s.scene.sid === picked!.sid)?.shots ?? [];
      shotId = shots[0]?.id ?? "";
    } catch (e) {
      error = errorText(e);
    }
  }
  $effect(() => {
    off = (shot?.off_camera ?? "").split(",").map((n) => n.trim()).filter(Boolean);
  });

  async function save(covers: string) {
    if (!shot) return;
    try {
      await api.updateShot(shot.id, { covers, off_camera: off.join(", ") });
      open = false;
    } catch (e) {
      error = errorText(e);
    }
  }

  const describe = (c: string | undefined) => {
    const m = /^(\d+)-(\d+)$/.exec(c ?? "");
    return m ? `paragraphs ${m[1]} to ${m[2]} of the scene` : "the whole scene";
  };
</script>

<button class="btn ghost small" onclick={show} title="For the lined script: select the part of the scene a shot films, then pick the shot">
  <Clapperboard size={14} aria-hidden="true" /> Shot covers selection…
</button>

{#if open && picked}
  <Modal title="What This Shot Films" icon={Clapperboard} onclose={() => (open = false)}>
    {#if !shots.length}
      <p class="small muted">This scene has no shots yet. Add them on the Shot List first.</p>
    {:else}
      <p class="small muted">The lined script draws each shot's line down the part of the scene it films.</p>
      <Select bind:value={shotId} label="Shot" options={shots.map((s) => ({ value: s.id, label: `${s.number}${s.description ? `: ${s.description}` : ""}` }))} />
      <p class="small">Now: {describe(shot?.covers)}. Your selection: {describe(`${picked.from}-${picked.to}`)}.</p>
      {#if speaking.length}
        <fieldset>
          <legend class="small">Off camera in this shot (wavy line)</legend>
          {#each speaking as name}
            <label class="small"><input type="checkbox" bind:group={off} value={name} /> {name}</label>
          {/each}
        </fieldset>
      {/if}
      <div class="actions">
        <button class="btn" onclick={() => save("")}>Whole scene</button>
        <button class="btn primary" onclick={() => save(`${picked!.from}-${picked!.to}`)}>Films my selection</button>
      </div>
    {/if}
    {#if error}<p class="small error" role="alert">{error}</p>{/if}
  </Modal>
{/if}

<style>
  fieldset { border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 0.4rem 0.7rem; display: flex; flex-wrap: wrap; gap: 0.3rem 1rem; }
  legend { padding: 0 0.3rem; font-weight: 600; }
  .actions { display: flex; justify-content: flex-end; gap: 0.5rem; }
  .error { color: var(--danger); }
</style>
