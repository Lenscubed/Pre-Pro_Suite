<script lang="ts">
  // For the producer: someone on the same Wi-Fi asked to join. Pick who
  // they are on the team chart (or a new person and their job, which sets
  // what they can change) and let them in, or not.
  import { DoorOpen } from "@lucide/svelte";
  import { onMount } from "svelte";
  import { api, errorText, inDesktopApp } from "$lib/api";
  import { presence, refreshPresence, remote } from "$lib/remote.svelte";
  import { ROLE_GROUPS } from "$lib/roles";
  import type { CrewMember, Member } from "$lib/types";
  import Avatar from "./Avatar.svelte";
  import Select from "./Select.svelte";

  let crew = $state<CrewMember[]>([]);
  let members = $state<Member[]>([]);
  let roles = $state<Record<string, string>>({});
  /** Who each request is on the chart: a name, or "" for a new person. */
  let who = $state<Record<string, string>>({});
  let busy = $state(false);
  let error = $state("");

  onMount(() => {
    void refreshPresence();
    // The browser preview has no status events; look now and then.
    if (inDesktopApp) return;
    const t = setInterval(refreshPresence, 3000);
    return () => clearInterval(t);
  });
  $effect(() => {
    void remote.settled;
    if (presence.knocks.length) {
      api.crew().then((c) => (crew = c), () => {});
      api.members().then((m) => (members = m), () => {});
    }
  });

  const roleOptions = ROLE_GROUPS.flatMap((g) => g.roles.map((r) => ({ value: r.role, label: `${r.role} (${g.department})` })));
  const norm = (n: string) => n.trim().split(/\s+/).join(" ").toLowerCase();
  /** Everyone on the team chart: invited people and the crew list, once each. */
  const team = $derived.by(() => {
    const out: { name: string; role: string; joined: boolean }[] = [];
    for (const m of members) out.push({ name: m.name, role: m.role, joined: !!m.joined });
    for (const c of crew) if (c.name.trim() && !out.some((o) => norm(o.name) === norm(c.name))) out.push({ name: c.name.trim(), role: c.role, joined: false });
    return out;
  });
  /** A team name that fits what they typed: the same, or the same first name when only one does. */
  function guess(asked: string): string {
    const exact = team.find((t) => norm(t.name) === norm(asked));
    if (exact) return exact.name;
    const first = team.filter((t) => !t.joined && norm(t.name).split(" ")[0] === norm(asked).split(" ")[0]);
    return first.length === 1 ? first[0].name : "";
  }
  const whoFor = (id: string, asked: string) => who[id] ?? guess(asked);
  const onTeam = (name: string) => team.find((t) => norm(t.name) === norm(name));
  /** Their job on the chart when they're on it, else what was picked. */
  const roleFor = (id: string, asked: string) => roles[id] ?? onTeam(whoFor(id, asked))?.role ?? "";

  async function answer(id: string, role: string | null, person: string | null = null) {
    busy = true;
    try {
      await api.answerKnock(id, role, person);
      error = "";
      await refreshPresence();
      remote.settled++;
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

{#if presence.knocks.length}
  <aside class="knocks" aria-label="People asking to join">
    {#each presence.knocks as k (k.id)}
      {@const role = roleFor(k.id, k.name)}
      {@const as = whoFor(k.id, k.name)}
      <div class="card knock" role="alertdialog" aria-label="{k.name} wants to join">
        <div class="who">
          <span class="door"><DoorOpen size={16} aria-hidden="true" /></span>
          <Avatar name={k.name} size={34} />
          <p><strong>{k.name}</strong> wants to join from this Wi-Fi.</p>
        </div>
        {#if team.length}
          <Select label="Who they are" value={as} options={[
            { value: "", label: `Someone new: ${k.name}` },
            ...team.map((t) => ({ value: t.name, label: `${t.name}${t.role ? ` (${t.role})` : ""}${t.joined ? " · already joined" : ""}` })),
          ]} onchange={(v) => (who[k.id] = v)} />
        {/if}
        {#if !as || !onTeam(as)?.role}
          <Select label="Their job" value={role} placeholder="Pick their job…" options={roleOptions} onchange={(v) => (roles[k.id] = v)} />
        {/if}
        {#if as && onTeam(as)?.joined}<p class="small muted">{as} already joined on another computer. Letting them in adds this computer too.</p>{/if}
        <div class="acts">
          <button class="btn ghost small" disabled={busy} onclick={() => answer(k.id, null)}>Not now</button>
          <button class="btn primary small" disabled={busy || !role} onclick={() => answer(k.id, role, as || null)} title={role ? "" : "Pick their job first; it sets what they can change"}>{as ? `Let in as ${as.split(" ")[0]}` : "Let in"}</button>
        </div>
      </div>
    {/each}
    {#if error}<p class="small error" role="alert">{error}</p>{/if}
  </aside>
{/if}

<style>
  .knocks { position: fixed; left: 1rem; bottom: 1rem; z-index: 30; display: grid; gap: 0.5rem; width: min(22rem, calc(100vw - 2rem)); }
  .knock { padding: 0.8rem 0.9rem; display: grid; gap: 0.55rem; box-shadow: var(--shadow-lift); border-color: var(--accent); }
  .who { display: flex; align-items: center; gap: 0.5rem; }
  .who p { margin: 0; line-height: 1.3; }
  .door { color: var(--accent); display: inline-flex; }
  .acts { display: flex; justify-content: flex-end; gap: 0.4rem; }
  .error { color: var(--danger); background: var(--surface); padding: 0.3rem 0.5rem; border-radius: var(--radius-sm); }
</style>
