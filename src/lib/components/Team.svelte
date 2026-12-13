<script lang="ts">
  // The production's people as a team chart: the producer on top, the
  // director under them, then each department with its people. One card per
  // person, with every job they hold, placed at their highest spot; other
  // departments they work in say "Also here". Each card shows what that
  // person can change. The producer clicks a card to change someone's jobs
  // or access, or to invite them.
  import { Check, Copy, Network, Plus, Send, Trash2, UserPlus } from "@lucide/svelte";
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
  // A refusal shows for a few seconds, then clears itself.
  $effect(() => {
    if (!error) return;
    const shown = error;
    const t = setTimeout(() => error === shown && (error = ""), 6000);
    return () => clearTimeout(t);
  });
  /** The open person's key (their name, lowercased). */
  let openKey = $state<string | null>(null);
  let busy = $state(false);
  /** Picking who directs, from the empty director spot. */
  let pickDirector = $state(false);

  async function load() {
    try {
      const [c, s] = await Promise.all([api.crew(), api.serverStatus()]);
      crew = c;
      shared = !!s.url;
      iProduce = !s.url || !!s.access?.producer;
      // Crew see the team and what each person can change too (no links).
      members = shared ? await api.members().catch(() => []) : [];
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
  const order = ROLE_GROUPS.map((g) => g.department);
  const deptRank = (d: string) => order.indexOf(d) + 1 || 99;

  /** One person and every job they hold. */
  interface Person {
    key: string;
    name: string;
    jobs: Card[];
    member: Member | null;
    /** Where their card sits: "producer", "director", or a department. */
    home: string;
  }
  const people = $derived.by(() => {
    const by = new Map<string, Card[]>();
    for (const c of cards) {
      const k = c.name.trim().toLowerCase();
      by.set(k, [...(by.get(k) ?? []), c]);
    }
    return [...by.entries()].map(([key, jobs]): Person => {
      jobs.sort((a, b) => (isRole(b, "Producer") ? 1 : 0) - (isRole(a, "Producer") ? 1 : 0) || (isRole(b, "Director") ? 1 : 0) - (isRole(a, "Director") ? 1 : 0) || deptRank(a.department) - deptRank(b.department));
      const home = jobs.some((j) => isRole(j, "Producer")) ? "producer" : jobs.some((j) => isRole(j, "Director")) ? "director" : jobs[0].department;
      return { key, name: jobs[0].name, jobs, member: jobs.find((j) => j.member)?.member ?? null, home };
    });
  });
  const open = $derived(people.find((p) => p.key === openKey) ?? null);
  const producers = $derived(people.filter((p) => p.home === "producer"));
  const directors = $derived(people.filter((p) => p.home === "director"));
  /** Producers who also direct: a small "Also" card in the director row. */
  const alsoDirect = $derived(people.filter((p) => p.home === "producer" && p.jobs.some((j) => isRole(j, "Director"))));
  /** Only the jobs that belong to one spot on the chart: "producer", "director", or a department. */
  const jobsIn = (p: Person, spot: string) =>
    p.jobs
      .filter((j) =>
        spot === "producer" ? isRole(j, "Producer")
        : spot === "director" ? isRole(j, "Director")
        : j.department === spot && !isRole(j, "Producer") && !isRole(j, "Director"))
      .map((j) => j.role || "No job yet")
      .join(" · ") || roles(p);
  /** Each department: the people whose card sits there, and others who also work in it. */
  const departments = $derived.by(() => {
    const groups = new Map<string, { here: Person[]; also: Person[] }>();
    const at = (d: string) => groups.get(d) ?? groups.set(d, { here: [], also: [] }).get(d)!;
    for (const p of people) {
      if (p.home !== "producer" && p.home !== "director") at(p.home).here.push(p);
      for (const j of p.jobs) {
        if (isRole(j, "Producer") || isRole(j, "Director") || j.department === p.home) continue;
        const g = at(j.department);
        if (!g.also.includes(p)) g.also.push(p);
      }
    }
    return [...groups.entries()].sort((a, b) => deptRank(a[0]) - deptRank(b[0]));
  });

  const online = (p: Person) => !!p.member && presence.people.some((x) => x.member === p.member!.id);
  /** What a person can change: their invite's access, or what all their jobs start with together. */
  const accessOf = (p: Person): Access => {
    if (p.member) return p.member.access;
    if (p.jobs.some((j) => isRole(j, "Producer"))) return accessForRole("Producer");
    const each = p.jobs.map((j) => accessForRole(j.role));
    return AREAS.reduce((a, x) => withArea(a, x.area, each.some((e) => canEdit(e, x.area))), { ...each[0] });
  };
  /** Where someone is with working together: not invited, invited but not joined yet, or joined. */
  const stage = (p: Person): "none" | "invited" | "joined" => (!shared ? "joined" : !p.member ? "none" : p.member.joined || online(p) ? "joined" : "invited");
  let copied = $state("");
  async function copyLink(m: Member) {
    try {
      await navigator.clipboard.writeText(m.link);
      copied = m.id;
      setTimeout(() => copied === m.id && (copied = ""), 2500);
    } catch (e) {
      error = errorText(e);
    }
  }
  const roles = (p: Person) => p.jobs.map((j) => j.role || "No job yet").join(" · ");

  async function run(task: () => Promise<unknown>) {
    busy = true;
    try {
      await task();
      // The profile and other screens show jobs too.
      remote.settled++;
      await load();
      error = "";
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  /** Every production keeps a producer: the last one's job can't change or go. */
  const lastProducer = (c: Card) => isRole(c, "Producer") && cards.filter((x) => isRole(x, "Producer")).length <= 1;
  const KEEP = "Every production needs a producer. Make someone else the producer first, then change this job.";
  const setRole = (c: Card, role: string) =>
    run(async () => {
      if (lastProducer(c) && !same(role, "Producer")) throw new Error(KEEP);
      const department = findRole(role)?.department ?? c.department;
      if (c.crew) await api.updateCrew(c.crew.id, { role, department });
      if (c.member) await api.updateMember(c.member.id, { role });
    });
  const setArea = (p: Person, area: (typeof AREAS)[number]["area"], on: boolean) =>
    run(() => api.updateMember(p.member!.id, { access: withArea(p.member!.access, area, on) }));
  const invite = (p: Person) => {
    const first = p.jobs[0];
    return run(() => api.invite(p.name, p.jobs.find((j) => j.crew?.email)?.crew?.email ?? "", first.role));
  };
  /** Gives the same person another job: a second crew line with their contact details. */
  const addJob = (p: Person, role: string) => {
    const from = p.jobs.find((j) => j.crew)?.crew;
    return run(async () => {
      // Someone invited who isn't on the crew list yet: their first job goes
      // on the list too, or the new line would take its place on the chart.
      if (!from && p.member?.role.trim()) {
        const r = p.member.role;
        await api.addCrew({ name: p.name, role: r, department: findRole(r)?.department ?? "Other", phone: "", email: p.member.email ?? "" });
      }
      await api.addCrew({ name: p.name, role, department: findRole(role)?.department ?? "Other", phone: from?.phone ?? "", email: from?.email ?? p.member?.email ?? "" });
    });
  };
  const removeJob = (c: Card) =>
    run(async () => {
      if (lastProducer(c)) throw new Error(KEEP);
      await api.removeCrew(c.crew!.id);
    });
  /** A production left with no producer: whoever is here takes the job back. */
  const makeMeProducer = () =>
    run(async () => {
      const me = await api.me(presence.me || undefined);
      if (!me) throw new Error("Add your name on your profile first (top right of Production Home).");
      await api.addCrew({ name: me.name, role: "Producer", department: "Production", phone: "", email: "" });
    });
  /** People on the crew list, who can be picked as director. */
  const onCrew = $derived(people.filter((p) => p.jobs.some((j) => j.crew)));
  const roleOptions = ROLE_GROUPS.flatMap((g) => g.roles.map((r) => ({ value: r.role, label: `${r.role} (${g.department})` })));
</script>

{#snippet card(p: Person, label: string)}
  {@const a = accessOf(p)}
  {@const st = stage(p)}
  <button class="person" class:faded={st === "none"} class:invited={st === "invited"} onclick={() => (openKey = p.key)} title={iProduce ? "Change jobs or access" : "See what they can change"}>
    <span class="pic"><Avatar name={p.name} size={40} />{#if online(p)}<span class="dot" title="Online now"></span>{/if}</span>
    <strong>{p.name}</strong>
    <span class="role">{label}</span>
    <span class="chips">
      {#if a.producer}
        <span class="chip on">Everything</span>
      {:else}
        {@const mine = AREAS.filter((x) => canEdit(a, x.area))}
        {#each mine as x (x.area)}<span class="chip on">{x.label}</span>{:else}<span class="chip">View only</span>{/each}
      {/if}
    </span>
    {#if st === "none"}<span class="small muted">Not invited yet</span>{:else if st === "invited"}<span class="state small">Invited · not joined yet</span>{/if}
  </button>
{/snippet}

{#snippet mini(p: Person, label: string)}
  <button class="person mini" onclick={() => (openKey = p.key)} title="{p.name} also works here. Their main card is higher up.">
    <span class="pic"><Avatar name={p.name} size={28} />{#if online(p)}<span class="dot" title="Online now"></span>{/if}</span>
    <span class="mini-who">
      <strong>{p.name}</strong>
      <span class="role">{label}</span>
    </span>
    <span class="tag">Also</span>
  </button>
{/snippet}

<Modal title="Team" icon={Network} huge {onclose}>
  {#if !crew.length && !members.length}
    <p class="muted">No one on the crew list yet. Add people under Cast, Crew, and Locations, or add your name on your profile.</p>
  {/if}
  <div class="chart">
    {#if producers.length}
      <div class="tier">{#each producers as c (c.key)}{@render card(c, jobsIn(c, "producer"))}{/each}</div>
    {:else if iProduce}
      <div class="tier">
        <button class="person empty" onclick={makeMeProducer} disabled={busy} title="Every production needs a producer">
          <span class="plus"><Plus size={20} aria-hidden="true" /></span>
          <strong>Make me the producer</strong>
          <span class="role">No one is the producer</span>
        </button>
      </div>
    {/if}
    {#if directors.length || alsoDirect.length}
      {#if producers.length}<div class="link" aria-hidden="true"></div>{/if}
      <div class="tier">
        {#each directors as c (c.key)}{@render card(c, jobsIn(c, "director"))}{/each}
        {#each alsoDirect as c (c.key)}<div class="also-slot">{@render mini(c, jobsIn(c, "director"))}</div>{/each}
      </div>
    {:else if iProduce && onCrew.length}
      {#if producers.length}<div class="link" aria-hidden="true"></div>{/if}
      <div class="tier">
        <button class="person empty" onclick={() => (pickDirector = true)} title="Pick who directs, yourself included">
          <span class="plus"><Plus size={20} aria-hidden="true" /></span>
          <strong>Add the director</strong>
          <span class="role">Director</span>
        </button>
      </div>
    {/if}
    {#if departments.length}
      {#if producers.length || directors.length || alsoDirect.length}<div class="link" aria-hidden="true"></div>{/if}
      <div class="depts">
        {#each departments as [dept, g] (dept)}
          <section class="dept">
            <h4>{dept}</h4>
            {#each g.here as c (c.key)}{@render card(c, jobsIn(c, dept))}{/each}
            {#each g.also as p (p.key)}{@render mini(p, jobsIn(p, dept))}{/each}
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
  {@const p = open}
  {@const a = accessOf(p)}
  <Modal title={p.name} icon={Network} onclose={() => (openKey = null)}>
    <div class="who"><Avatar name={p.name} size={48} /><div><strong>{p.name}</strong><p class="role">{roles(p)}</p></div></div>
    {#if iProduce}
      <h4>{p.jobs.length > 1 ? "Jobs" : "Job"}</h4>
      <ul class="jobs">
        {#each p.jobs as j (j.key)}
          <li>
            <Select label="Job" value={j.role} options={roleOptions} onchange={(v) => setRole(j, v)} />
            {#if p.jobs.length > 1 && j.crew}
              <button class="btn ghost small icon-only" disabled={busy} onclick={() => removeJob(j)} aria-label="Remove the {j.role} job" title="Remove this job"><Trash2 size={15} /></button>
            {/if}
          </li>
        {/each}
      </ul>
      {#if p.jobs.length}
        <Select label="Add another job" value="" placeholder="+ Add another job"
          options={roleOptions.filter((o) => !p.jobs.some((x) => same(x.role, o.value)))} onchange={(v) => addJob(p, v)} />
      {/if}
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
              <input type="checkbox" checked={on} disabled={!iProduce || !p.member || busy} onchange={(e) => setArea(p, x.area, (e.currentTarget as HTMLInputElement).checked)} />
              {x.label}
            </label>
          </li>
        {/each}
      </ul>
      <p class="small muted">Anyone can view everything and comment.</p>
    {/if}
    {#if iProduce && p.member && stage(p) === "invited"}
      <p class="small">Invited, but hasn't opened their link yet. Send it to them again if it got lost.</p>
      <button class="btn small" onclick={() => copyLink(p.member!)}><Copy size={15} aria-hidden="true" /> {copied === p.member.id ? "Link copied" : "Copy their invite link"}</button>
    {/if}
    {#if iProduce && !p.member}
      {#if shared}
        <button class="btn primary small" disabled={busy} onclick={() => invite(p)}><Send size={15} aria-hidden="true" /> Invite {p.name.split(" ")[0]}</button>
        <p class="small muted">They get their own link; their jobs set what they start with.</p>
      {:else}
        <button class="btn small" onclick={() => { openKey = null; onshare(); }}><UserPlus size={15} aria-hidden="true" /> Share the production to invite them</button>
      {/if}
    {/if}
    {#if error}<p class="small error" role="alert">{error}</p>{/if}
  </Modal>
{/if}

{#if pickDirector}
  <Modal title="Add the Director" icon={Network} onclose={() => (pickDirector = false)}>
    <p class="small muted">Pick who directs. You can pick yourself.</p>
    <ul class="pick">
      {#each onCrew as p (p.key)}
        <li>
          <button class="btn ghost" disabled={busy} onclick={async () => { await addJob(p, "Director"); pickDirector = false; }}>
            <Avatar name={p.name} size={28} /> {p.name} <span class="role">{roles(p)}</span>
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
    background: var(--surface); border: 1px solid var(--btn-edge); border-radius: var(--radius-sm); cursor: var(--cur-pointer, pointer); font: inherit; color: inherit;
  }
  .dept .person { width: 100%; }
  .person:hover { border-color: var(--accent); box-shadow: var(--shadow); }
  .person.empty { border-style: dashed; color: var(--muted); }
  .plus { width: 40px; height: 40px; border-radius: 50%; display: grid; place-items: center; border: 1px dashed var(--btn-edge); }
  .pick { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.3rem; }
  .pick .btn { width: 100%; justify-content: start; display: flex; align-items: center; gap: 0.5rem; }
  .pick .role { margin-left: auto; }
  .person.faded { opacity: 0.6; border-style: dashed; }
  .person.invited { border-style: dashed; border-color: var(--accent); }
  .person .state { color: var(--accent); font-weight: 600; }
  .pic { position: relative; display: inline-flex; }
  .dot { position: absolute; right: 0; bottom: 0; width: 11px; height: 11px; border-radius: 50%; background: var(--ok, #2f9e5b); border: 2px solid var(--surface); }
  .role { font-size: 0.68rem; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase; color: var(--muted); margin: 0; }
  .chips { display: flex; flex-wrap: wrap; gap: 0.2rem; justify-content: center; margin-top: 0.2rem; }
  .chip { font-size: 0.66rem; padding: 0.05rem 0.4rem; border-radius: 999px; border: 1px solid var(--btn-edge); color: var(--muted); }
  .chip.on { color: var(--accent); border-color: color-mix(in srgb, var(--accent) 45%, transparent); background: color-mix(in srgb, var(--accent) 8%, transparent); }
  .who { display: flex; gap: 0.7rem; align-items: center; }
  .areas { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.3rem; }
  .areas label { display: flex; align-items: center; gap: 0.45rem; }
  .note { margin-top: 0.5rem; }
  .also-slot { width: 11.5rem; align-self: center; }
  .also-slot .person.mini { width: 100%; }
  .person.mini { display: flex; align-items: center; gap: 0.55rem; text-align: left; padding: 0.45rem 0.6rem; }
  .mini-who { display: grid; min-width: 0; flex: 1; }
  .mini-who strong { font-size: 0.88rem; overflow-wrap: anywhere; }
  .tag { font-size: 0.62rem; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; color: var(--muted); border: 1px solid var(--btn-edge); border-radius: 999px; padding: 0.05rem 0.4rem; }
  .jobs { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.3rem; }
  .jobs li { display: flex; gap: 0.3rem; align-items: center; }
  .jobs li :global(.select), .jobs li :global(button:first-child) { flex: 1; }
  .link-btn { background: none; border: 0; padding: 0; font: inherit; color: var(--accent); text-decoration: underline; cursor: var(--cur-pointer, pointer); }
  .error { color: var(--danger); }
</style>
