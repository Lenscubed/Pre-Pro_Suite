<script lang="ts">
  import { X } from "@lucide/svelte";
  // Reference pictures for one shot, element or location: photos, sketches
  // and storyboard frames people made. Anyone on the production can add
  // them, like comments.
  import { api, errorText } from "$lib/api";
  import { prefs } from "$lib/prefs.svelte";
  import { presence, remote } from "$lib/remote.svelte";
  import { pictureUrl, shrink } from "$lib/pictures.svelte";
  import type { RefImage } from "$lib/types";

  let { target, title, onclose, onchange }: {
    target: string;
    title: string;
    onclose: () => void;
    onchange?: () => void;
  } = $props();

  let list = $state<RefImage[]>([]);
  let urls = $state<Record<string, string>>({});
  let error = $state("");
  let busy = $state(false);
  let big = $state<RefImage | null>(null);
  let input = $state<HTMLInputElement>();

  async function load() {
    try {
      list = await api.referenceImages(target);
    } catch (e) {
      error = errorText(e);
    }
  }

  $effect(() => {
    void remote.settled; // pictures arrive from other computers
    void target;
    load();
  });

  $effect(() => {
    for (const i of list) {
      if (i.available && !urls[i.blob]) pictureUrl(i.blob).then((u) => (urls[i.blob] = u), () => {});
    }
  });

  async function run(p: Promise<RefImage[]>) {
    try {
      list = await p;
      error = "";
      onchange?.();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function add(files: FileList | null) {
    if (!files?.length) return;
    busy = true;
    const by = presence.me || prefs.myName;
    for (const f of Array.from(files)) {
      const { data, name } = await shrink(f);
      await run(api.addReferenceImage(target, data, name, by));
    }
    busy = false;
    if (input) input.value = "";
  }

  function caption(i: RefImage, v: string) {
    if (v.trim() !== i.caption) void run(api.setReferenceCaption(i.id, v));
  }

  async function remove(i: RefImage) {
    big = null;
    await run(api.removeReferenceImage(i.id));
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      if (big) big = null;
      else onclose();
    }
  }
</script>

<svelte:window onkeydown={keydown} />

<aside class="panel card side-panel" aria-label="Reference pictures for {title}">
  <header>
    <div>
      <p class="eyebrow">Reference pictures</p>
      <h3>{title}</h3>
    </div>
    <button class="btn ghost small" onclick={onclose} aria-label="Close reference pictures"><X size={15} /></button>
  </header>
  <p class="small muted">Photos, sketches, or storyboard frames your team made. Everyone on the production sees them.</p>

  {#if list.length}
    <ul class="grid">
      {#each list as i (i.id)}
        <li>
          <button class="thumb" onclick={() => (big = i)} aria-label="Open {i.caption || i.name || 'picture'}" disabled={!i.available}>
            {#if urls[i.blob]}<img src={urls[i.blob]} alt={i.caption || i.name} />{:else}<span class="small muted">{i.available ? "Loading…" : "Still copying from another computer…"}</span>{/if}
          </button>
          <input class="field cap" value={i.caption} placeholder="Caption" aria-label="Caption for {i.name || 'picture'}"
            onchange={(e) => caption(i, e.currentTarget.value)} onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
          <span class="small muted">{i.added_by}</span>
        </li>
      {/each}
    </ul>
  {/if}

  {#if !presence.me && !prefs.myName}
    <input class="field" bind:value={prefs.myName} onchange={() => prefs.apply()} placeholder="Your name (shown with your pictures)" aria-label="Your name" />
  {/if}
  <label class="btn primary add" class:busy>
    {busy ? "Adding…" : "+ Add pictures"}
    <input bind:this={input} type="file" accept="image/png,image/jpeg,image/webp,image/gif" multiple onchange={(e) => add(e.currentTarget.files)} />
  </label>
  {#if error}<p class="error small" role="alert">{error}</p>{/if}
</aside>

{#if big}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="viewer" onclick={() => (big = null)}>
    <figure>
      {#if urls[big.blob]}<img src={urls[big.blob]} alt={big.caption || big.name} />{/if}
      <figcaption>
        <span>{big.caption || big.name}</span>
        <span class="spacer"></span>
        <button class="btn ghost small light" onclick={(e) => { e.stopPropagation(); remove(big!); }}>Remove</button>
        <button class="btn ghost small light" onclick={() => (big = null)}>Close</button>
      </figcaption>
    </figure>
  </div>
{/if}

<style>
  .panel {
    position: fixed; right: 1rem; top: 4.5rem; bottom: 1rem; width: min(26rem, calc(100vw - 2rem)); z-index: 15;
    padding: 1rem; display: flex; flex-direction: column; gap: 0.6rem; overflow: auto; box-shadow: var(--shadow-lift);
  }
  header { display: flex; justify-content: space-between; align-items: start; gap: 0.5rem; }
  .eyebrow { text-transform: uppercase; letter-spacing: 0.08em; font-size: 0.7rem; font-weight: 700; color: var(--accent); margin: 0; }
  h3 { font-size: 1rem; margin: 0; }
  .grid { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(2, 1fr); gap: 0.6rem; }
  li { display: grid; gap: 0.25rem; }
  .thumb { aspect-ratio: 4 / 3; border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--bg); padding: 0; overflow: hidden; cursor: var(--cur-zoom-in, zoom-in); display: grid; place-items: center; }
  .thumb img { width: 100%; height: 100%; object-fit: cover; }
  .cap { font-size: 0.85rem; padding: 0.25rem 0.4rem; }
  .add { position: relative; align-self: start; cursor: var(--cur-pointer, pointer); }
  .add input { position: absolute; inset: 0; opacity: 0; cursor: var(--cur-pointer, pointer); }
  .busy { opacity: 0.6; pointer-events: none; }
  .viewer { position: fixed; inset: 0; z-index: 30; background: rgb(0 0 0 / 0.82); display: grid; place-items: center; padding: 2rem; }
  figure { margin: 0; max-width: 100%; max-height: 100%; display: grid; gap: 0.5rem; }
  figure img { max-width: 90vw; max-height: 80vh; object-fit: contain; border-radius: 6px; }
  figcaption { display: flex; gap: 0.5rem; align-items: center; color: #fff; }
  .spacer { flex: 1; }
  .light { color: #fff; }
</style>
