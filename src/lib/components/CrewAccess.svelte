<script lang="ts">
  // The producer's crew list on the sync server: invite people, set what
  // each may change, and hand out their personal links.
  import { onMount } from "svelte";
  import { api, errorText } from "$lib/api";
  import type { Access, Member, Present } from "$lib/types";
  import AccessPicker from "./AccessPicker.svelte";

  let { people }: { people: Present[] } = $props();

  let members = $state<Member[]>([]);
  let error = $state("");
  let copied = $state("");
  let draft = $state({ name: "", email: "" });
  let draftAccess = $state<Access>({ producer: false, script: false, breakdown: false, schedule: false });
  let confirmRemove = $state("");

  onMount(async () => {
    try {
      members = await api.members();
    } catch (e) {
      error = errorText(e);
    }
  });

  async function run(p: Promise<Member[]>) {
    try {
      members = await p;
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  async function invite(e: Event) {
    e.preventDefault();
    await run(api.invite(draft.name, draft.email, draftAccess));
    if (!error) {
      draft = { name: "", email: "" };
      draftAccess = { producer: false, script: false, breakdown: false, schedule: false };
    }
  }

  async function copy(m: Member) {
    try {
      await navigator.clipboard.writeText(m.link);
      copied = m.id;
      setTimeout(() => (copied = ""), 2000);
    } catch {
      error = "Couldn't copy. Select the link and copy it by hand.";
    }
  }

  const online = $derived(new Set(people.map((p) => p.member)));
</script>

<section class="crew">
  <h3>Your crew</h3>
  <p class="small muted">
    Each person gets their own link. Send it by text or email: on a phone it opens today's call sheet, and in the
    Pre-Pro Suite app it joins the production. Anyone with a link can sign in as that person, so keep links private.
  </p>
  <ul>
    {#each members as m (m.id)}
      <li>
        <div class="who">
          <strong>{m.name}</strong>
          {#if online.has(m.id)}<span class="on" title="Connected now">● online</span>{/if}
          {#if m.email}<span class="small muted">{m.email}</span>{/if}
        </div>
        <AccessPicker compact label="Access for {m.name}" value={m.access} onchange={(a) => run(api.updateMember(m.id, { access: a }))} />
        <label class="small alerts">
          <input type="checkbox" checked={m.alerts} disabled={!m.email} onchange={(e) => run(api.updateMember(m.id, { alerts: (e.currentTarget as HTMLInputElement).checked }))} />
          {m.email ? "Email alerts when the schedule changes" : "Add an email address to send this person alerts"}
        </label>
        <div class="row">
          <input class="field link" readonly value={m.link} aria-label="Invite link for {m.name}" onfocus={(e) => (e.currentTarget as HTMLInputElement).select()} />
          <button class="btn small" onclick={() => copy(m)}>{copied === m.id ? "Copied" : "Copy link"}</button>
          <button class="btn ghost small" title="Makes a new link; the old one stops working" onclick={() => run(api.newLink(m.id))}>New link</button>
          {#if confirmRemove === m.id}
            <button class="btn ghost small danger" onclick={() => { confirmRemove = ""; run(api.removeMember(m.id)); }}>Really remove?</button>
          {:else}
            <button class="btn ghost small" aria-label="Remove {m.name}" onclick={() => (confirmRemove = m.id)}>Remove</button>
          {/if}
        </div>
      </li>
    {/each}
  </ul>

  <form class="invite" onsubmit={invite}>
    <h4>Invite someone</h4>
    <div class="row">
      <input class="field" bind:value={draft.name} placeholder="Name, as on the crew list" aria-label="New person's name" />
      <input class="field" bind:value={draft.email} placeholder="Email (optional, for alerts)" aria-label="New person's email" type="email" />
    </div>
    <AccessPicker label="New person's access" value={draftAccess} onchange={(a) => (draftAccess = a)} />
    <div><button class="btn primary" disabled={!draft.name.trim()}>Add and make a link</button></div>
  </form>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</section>

<style>
  .crew { display: grid; gap: 0.6rem; }
  h3 { font-size: 1rem; margin: 0; }
  h4 { font-size: 0.92rem; margin: 0; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.6rem; }
  li { border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 0.6rem 0.75rem; display: grid; gap: 0.4rem; }
  .who { display: flex; gap: 0.6rem; align-items: baseline; flex-wrap: wrap; }
  .on { color: var(--good); font-size: 0.8rem; font-weight: 600; }
  .row { display: flex; gap: 0.4rem; flex-wrap: wrap; align-items: center; }
  .row .field { flex: 1 1 10rem; min-width: 0; }
  .link { font-size: 0.8rem; }
  .alerts { display: flex; gap: 0.35rem; align-items: center; }
  .invite { display: grid; gap: 0.5rem; border-top: 1px solid var(--border); padding-top: 0.7rem; }
  .danger { color: var(--danger); }
  .error { color: var(--danger); font-weight: 600; }
</style>
