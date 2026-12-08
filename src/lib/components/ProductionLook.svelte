<script lang="ts">
  // A production's own icon (a preset or a photo), color, and banner
  // picture, so it's easy to spot on Home and in the start screen's list.
  import { ImagePlus, Palette, Trash2 } from "@lucide/svelte";
  import { avatarData } from "$lib/comments.svelte";
  import { api, errorText } from "$lib/api";
  import { pictureUrl, shrink } from "$lib/pictures.svelte";
  import { PRODUCTION_COLORS, PRODUCTION_ICONS, lookOf } from "$lib/productionLook";
  import type { ProductionInfo } from "$lib/types";
  import Modal from "./Modal.svelte";
  import { textOn } from "$lib/color";

  let { info, title, readOnly = false, onchange, onclose }: {
    info: ProductionInfo;
    title: string;
    readOnly?: boolean;
    onchange: (info: ProductionInfo) => void;
    onclose: () => void;
  } = $props();

  let error = $state("");
  let busy = $state(false);
  let banner = $state("");
  let file = $state<HTMLInputElement>();
  let photoFile = $state<HTMLInputElement>();
  let photo = $state("");
  $effect(() => {
    const p = info.photo;
    photo = "";
    if (p) pictureUrl(p).then((u) => info.photo === p && (photo = u), () => {});
  });

  async function addPhoto(e: Event) {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    (e.currentTarget as HTMLInputElement).value = "";
    if (!f) return;
    await save(avatarData(f, 256).then((d) => api.setProductionPhoto(d)));
  }
  const look = $derived(lookOf(info, title));
  const Icon = $derived(PRODUCTION_ICONS[look.icon]);

  $effect(() => {
    const b = info.banner;
    banner = "";
    if (b) pictureUrl(b).then((u) => info.banner === b && (banner = u), () => {});
  });

  async function save(p: Promise<ProductionInfo>) {
    busy = true;
    try {
      onchange(await p);
      error = "";
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  let wallFile = $state<HTMLInputElement>();
  let wall = $state("");
  $effect(() => {
    const w = info.wallpaper;
    wall = "";
    if (w) pictureUrl(w).then((u) => info.wallpaper === w && (wall = u), () => {});
  });
  async function addWallpaper(e: Event) {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    (e.currentTarget as HTMLInputElement).value = "";
    if (!f) return;
    // Blurred anyway, so it needn't be big.
    await save(shrink(f, 1600).then(({ data }) => api.setProductionWallpaper(data)));
  }

  async function addBanner(e: Event) {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    (e.currentTarget as HTMLInputElement).value = "";
    if (!f) return;
    await save(shrink(f, 2400).then(({ data }) => api.setProductionBanner(data)));
  }
</script>

<Modal title="Production Look" icon={Palette} {onclose}>
  <div class="preview" style:--c={look.color} style:--on={textOn(look.color)}>
    {#if banner}<span class="fill" style:background-image="url({banner})"></span><img src={banner} alt="" />{/if}
    <span class="tile" aria-hidden="true">{#if photo}<img src={photo} alt="" />{:else}<Icon size={22} />{/if}</span>
    <strong>{title}</strong>
  </div>

  <fieldset disabled={readOnly || busy}>
    <legend>Icon and color</legend>
    <div class="icons">
      <button type="button" class="photo" class:on={!!info.photo} aria-pressed={!!info.photo} title={info.photo ? "Change the photo" : "Use a photo"}
        aria-label={info.photo ? "Change the photo" : "Use a photo"} style:--c={look.color} onclick={() => photoFile?.click()}>
        {#if photo}<img src={photo} alt="" />{:else}<ImagePlus size={18} aria-hidden="true" />{/if}
      </button>
      <input bind:this={photoFile} type="file" accept="image/png,image/jpeg,image/webp,image/gif" hidden onchange={addPhoto} />
      {#each Object.entries(PRODUCTION_ICONS) as [key, I] (key)}
        {@const on = !info.photo && look.icon === key}
        <button type="button" class:on aria-pressed={on} aria-label={key} title={key}
          style:--c={look.color} style:--on={textOn(look.color)} onclick={() => save(api.updateProductionInfo({ icon: key, photo: "" }))}>
          <I size={18} aria-hidden="true" />
        </button>
      {/each}
    </div>
    <div class="colors" role="group" aria-label="Color">
      {#each PRODUCTION_COLORS as c (c)}
        <button type="button" class:on={look.color === c} aria-pressed={look.color === c} aria-label="Color {c}"
          style:--c={c} onclick={() => save(api.updateProductionInfo({ color: c }))}></button>
      {/each}
    </div>
    <div class="row photo-row">
      <button type="button" class="btn small" onclick={() => photoFile?.click()}>
        <ImagePlus size={15} aria-hidden="true" /> {info.photo ? "Change photo" : "Use a photo"}
      </button>
      {#if info.photo}
        <button type="button" class="btn ghost small" onclick={() => save(api.updateProductionInfo({ photo: "" }))}>
          <Trash2 size={15} aria-hidden="true" /> Remove photo
        </button>
      {:else}
        <span class="small muted">or pick an icon above</span>
      {/if}
    </div>
  </fieldset>

  <fieldset disabled={readOnly || busy}>
    <legend>Banner picture</legend>
    <p class="small muted">A wide photo or poster across the top of Production Home. Optional.</p>
    <div class="row">
      <button type="button" class="btn small" onclick={() => file?.click()}>
        <ImagePlus size={15} aria-hidden="true" /> {info.banner ? "Change picture" : "Add a picture"}
      </button>
      {#if info.banner}
        <button type="button" class="btn ghost small" onclick={() => save(api.updateProductionInfo({ banner: "" }))}>
          <Trash2 size={15} aria-hidden="true" /> Remove
        </button>
      {/if}
      <input bind:this={file} type="file" accept="image/png,image/jpeg,image/webp,image/gif" hidden onchange={addBanner} />
    </div>
  </fieldset>

  <fieldset disabled={readOnly || busy}>
    <legend>Wallpaper</legend>
    <p class="small muted">A picture behind Home and every page. The app dims and blurs it so text stays easy to read.</p>
    {#if wall}<div class="wall" aria-hidden="true"><span style:background-image="url({wall})"></span></div>{/if}
    <div class="row">
      <button type="button" class="btn small" onclick={() => wallFile?.click()}>
        <ImagePlus size={15} aria-hidden="true" /> {info.wallpaper ? "Change wallpaper" : "Add a wallpaper"}
      </button>
      {#if info.wallpaper}
        <button type="button" class="btn ghost small" onclick={() => save(api.updateProductionInfo({ wallpaper: "" }))}>
          <Trash2 size={15} aria-hidden="true" /> Remove
        </button>
      {/if}
      <input bind:this={wallFile} type="file" accept="image/png,image/jpeg,image/webp,image/gif" hidden onchange={addWallpaper} />
    </div>
  </fieldset>
  {#if readOnly}<p class="small muted">Only people who can edit the breakdown can change this.</p>{/if}
  {#if error}<p class="small error" role="alert">{error}</p>{/if}
</Modal>

<style>
  fieldset { border: 0; padding: 0; margin: 0; display: grid; gap: 0.45rem; }
  .photo-row { margin-top: 0.6rem; align-items: center; }
  legend { font-weight: 700; font-size: 0.9rem; margin-bottom: 0.4rem; }
  .preview {
    position: relative; display: flex; align-items: center; gap: 0.7rem; padding: 0.9rem; min-height: 4.5rem;
    border-radius: var(--radius-sm); overflow: hidden; background: color-mix(in srgb, var(--c) 10%, var(--surface));
  }
  .preview > img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: contain; }
  .preview .fill { position: absolute; inset: -20px; background: center / cover; filter: blur(18px) brightness(0.9); }
  .preview .tile, .preview strong { position: relative; }
  .preview strong { background: var(--surface); padding: 0.15rem 0.5rem; border-radius: 6px; }
  .tile { width: 44px; height: 44px; border-radius: 12px; display: grid; place-items: center; background: var(--c); color: var(--on); box-shadow: var(--shadow); }
  .icons { display: grid; grid-template-columns: repeat(9, 1fr); gap: 0.35rem; }
  .icons button {
    aspect-ratio: 1; border-radius: 9px; border: 1px solid var(--border); background: var(--surface); color: var(--ink-2);
    display: grid; place-items: center; cursor: var(--cur-pointer, pointer);
  }
  .icons button.on { background: var(--c); border-color: var(--c); color: var(--on); }
  .icons .photo { overflow: hidden; padding: 0; border-style: dashed; }
  .icons .photo.on { border-style: solid; box-shadow: 0 0 0 2px var(--surface), 0 0 0 4px var(--c); }
  .icons .photo img, .tile img { width: 100%; height: 100%; object-fit: cover; }
  .tile { overflow: hidden; }
  .wall { position: relative; height: 4.5rem; border-radius: var(--radius-sm); overflow: hidden; border: 1px solid var(--border); }
  .wall span { position: absolute; inset: -16px; background-size: cover; background-position: center; filter: blur(10px); }
  .wall::after { content: ""; position: absolute; inset: 0; background: color-mix(in srgb, var(--bg) 74%, transparent); }
  .colors { margin-top: 0.5rem; display: flex; flex-wrap: wrap; gap: 0.45rem; }
  .colors button { width: 28px; height: 28px; border-radius: 50%; border: 0; background: var(--c); cursor: var(--cur-pointer, pointer); }
  .colors button.on { box-shadow: 0 0 0 2px var(--surface), 0 0 0 4px var(--c); }
  button:focus-visible { outline: none; box-shadow: var(--focus); }
  .row { display: flex; gap: 0.4rem; }
  fieldset:disabled button { opacity: 0.55; cursor: var(--cur-not-allowed, not-allowed); }
  .error { color: var(--danger); }
</style>
