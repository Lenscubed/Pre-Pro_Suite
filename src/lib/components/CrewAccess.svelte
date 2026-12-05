<script lang="ts">
  // The producer's crew list on the sync server. People are invited by
  // their crew role, which sets what they can change; the producer can
  // still adjust any one person's access.
  import { onMount } from "svelte";
  import { api, errorText } from "$lib/api";
  import type { Access, CrewMember, Member, Present } from "$lib/types";
  import { accessForRole, describeAccess, findRole, sameAccess } from "$lib/roles";
  import AccessPicker from "./AccessPicker.svelte";
  import RolePicker from "./RolePicker.svelte";

  let { people }: { people: Present[] } = $props();

  let members = $state<Member[]>([]);
  let crewList = $state<CrewMember[]>([]);
  let error = $state("");
  let copied = $state("");
  let draft = $state({ name: "", email: "", role: "" });
  // Set only when the producer adjusts the role's access by hand.
  let draftAccess = $state<Access | null>(null);
  let adjusting = $state("");
  let confirmRemove = $state("");

  onMount(async () => {
    try {
      members = await api.members();
    } catch (e) {
      error = errorText(e);
    }
    // The crew list from the paperwork, to invite people already on it.
    crewList = await api.crew().catch(() => []);
  });

  async function run(p: Promise<Member[]>) {
    try {
      members = await p;
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  const draftStarts = $derived(draftAccess ?? accessForRole(draft.role));

  function setDraftRole(role: string) {
    draft.role = role;
    draftAccess = null;
  }

  // People on the crew list who don't have a link yet.
  const notInvited = $derived(
    crewList.filter((c) => c.name.trim() && !members.some((m) => m.name.trim().toLowerCase() === c.name.trim().toLowerCase())),
  );

  function fromCrewList(e: Event) {
    const c = crewList.find((x) => x.id === (e.currentTarget as HTMLSelectElement).value);
    (e.currentTarget as HTMLSelectElement).value = "";
    if (!c) return;
    draft = { name: c.name, email: c.email, role: findRole(c.role)?.role ?? c.role };
    draftAccess = null;
  }

  async function invite(e: Event) {
    e.preventDefault();
    await run(api.invite(draft.name, draft.email, draft.role, draftAccess ?? undefined));
    if (!error) {
      draft = { name: "", email: "", role: "" };
      draftAccess = null;
      adjusting = "";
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
        <div class="row">
          <RolePicker compact label="Role for {m.name}" value={m.role} onchange={(r) => run(api.updateMember(m.id, { role: r }))} />
        </div>
        <p class="small access-line">
          {describeAccess(m.access)}{#if !sameAccess(m.access, accessForRole(m.role))}<span class="muted"> (adjusted from the role)</span>{/if}
          <button class="link-btn" aria-expanded={adjusting === m.id} onclick={() => (adjusting = adjusting === m.id ? "" : m.id)}>
            {adjusting === m.id ? "Done" : "Adjust access"}
          </button>
        </p>
        {#if adjusting === m.id}
          <AccessPicker compact label="Access for {m.name}" value={m.access} onchange={(a) => run(api.updateMember(m.id, { access: a }))} />
          {#if !sameAccess(m.access, accessForRole(m.role))}
            <div><button class="btn ghost small" onclick={() => run(api.updateMember(m.id, { access: accessForRole(m.role) }))}>Use the role's access again</button></div>
          {/if}
        {/if}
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
    {#if notInvited.length}
      <select class="field" aria-label="Pick from your crew list" onchange={fromCrewList}>
        <option value="">Pick from your crew list…</option>
        {#each notInvited as c (c.id)}
          <option value={c.id}>{c.name}{c.role ? ` (${c.role})` : ""}</option>
        {/each}
      </select>
    {/if}
    <div class="row">
      <input class="field" bind:value={draft.name} placeholder="Name, as on the crew list" aria-label="New person's name" />
      <RolePicker label="New person's role" value={draft.role} onchange={setDraftRole} />
    </div>
    <input class="field" bind:value={draft.email} placeholder="Email (optional, for alerts)" aria-label="New person's email" type="email" />
    {#if findRole(draft.role)}<p class="small muted">{findRole(draft.role)?.explains}.</p>{/if}
    <p class="small access-line">
      {draft.role.trim() ? "Starts with:" : "Choose a role to set what they can change."}
      {#if draft.role.trim()}<strong>{describeAccess(draftStarts)}</strong>{/if}
      {#if draft.role.trim()}
        <button type="button" class="link-btn" aria-expanded={adjusting === "new"} onclick={() => (adjusting = adjusting === "new" ? "" : "new")}>
          {adjusting === "new" ? "Done" : "Adjust"}
        </button>
      {/if}
    </p>
    {#if adjusting === "new" && draft.role.trim()}
      <AccessPicker label="New person's access" value={draftStarts} onchange={(a) => (draftAccess = a)} />
    {/if}
    <div><button class="btn primary" disabled={!draft.name.trim() || !draft.role.trim()}>Add and make a link</button></div>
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
  .access-line { margin: 0; display: flex; gap: 0.4rem; flex-wrap: wrap; align-items: baseline; }
  .link-btn { background: none; border: 0; padding: 0; color: var(--accent); font: inherit; font-weight: 600; cursor: pointer; text-decoration: underline; }
  .error { color: var(--danger); font-weight: 600; }
</style>
