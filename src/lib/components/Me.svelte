<script lang="ts">
  // "You", top left of Production Home: your picture, name, and job in
  // capitals. Click it to change your name and picture, and to see what you
  // can change in this production. Whoever made the production is its
  // producer. Other jobs, like director, are added on the team chart.
  import { Camera, Check, Minus, UserRound, Users } from "@lucide/svelte";
  import { onMount } from "svelte";
  import { api, errorText } from "$lib/api";
  import { avatarData, refreshAvatars, thread } from "$lib/comments.svelte";
  import { prefs } from "$lib/prefs.svelte";
  import { presence, remote } from "$lib/remote.svelte";
  import type { Access, Profile } from "$lib/types";
  import Avatar from "./Avatar.svelte";
  import Modal from "./Modal.svelte";
  import { AREAS, canEdit } from "$lib/access";
  import { PERSON_COLORS, autoColor, personColor } from "$lib/personColor";

  /** Picks your color (or back to the automatic one), for everyone. */
  async function pickColor(c: string | null) {
    if (!me) return;
    try {
      thread.colors = await api.setPersonColor(me.name, c);
    } catch (e) {
      error = errorText(e);
    }
  }

  let { access = null, onteam }: {
    /** What a sync server lets you change; null when the production is only on this computer. */
    access?: Access | null;
    /** Opens the people and access settings (producers only). */
    onteam?: () => void;
  } = $props();

  let me = $state<Profile | null>(null);
  let open = $state(false);
  let name = $state("");
  let error = $state("");
  let busy = $state(false);
  let picker = $state<HTMLInputElement>();
  /** A picture picked before your name is saved: it's saved along with the name. */
  let pending = $state<string | null>(null);

  async function load() {
    try {
      me = await api.me(presence.me || undefined);
      if (me && !presence.me) prefs.myName = me.name;
    } catch (e) {
      error = errorText(e);
    }
  }
  onMount(() => void refreshAvatars());
  $effect(() => {
    void remote.settled;
    void presence.me;
    load();
  });

  function show() {
    name = me?.name ?? prefs.myName ?? "";
    error = "";
    open = true;
  }

  async function save(patch: { name?: string }) {
    busy = true;
    try {
      me = await api.setMe(patch);
      prefs.myName = me.name;
      prefs.apply();
      if (pending) {
        thread.avatars = await api.setAvatar(me.name, pending);
        pending = null;
      }
      error = "";
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  async function picture(e: Event) {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    (e.currentTarget as HTMLInputElement).value = "";
    if (!f) return;
    try {
      if (!me) {
        pending = await avatarData(f);
        return;
      }
      thread.avatars = await api.setAvatar(me.name, await avatarData(f));
    } catch (err) {
      error = errorText(err);
    }
  }

  // On this computer alone you can change everything; through a sync server,
  // what the producer gave you.
  const can = $derived(access ?? { producer: true, script: true, breakdown: true, schedule: true });
  const local = $derived(!presence.me);
</script>

<button class="me" onclick={show} title="Your profile">
  {#if me}
    <Avatar name={me.name} size={38} />
    <span class="who">
      <strong>{me.name}</strong>
      <span class="role">{me.roles.length ? me.roles.join(" · ") : "Crew"}</span>
    </span>
  {:else}
    <span class="blank"><UserRound size={20} aria-hidden="true" /></span>
    <span class="who"><strong>Add your name</strong><span class="role">Producer</span></span>
  {/if}
</button>

{#if open}
  <Modal title="Your Profile" icon={UserRound} onclose={() => (open = false)}>
    <div class="head">
      <button class="pic" onclick={() => picker?.click()} title="Change your picture" aria-label="Change your picture">
        {#if pending}<img class="pending" src="data:image/jpeg;base64,{pending}" alt="" width="64" height="64" />{:else}<Avatar name={me?.name || name || "?"} size={64} />{/if}
        <span class="cam"><Camera size={14} aria-hidden="true" /></span>
      </button>
      <input type="file" accept="image/*" hidden bind:this={picker} onchange={picture} />
      <form class="name" onsubmit={(e) => { e.preventDefault(); if (name.trim()) save({ name }); }}>
        <label class="small muted" for="me-name">Your name</label>
        <div class="row">
          <input id="me-name" class="field" bind:value={name} placeholder="Your name" disabled={!local && !!me && me.id.startsWith("00000000")} />
          <button class="btn primary small" disabled={busy || !name.trim() || name.trim() === me?.name}>{me ? "Save" : "Add"}</button>
        </div>
      </form>
    </div>
    {#if me}
      {@const mine = personColor(me.name)}
      <div class="colors" role="radiogroup" aria-label="Your color">
        <span class="small muted">Your color</span>
        <div class="swatches">
          {#each PERSON_COLORS as c (c)}
            <button class="swatch" class:on={mine === c} style:--c={c} role="radio" aria-checked={mine === c} aria-label="Color {c}"
              title={c === autoColor(me.name) ? "Automatic" : ""} onclick={() => pickColor(c === autoColor(me!.name) ? null : c)}>
              {#if mine === c}<Check size={13} aria-hidden="true" />{/if}
            </button>
          {/each}
        </div>
        <span class="small muted">Shows on your cursor, pins, and picture, for everyone.</span>
      </div>
    {/if}
    {#if me && !me.roles.length && !local}
      <p class="small muted">The producer hasn't put you on the crew list yet, so you have no job here yet.</p>
    {/if}
    {#if !me}
      <p class="small muted">You made this production, so you're its producer.</p>
    {/if}

    <h4>What You Can Change</h4>
    {#if can.producer}
      <p class="small"><Check size={14} aria-hidden="true" /> Everything, including who else can change what.</p>
    {:else}
      <ul class="areas">
        {#each AREAS as a (a.area)}
          {@const on = canEdit(can, a.area)}
          <li class:off={!on}>
            {#if on}<Check size={14} aria-hidden="true" />{:else}<Minus size={14} aria-hidden="true" />{/if}
            {a.label}{on ? "" : " (view only)"}
          </li>
        {/each}
      </ul>
      <p class="small muted">Anyone can comment. Ask the producer if you need to change more.</p>
    {/if}
    {#if onteam}
      <button class="btn small" onclick={() => { open = false; onteam?.(); }}><Users size={15} aria-hidden="true" /> {can.producer ? "Team and access" : "Team"}</button>
    {/if}
    {#if error}<p class="small error" role="alert">{error}</p>{/if}
  </Modal>
{/if}

<style>
  .pending { width: 64px; height: 64px; border-radius: 50%; object-fit: cover; display: block; }
  .me {
    display: inline-flex; align-items: center; gap: 0.6rem; padding: 0.3rem 0.9rem 0.3rem 0.3rem;
    /* A button like the others: its own background and a floating shadow. */
    background: var(--surface); border: 1px solid var(--btn-edge); box-shadow: var(--shadow);
    border-radius: 999px; cursor: var(--cur-pointer, pointer); color: inherit; font: inherit; text-align: left;
    transition: box-shadow 0.15s ease;
  }
  .me:hover { box-shadow: var(--shadow-lift); }
  .me:focus-visible { outline: none; box-shadow: var(--focus); }
  .who { display: grid; line-height: 1.2; }
  .role { font-size: 0.7rem; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase; color: var(--muted); }
  .blank {
    width: 38px; height: 38px; border-radius: 50%; display: grid; place-items: center;
    border: 1.5px dashed var(--btn-edge); color: var(--muted);
  }
  .head { display: flex; gap: 1rem; align-items: center; }
  .pic { position: relative; border: 0; background: none; padding: 0; cursor: var(--cur-pointer, pointer); border-radius: 50%; display: inline-flex; }
  .pic:disabled { cursor: var(--cur-default, default); }
  .cam {
    position: absolute; right: -2px; bottom: -2px; width: 24px; height: 24px; border-radius: 50%;
    display: grid; place-items: center; background: var(--surface); border: 1px solid var(--btn-edge); color: var(--muted);
  }
  .name { flex: 1; display: grid; gap: 0.25rem; }
  .row { display: flex; gap: 0.4rem; }
  .row .field { flex: 1; }
  h4 { margin: 0.4rem 0 0; font-size: 0.9rem; }
  .areas { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.3rem; font-size: 0.9rem; }
  .areas li { display: flex; gap: 0.4rem; align-items: center; }
  .areas li.off { color: var(--muted); }
  .error { color: var(--danger); }
  .colors { display: grid; gap: 0.35rem; }
  .swatches { display: flex; flex-wrap: wrap; gap: 0.35rem; }
  .swatch {
    width: 24px; height: 24px; border-radius: 50%; border: 2px solid var(--surface); background: var(--c); color: #fff; padding: 0;
    display: grid; place-items: center; cursor: var(--cur-pointer, pointer); box-shadow: 0 0 0 1px var(--border);
  }
  .swatch.on { box-shadow: 0 0 0 2px var(--c); }
  .swatch:focus-visible { outline: none; box-shadow: var(--focus); }
</style>
