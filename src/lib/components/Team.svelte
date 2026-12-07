<script lang="ts">
  // The production's people as a team chart: the producer on top, the
  // director under them, then each department with its people. Each card
  // shows what that person can change. The producer clicks a card to change
  // someone's job or access, or to invite them.
  import { Check, Network, Plus, Send, Trash2, UserPlus } from "@lucide/svelte";
  import { onMount } from "svelte";
  import { api, errorText } from "$lib/api";
  import { AREAS, canEdit, withArea } from "$lib/access";
  import { refreshAvatars } from "$lib/comments.svelte";
  import { presence, remote } from "$lib/remote.svelte";
  import { ROLE_GROUPS, accessForRole, findRole } from "$lib/roles";
  import type { Access, CrewMember, Member } from "$lib/types";
  import Avatar from "./Avatar.svelte";
  import Modal from "./Modal.svelte";
  import Select from "./Select.svelte";

  let { onclose, onshare }: {
    onclose: () => void;
    /** Opens "Work together", to share the production first. */
    onshare: () => void;
  } = $props();

  /** One job held by one person: a card on the chart. */
  interface Card {
    key: string;
    name: string;
    role: string;
    department: string;
    crew: CrewMember | null;
    member: Member | null;
  }

  let crew = $state<CrewMember[]>([]);
  let members = $state<Member[]>([]);
  let shared = $state(false);
  let iProduce = $state(true);
  let error = $state("");
  let open = $state<Card | null>(null);
  let busy = $state(false);
  /** Picking who directs, from the empty director spot. */
  let pickDirector = $state(false);

  async function load() {
    try {
      const [c, s] = await Promise.all([api.crew(), api.serverStatus()]);
      crew = c;
      shared = !!s.url;
      iProduce = !s.url || !!s.access?.producer;
      members = shared && iProduce ? await api.members() : [];
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }
  onMount(() => void refreshAvatars());
  $effect(() => {
    void remote.settled;
    load();
  });

  const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
  const cards = $derived.by(() => {
    const out: Card[] = crew.map((c) => ({
      key: c.id, name: c.name, role: c.role, department: c.department || findRole(c.role)?.department || "Other",
      crew: c, member: members.find((m) => same(m.name, c.name)) ?? null,
    }));
    // People invited who aren't on the crew list yet.
    for (const m of members) {
      if (out.some((c) => c.member?.id === m.id)) continue;
      out.push({ key: m.id, name: m.name, role: m.role, department: findRole(m.role)?.department || "Other", crew: null, member: m });
    }
    return out;
  });
  const isRole = (c: Card, r: string) => same(c.role, r);
  const producers = $derived(cards.filter((c) => isRole(c, "Producer")));
  const directors = $derived(cards.filter((c) => isRole(c, "Director")));
  const departments = $derived.by(() => {
    const groups = new Map<string, Card[]>();
    for (const c of cards) {
      if (isRole(c, "Producer") || isRole(c, "Director")) continue;
      const list = groups.get(c.department) ?? [];
      list.push(c);
      groups.set(c.department, list);
    }
    const order = ROLE_GROUPS.map((g) => g.department);
    return [...groups.entries()].sort((a, b) => (order.indexOf(a[0]) + 1 || 99) - (order.indexOf(b[0]) + 1 || 99));
  });

  const online = (c: Card) => !!c.member && presence.people.some((p) => p.member === c.member!.id);
  /** What a card's person can change: their invite's access, or their job's starting access. */
  const accessOf = (c: Card): Access =>
    c.member?.access ?? (producers.some((p) => same(p.name, c.name)) ? accessForRole("Producer") : accessForRole(c.role));

  async function run(task: () => Promise<unknown>) {
    busy = true;
    try {
      await task();
      // The profile and other screens show jobs too.
      remote.settled++;
      await load();
      if (open) open = cards.find((c) => c.key === open!.key || (open!.member && c.member?.id === open!.member.id)) ?? null;
      error = "";
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  const setRole = (c: Card, role: string) =>
    run(async () => {
      const department = findRole(role)?.department ?? c.department;
      if (c.crew) await api.updateCrew(c.crew.id, { role, department });
      if (c.member) await api.updateMember(c.member.id, { role });
    });
  const setArea = (c: Card, area: (typeof AREAS)[number]["area"], on: boolean) =>
    run(() => api.updateMember(c.member!.id, { access: withArea(c.member!.access, area, on) }));
  const invite = (c: Card) => run(() => api.invite(c.name, c.crew?.email ?? "", c.role));
  /** Gives the same person another job: a second crew line with their contact details. */
  const addJob = (c: Card, role: string) =>
    run(() => api.addCrew({ name: c.name, role, department: findRole(role)?.department ?? "Other", phone: c.crew?.phone ?? "", email: c.crew?.email ?? "" }));
  const removeJob = (c: Card) =>
    run(async () => {
      await api.removeCrew(c.crew!.id);
      open = null;
    });
  /** Everyone on the crew list once, by name. */
  const people = $derived([...new Map(cards.filter((c) => c.crew).map((c) => [c.name.trim().toLowerCase(), c])).values()]);
  const jobsOf = (c: Card) => cards.filter((x) => x.crew && same(x.name, c.name));
  const roleOptions = ROLE_GROUPS.flatMap((g) => g.roles.map((r) => ({ value: r.role, label: `${r.role} (${g.department})` })));
</script>

{#snippet card(c: Card)}
  {@const a = accessOf(c)}
  <button class="person" class:faded={shared && !c.member} onclick={() => (open = c)} title={iProduce ? "Change job or access" : "See what they can change"}>
    <span class="pic"><Avatar name={c.name} size={40} />{#if online(c)}<span class="dot" title="Online now"></span>{/if}</span>
    <strong>{c.name}</strong>
    <span class="role">{c.role || "No job yet"}</span>
    <span class="chips">
      {#if a.producer}
        <span class="chip on">Everything</span>
      {:else}
        {@const mine = AREAS.filter((x) => canEdit(a, x.area))}
        {#each mine as x (x.area)}<span class="chip on">{x.label}</span>{:else}<span class="chip">View only</span>{/each}
      {/if}
    </span>
    {#if shared && !c.member}<span class="small muted">Not invited</span>{/if}
  </button>
{/snippet}

<Modal title="Team" icon={Network} huge {onclose}>
  {#if !crew.length && !members.length}
    <p class="muted">No one on the crew list yet. Add people under Cast, Crew, and Locations, or add your name on your profile.</p>
  {/if}
  <div class="chart">
    {#if producers.length}
      <div class="tier">{#each producers as c (c.key)}{@render card(c)}{/each}</div>
    {/if}
    {#if directors.length}
      <div class="link" aria-hidden="true"></div>
      <div class="tier">{#each directors as c (c.key)}{@render card(c)}{/each}</div>
    {:else if iProduce && people.length}
      <div class="link" aria-hidden="true"></div>
      <div class="tier">
        <button class="person empty" onclick={() => (pickDirector = true)} title="Pick who directs, yourself included">
          <span class="plus"><Plus size={20} aria-hidden="true" /></span>
          <strong>Add the director</strong>
          <span class="role">Director</span>
        </button>
      </div>
    {/if}
    {#if departments.length}
      <div class="link" aria-hidden="true"></div>
      <div class="depts">
        {#each departments as [dept, list] (dept)}
          <section class="dept">
            <h4>{dept}</h4>
            {#each list as c (c.key)}{@render card(c)}{/each}
          </section>
        {/each}
      </div>
    {/if}
  </div>
  {#if !shared}
    <p class="small muted note">Only you work on this production right now, so everyone's access shows what their job would start with. <button class="link-btn" onclick={onshare}>Share it with your crew</button> to give people their own access.</p>
  {/if}
  {#if error}<p class="small error" role="alert">{error}</p>{/if}
</Modal>

{#if open}
  {@const c = open}
  {@const a = accessOf(c)}
  <Modal title={c.name} icon={Network} onclose={() => (open = null)}>
    <div class="who"><Avatar name={c.name} size={48} /><div><strong>{c.name}</strong><p class="role">{c.role || "No job yet"}</p></div></div>
    {#if iProduce}
      <div class="field-row">
        <span class="small muted">Job</span>
        <Select label="Job" value={c.role} options={roleOptions} onchange={(v) => setRole(c, v)} />
      </div>
    {/if}
    <h4>Can Change</h4>
    {#if a.producer}
      <p class="small"><Check size={14} aria-hidden="true" /> Everything, including who else can change what.</p>
    {:else}
      <ul class="areas">
        {#each AREAS as x (x.area)}
          {@const on = canEdit(a, x.area)}
          <li>
            <label>
              <input type="checkbox" checked={on} disabled={!iProduce || !c.member || busy} onchange={(e) => setArea(c, x.area, (e.currentTarget as HTMLInputElement).checked)} />
              {x.label}
            </label>
          </li>
        {/each}
      </ul>
      <p class="small muted">Anyone can view everything and comment.</p>
    {/if}
    {#if iProduce && c.crew}
      <div class="field-row">
        <span class="small muted">Also works as</span>
        <Select label="Add another job" value="" placeholder="Add another job…"
          options={roleOptions.filter((o) => !jobsOf(c).some((x) => same(x.role, o.value)))} onchange={(v) => addJob(c, v)} />
      </div>
      {#if jobsOf(c).length > 1}
        <button class="btn ghost small" disabled={busy} onclick={() => removeJob(c)}><Trash2 size={15} aria-hidden="true" /> Remove the {c.role || "job"} job</button>
      {/if}
    {/if}
    {#if iProduce && !c.member}
      {#if shared}
        <button class="btn primary small" disabled={busy} onclick={() => invite(c)}><Send size={15} aria-hidden="true" /> Invite {c.name.split(" ")[0]}</button>
        <p class="small muted">They get their own link; their job sets what they start with.</p>
      {:else}
        <button class="btn small" onclick={() => { open = null; onshare(); }}><UserPlus size={15} aria-hidden="true" /> Share the production to invite them</button>
      {/if}
    {/if}
    {#if error}<p class="small error" role="alert">{error}</p>{/if}
  </Modal>
{/if}

{#if pickDirector}
  <Modal title="Add the Director" icon={Network} onclose={() => (pickDirector = false)}>
    <p class="small muted">Pick who directs. You can pick yourself.</p>
    <ul class="pick">
      {#each people as p (p.key)}
        <li>
          <button class="btn ghost" disabled={busy} onclick={async () => { await addJob(p, "Director"); pickDirector = false; }}>
            <Avatar name={p.name} size={28} /> {p.name} <span class="role">{jobsOf(p).map((x) => x.role).join(" · ")}</span>
          </button>
        </li>
      {/each}
    </ul>
    <p class="small muted">Someone new? Add them under Cast, Crew, and Locations first.</p>
  </Modal>
{/if}

<style>
  .chart { display: grid; justify-items: center; gap: 0; padding: 0.5rem 0 1rem; }
  .tier { display: flex; gap: 0.8rem; flex-wrap: wrap; justify-content: center; }
  .link { width: 2px; height: 1.4rem; background: var(--btn-edge); }
  .depts {
    display: grid; grid-template-columns: repeat(auto-fit, minmax(11.5rem, 1fr)); gap: 0.8rem; width: 100%;
    border-top: 2px solid var(--btn-edge); padding-top: 0.9rem;
  }
  .dept { display: grid; gap: 0.5rem; align-content: start; }
  .dept h4 { margin: 0; font-size: 0.75rem; letter-spacing: 0.08em; text-transform: uppercase; color: var(--muted); text-align: center; }
  h4 { margin: 0.3rem 0 0; font-size: 0.9rem; }
  .person {
    display: grid; justify-items: center; gap: 0.2rem; text-align: center; width: 11.5rem; padding: 0.7rem 0.6rem;
    background: var(--surface); border: 1px solid var(--btn-edge); border-radius: var(--radius-sm); cursor: pointer; font: inherit; color: inherit;
  }
  .dept .person { width: 100%; }
  .person:hover { border-color: var(--accent); box-shadow: var(--shadow); }
  .person.empty { border-style: dashed; color: var(--muted); }
  .plus { width: 40px; height: 40px; border-radius: 50%; display: grid; place-items: center; border: 1px dashed var(--btn-edge); }
  .pick { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.3rem; }
  .pick .btn { width: 100%; justify-content: start; display: flex; align-items: center; gap: 0.5rem; }
  .pick .role { margin-left: auto; }
  .person.faded { opacity: 0.6; border-style: dashed; }
  .pic { position: relative; display: inline-flex; }
  .dot { position: absolute; right: 0; bottom: 0; width: 11px; height: 11px; border-radius: 50%; background: var(--ok, #2f9e5b); border: 2px solid var(--surface); }
  .role { font-size: 0.68rem; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase; color: var(--muted); margin: 0; }
  .chips { display: flex; flex-wrap: wrap; gap: 0.2rem; justify-content: center; margin-top: 0.2rem; }
  .chip { font-size: 0.66rem; padding: 0.05rem 0.4rem; border-radius: 999px; border: 1px solid var(--btn-edge); color: var(--muted); }
  .chip.on { color: var(--accent); border-color: color-mix(in srgb, var(--accent) 45%, transparent); background: color-mix(in srgb, var(--accent) 8%, transparent); }
  .who { display: flex; gap: 0.7rem; align-items: center; }
  .field-row { display: grid; gap: 0.2rem; }
  .areas { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.3rem; }
  .areas label { display: flex; align-items: center; gap: 0.45rem; }
  .note { margin-top: 0.5rem; }
  .link-btn { background: none; border: 0; padding: 0; font: inherit; color: var(--accent); text-decoration: underline; cursor: pointer; }
  .error { color: var(--danger); }
</style>
