<script lang="ts">
  import BreakdownSheet from "$lib/components/BreakdownSheet.svelte";
  import DepartmentList from "$lib/components/DepartmentList.svelte";
  import Home, { type Nav } from "$lib/components/Home.svelte";
  import Equipment from "$lib/components/Equipment.svelte";
  import ShotList from "$lib/components/ShotList.svelte";
  import CallSheets from "$lib/components/CallSheets.svelte";
  import People from "$lib/components/People.svelte";
  import Stripboard from "$lib/components/Stripboard.svelte";
  import ScriptView from "$lib/components/ScriptView.svelte";
  import Welcome from "$lib/components/Welcome.svelte";
  import type { ProjectSummary } from "$lib/types";

  let summary = $state<ProjectSummary | null>(null);
  let nav = $state<Nav | null>(null);
  const palette = $derived(summary?.categories.map((c) => c.category) ?? []);
</script>

{#if !summary}
  <Welcome onopen={(s) => (summary = s)} />
{:else if nav?.kind === "script"}
  {@const doc = nav.doc}
  <ScriptView {doc} {palette} onback={() => (nav = null)} onbreakdown={(sid) => (nav = { kind: "breakdown", doc, sid })} />
{:else if nav?.kind === "breakdown"}
  {@const doc = nav.doc}
  <BreakdownSheet {doc} {palette} sid={nav.sid ?? null} onback={() => (nav = { kind: "script", doc })} />
{:else if nav?.kind === "shot_list"}
  <ShotList onback={() => (nav = null)} />
{:else if nav?.kind === "equipment"}
  <Equipment {palette} onback={() => (nav = null)} />
{:else if nav?.kind === "people"}
  <People tab={nav.tab ?? "cast"} onback={() => (nav = null)} />
{:else if nav?.kind === "call_sheets"}
  <CallSheets onback={() => (nav = null)} onpeople={(tab) => (nav = { kind: "people", tab })} onstripboard={() => (nav = { kind: "stripboard" })} />
{:else if nav?.kind === "stripboard"}
  <Stripboard onback={() => (nav = null)} />
{:else if nav?.kind === "department"}
  <DepartmentList {palette} category={nav.category} onback={() => (nav = null)} />
{:else}
  <Home {summary} onclose={() => (summary = null)} onnav={(n) => (nav = n)} />
{/if}
