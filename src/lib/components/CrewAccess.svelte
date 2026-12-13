<script lang="ts">
  import Select from "./Select.svelte";
  // The producer's crew list on the sync server. People are invited by
  // their crew role, which sets what they can change; the producer can
  // still adjust any one person's access.
  import { onMount } from "svelte";
  import { api, errorText } from "$lib/api";
  import type { Access, CrewMember, Member, Present } from "$lib/types";
  import { accessForRole, findRole, sameAccess } from "$lib/roles";
  import { Check, Link, Mail, SlidersHorizontal, UserPlus } from "@lucide/svelte";
  import AccessPicker from "./AccessPicker.svelte";
  import MailAlerts from "./MailAlerts.svelte";
  import Modal from "./Modal.svelte";
  import RolePicker from "./RolePicker.svelte";

  let { people }: { people: Present[] } = $props();

  let members = $state<Member[]>([]);
  let crewList = $state<CrewMember[]>([]);
  let error = $state("");
  // A refusal shows for a few seconds, then clears itself.
  $effect(() => {
    if (!error) return;
    const shown = error;
    const t = setTimeout(() => error === shown && (error = ""), 6000);
    return () => clearTimeout(t);
  });
  let copied = $state("");
  let draft = $state({ name: "", email: "", role: "" });
  // Set only when the producer adjusts the role's access by hand.
  let draftAccess = $state<Access | null>(null);
  let confirmRemove = $state("");
  let inviting = $state(false);
  let mailOpen = $state(false);
  /** The host's Tailscale address, for crew in other places. */
  let tailscale = $state<string | null>(null);
  /** A member's link through Tailscale instead of the Wi-Fi. */
  const viaTailscale = (link: string) => (tailscale ? link.replace(/^https?:\/\/[^/]+/, tailscale) : "");
  /** Email alerts are set up, so invites can be emailed. */
  let mailOn = $state(false);
  /** Asked each time: email this person their link. */
  let emailLink = $state(true);
  let note = $state("");
  /** The person whose settings are open. */
  let editing = $state("");
  const person = $derived(members.find((m) => m.id === editing));

  onMount(async () => {
    try {
      members = await api.members();
    } catch (e) {
      error = errorText(e);
    }
    // The crew list from the paperwork, to invite people already on it.
    crewList = await api.crew().catch(() => []);
    mailOn = !!(await api.getMail().catch(() => null));
    tailscale = (await api.serverStatus().catch(() => null))?.hosting?.tailscale ?? null;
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

  function fromCrewList(id: string) {
    const c = crewList.find((x) => x.id === id);
    if (!c) return;
    draft = { name: c.name, email: c.email, role: findRole(c.role)?.role ?? c.role };
    draftAccess = null;
  }

  async function invite(e: Event) {
    e.preventDefault();
    await run(api.invite(draft.name, draft.email, draft.role, draftAccess ?? undefined));
    if (!error) {
      const added = members.find((m) => m.name.trim().toLowerCase() === draft.name.trim().toLowerCase());
      const mail = mailOn && emailLink && !!draft.email.trim();
      draft = { name: "", email: "", role: "" };
      draftAccess = null;
      inviting = false;
      if (added) {
        copy(added);
        if (mail) {
          note = `Emailing ${added.name}…`;
          api.sendInvite(added.id).then((m) => (note = m), (e) => (error = errorText(e)));
        }
      }
    }
  }

  async function copy(m: Member, link = m.link, mark = m.id) {
    try {
      await navigator.clipboard.writeText(link);
      copied = mark;
      setTimeout(() => (copied = ""), 2000);
    } catch {
      error = "Couldn't copy. Select the link and copy it by hand.";
    }
  }

  const online = $derived(new Set(people.map((p) => p.member)));
</script>

<section class="crew">
  <div class="head">
    <h3>Crew <span class="muted small">{members.length}</span></h3>
    <button class="btn ghost small" onclick={() => (mailOpen = true)}><Mail size={15} aria-hidden="true" /> Email alerts</button>
    <button class="btn primary small" onclick={() => (inviting = true)}><UserPlus size={15} aria-hidden="true" /> Invite</button>
  </div>
  {#if members.length === 0}
    <p class="small muted empty">No one yet. Invite people and send them their link.</p>
  {:else}
    <ul>
      {#each members as m (m.id)}
        <li>
          <span class="avatar" class:online={online.has(m.id)} title={online.has(m.id) ? "Online now" : ""} aria-hidden="true">{m.name.slice(0, 1).toUpperCase()}</span>
          <span class="who">
            <strong>{m.name}</strong>
            <span class="small muted">{m.role || "No role"}{online.has(m.id) ? " · online" : ""}</span>
          </span>
          <button class="btn ghost small icon-btn" title="Copy {m.name}'s invite link" aria-label="Copy {m.name}'s invite link" onclick={() => copy(m)}>
            {#if copied === m.id}<Check size={16} />{:else}<Link size={16} />{/if}
          </button>
          <button class="btn ghost small icon-btn" title="Role, access, and link" aria-label="Settings for {m.name}" onclick={() => { editing = m.id; confirmRemove = ""; }}>
            <SlidersHorizontal size={16} />
          </button>
        </li>
      {/each}
    </ul>
    <p class="small muted">Each person has their own link. On a phone it opens their call sheet; on a computer it shows how to install the app and join. Keep links private.</p>
    {#if tailscale}<p class="small muted">Crew in other places: open a person and copy their Tailscale link instead.</p>{/if}
  {/if}
  {#if note && !error}<p class="small muted" role="status">{note}</p>{/if}
  {#if error && !inviting && !person}<p class="error" role="alert">{error}</p>{/if}
</section>

{#if inviting}
  <Modal title="Invite Someone" icon={UserPlus} onclose={() => { inviting = false; error = ""; }}>
    <form class="invite" onsubmit={invite}>
      {#if notInvited.length}
        <Select value="" label="Pick from your crew list" placeholder="From your crew list…"
          options={notInvited.map((c) => ({ value: c.id, label: `${c.name}${c.role ? ` (${c.role})` : ""}` }))} onchange={fromCrewList} />
      {/if}
      <input class="field" bind:value={draft.name} placeholder="Name" aria-label="New person's name" />
      <RolePicker label="New person's role" value={draft.role} onchange={setDraftRole} />
      <input class="field" bind:value={draft.email} placeholder="Email (optional, for alerts)" aria-label="New person's email" type="email" />
      {#if mailOn && draft.email.trim()}
        <label class="small alerts"><input type="checkbox" bind:checked={emailLink} /> Email them their link</label>
      {/if}
      {#if draft.role.trim()}
        <p class="small label">What they can change</p>
        <AccessPicker compact label="New person's access" value={draftStarts} onchange={(x) => (draftAccess = x)} />
      {/if}
      <div><button class="btn primary" disabled={!draft.name.trim() || !draft.role.trim()}>{mailOn && emailLink && draft.email.trim() ? "Invite, email, and copy link" : "Invite and copy link"}</button></div>
    </form>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </Modal>
{/if}

{#if person}
  {@const m = person}
  <Modal title={m.name} icon={SlidersHorizontal} onclose={() => { editing = ""; error = ""; }}>
    <label class="small field-label">Role
      <RolePicker compact label="Role for {m.name}" value={m.role} onchange={(r) => run(api.updateMember(m.id, { role: r }))} />
    </label>
    <p class="small label">What they can change{#if !sameAccess(m.access, accessForRole(m.role))} <span class="muted">(changed from the role's)</span>{/if}</p>
    <AccessPicker compact label="Access for {m.name}" value={m.access} onchange={(x) => run(api.updateMember(m.id, { access: x }))} />
    {#if !sameAccess(m.access, accessForRole(m.role))}
      <div><button class="btn ghost small" onclick={() => run(api.updateMember(m.id, { access: accessForRole(m.role) }))}>Reset to the role's access</button></div>
    {/if}
    <label class="small alerts">
      <input type="checkbox" checked={m.alerts} disabled={!m.email} onchange={(e) => run(api.updateMember(m.id, { alerts: (e.currentTarget as HTMLInputElement).checked }))} />
      {m.email ? `Email alerts to ${m.email}` : "No email, so no alerts"}
    </label>
    <p class="small label">{tailscale ? "Link on this Wi-Fi" : "Invite link"}</p>
    <div class="row">
      <input class="field link" readonly value={m.link} aria-label="Invite link for {m.name}" onfocus={(e) => (e.currentTarget as HTMLInputElement).select()} />
      <button class="btn small" onclick={() => copy(m)}>{copied === m.id ? "Copied" : "Copy"}</button>
    </div>
    {#if tailscale}
      <p class="small label">Link through Tailscale <span class="muted">(crew in other places; they need Tailscale too)</span></p>
      <div class="row">
        <input class="field link" readonly value={viaTailscale(m.link)} aria-label="Tailscale link for {m.name}" onfocus={(e) => (e.currentTarget as HTMLInputElement).select()} />
        <button class="btn small" onclick={() => copy(m, viaTailscale(m.link), `${m.id}:ts`)}>{copied === `${m.id}:ts` ? "Copied" : "Copy"}</button>
      </div>
    {/if}
    <div class="row end">
      <button class="btn ghost small" title="The old link stops working" onclick={() => run(api.newLink(m.id))}>New link</button>
      {#if confirmRemove === m.id}
        <button class="btn ghost small danger" onclick={() => { confirmRemove = ""; editing = ""; run(api.removeMember(m.id)); }}>Really remove?</button>
      {:else}
        <button class="btn ghost small danger" onclick={() => (confirmRemove = m.id)}>Remove</button>
      {/if}
    </div>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </Modal>
{/if}

{#if mailOpen}
  <Modal title="Email Alerts" icon={Mail} onclose={() => (mailOpen = false)}>
    <MailAlerts />
  </Modal>
{/if}

<style>
  .crew { display: grid; gap: 0.6rem; }
  .head { display: flex; gap: 0.4rem; align-items: center; }
  .head h3 { flex: 1; }
  h3 { font-size: 1rem; margin: 0; }
  .head .btn { display: inline-flex; align-items: center; gap: 0.3rem; }
  .empty { margin: 0; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; border: 1px solid var(--border); border-radius: var(--radius-sm); }
  li { display: flex; gap: 0.6rem; align-items: center; padding: 0.45rem 0.6rem; }
  li + li { border-top: 1px solid var(--border); }
  .who { flex: 1; display: grid; min-width: 0; }
  .avatar { width: 1.8rem; height: 1.8rem; border-radius: 50%; background: var(--surface-2); color: var(--ink-2); display: grid; place-items: center; font-size: 0.8rem; font-weight: 700; flex: none; box-shadow: 0 0 0 2px transparent; }
  .avatar.online { box-shadow: 0 0 0 2px var(--good); }
  .icon-btn { padding: 0.3rem; display: grid; place-items: center; }
  .row { display: flex; gap: 0.4rem; flex-wrap: wrap; align-items: center; }
  .row.end { justify-content: flex-end; }
  .row .field { flex: 1 1 10rem; min-width: 0; }
  .link { font-size: 0.8rem; }
  .field-label { display: grid; gap: 0.25rem; font-weight: 600; }
  .label { margin: 0.2rem 0 0; font-weight: 600; }
  .alerts { display: flex; gap: 0.35rem; align-items: center; }
  .invite { display: grid; gap: 0.5rem; }
  .danger { color: var(--danger); }
  .error { color: var(--danger); font-weight: 600; }
</style>
