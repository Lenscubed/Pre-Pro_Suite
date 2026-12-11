<script lang="ts">
  // Split view: the shots or storyboard frames of the scene the cursor is in,
  // beside the script. Follows the cursor from scene to scene.
  import { offerUndo } from "$lib/saveStatus.svelte";
  import { ImagePlus, Trash2 } from "@lucide/svelte";
  import { api, errorText } from "$lib/api";
  import { pictureUrl, shrink } from "$lib/pictures.svelte";
  import { remote } from "$lib/remote.svelte";
  import { shortSize, sizeOptions } from "$lib/shotSizes";
  import type { Frame, SceneShots, Shot, ShotPatch } from "$lib/types";
  import Cell from "./Cell.svelte";
  import Select from "./Select.svelte";

  let { sid, mode, onopen }: {
    sid: string | null;
    mode: "shots" | "storyboards";
    /** Opens the full Shot List or Storyboards page. */
    onopen: () => void;
  } = $props();

  let list = $state<SceneShots[]>([]);
  let frames = $state<Frame[]>([]);
  let urls = $state<Record<string, string>>({});
  let error = $state("");
  let input = $state<HTMLInputElement>();
  let pickingFor: string | null = null;

  async function load() {
    try {
      [list, frames] = await Promise.all([api.shotList(), mode === "storyboards" ? api.frames() : Promise.resolve([] as Frame[])]);
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }
  $effect(() => {
    void remote.settled;
    void mode;
    load();
  });
  $effect(() => {
    for (const f of frames) if (f.available && !urls[f.blob]) pictureUrl(f.blob).then((u) => (urls[f.blob] = u), () => {});
  });

  const entry = $derived(list.find((s) => s.scene.sid === sid) ?? null);
  const shots = $derived(entry?.shots ?? []);

  async function run(p: Promise<SceneShots[]>) {
    try {
      list = await p;
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }
  const save = (x: Shot, patch: ShotPatch) => run(api.updateShot(x.id, patch));

  function pick(shot: string) {
    pickingFor = shot;
    input?.click();
  }
  async function picked(files: FileList | null) {
    const shot = pickingFor;
    pickingFor = null;
    if (!files?.length || !shot) return;
    try {
      const { data } = await shrink(files[0]);
      const mine = await api.addFrame(shot, data, false);
      frames = [...frames.filter((f) => f.shot !== shot), ...mine];
      error = "";
    } catch (e) {
      error = errorText(e);
    }
    if (input) input.value = "";
  }
</script>

<input bind:this={input} type="file" accept="image/png,image/jpeg,image/webp,image/gif" hidden onchange={(e) => picked(e.currentTarget.files)} />

<section class="pane" aria-label={mode === "shots" ? "Shots in this scene" : "Storyboards for this scene"}>
  {#if !entry}
    <p class="small muted">Put the cursor in a scene to see its {mode === "shots" ? "shots" : "storyboards"} here.</p>
  {:else}
    <div class="head">
      <h3>Scene {entry.scene.number}</h3>
      <button class="btn ghost small" onclick={onopen}>{mode === "shots" ? "Full shot list" : "All storyboards"} →</button>
    </div>
    {#if shots.length === 0}
      <p class="small muted">No shots planned for this scene yet.</p>
    {/if}

    {#if mode === "shots"}
      <ul class="shots">
        {#each shots as x (x.id)}
          <li class="card shot" class:filmed={x.done} data-pin="shot:{x.id}" data-pin-label="Shot {x.number}">
            <div class="top">
              <label class="done" title="Filmed"><input type="checkbox" checked={x.done} aria-label="Shot {x.number} filmed" onchange={(e) => save(x, { done: (e.currentTarget as HTMLInputElement).checked })} /> <strong>{x.number}</strong></label>
              <Select class="size-pick" value={shortSize(x.size)} placeholder="Size" label="Size of shot {x.number}" options={sizeOptions(x.size)} onchange={(v) => save(x, { size: v })} />
              <button class="btn ghost small icon-only quiet" aria-label="Remove shot {x.number}" title="Remove shot" onclick={async () => { await run(api.removeShot(x.id)); if (!error) offerUndo(`shot ${x.number}`, () => run(api.shotList())); }}><Trash2 size={15} /></button>
            </div>
            <Cell value={x.description} placeholder="What we see" label="Description of shot {x.number}" onsave={(v) => save(x, { description: v })} />
            <div class="pair">
              <Cell value={x.angle} placeholder="Angle" label="Angle of shot {x.number}" onsave={(v) => save(x, { angle: v })} />
              <Cell value={x.movement} placeholder="Movement" label="Movement of shot {x.number}" onsave={(v) => save(x, { movement: v })} />
            </div>
          </li>
        {/each}
      </ul>
      <button class="btn small add" onclick={() => run(api.addShot(entry.scene.sid, {}))}>+ Add shot to scene {entry.scene.number}</button>
    {:else}
      <ul class="boards">
        {#each shots as x (x.id)}
          {@const mine = frames.filter((f) => f.shot === x.id)}
          <li>
            <p class="label"><strong>{x.number}</strong> <span class="muted small">{[x.size, x.description].filter(Boolean).join(" · ")}</span></p>
            <div class="frames">
              {#each mine as f, i (f.id)}
                <figure class="frame" data-pin="frame:{f.id}" data-pin-label="Shot {x.number}, frame {i + 1}">
                  {#if urls[f.blob]}<img src={urls[f.blob]} alt="Frame {i + 1} of shot {x.number}" />{:else}<span class="small muted">{f.available ? "Loading…" : "Still copying"}</span>{/if}
                  {#if f.caption}<figcaption class="small">{f.caption}</figcaption>{/if}
                </figure>
              {/each}
              <button class="frame add-frame" onclick={() => pick(x.id)} title="Add a picture for shot {x.number}"><ImagePlus size={18} aria-hidden="true" /><span class="small">Add picture</span></button>
            </div>
          </li>
        {/each}
      </ul>
      <p class="small muted">To draw a frame, open all storyboards.</p>
    {/if}
  {/if}
  {#if error}<p class="small error" role="alert">{error}</p>{/if}
</section>

<style>
  .pane { display: grid; gap: 0.6rem; align-content: start; grid-template-columns: minmax(0, 1fr); }
  .head { display: flex; justify-content: space-between; align-items: baseline; gap: 0.5rem; }
  h3 { font-size: 0.98rem; margin: 0; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.5rem; }
  .shot { padding: 0.55rem 0.6rem; display: grid; gap: 0.3rem; }
  .shot.filmed { opacity: 0.65; }
  .top { display: flex; align-items: center; gap: 0.4rem; }
  .top :global(.size-pick) { flex: 1; min-width: 0; }
  .done { display: flex; align-items: center; gap: 0.35rem; }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 0.3rem; }
  .add { justify-self: start; }
  .label { margin: 0 0 0.3rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .frames { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0.4rem; }
  .frame {
    margin: 0; aspect-ratio: 16 / 9; border: 1px solid var(--border); border-radius: var(--radius-sm); overflow: hidden;
    display: grid; place-items: center; background: var(--surface); position: relative;
  }
  .frame img { width: 100%; height: 100%; object-fit: cover; }
  figcaption { position: absolute; left: 0; right: 0; bottom: 0; padding: 0.1rem 0.35rem; background: color-mix(in srgb, var(--surface) 85%, transparent); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .add-frame { border-style: dashed; cursor: var(--cur-pointer, pointer); color: var(--muted); font: inherit; gap: 0.2rem; align-content: center; }
  .add-frame:hover { border-color: var(--accent); color: var(--accent); }
  .error { color: var(--danger); }
</style>
