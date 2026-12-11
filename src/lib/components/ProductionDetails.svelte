<script lang="ts">
  // Production details: the company and production office printed at the
  // top of call sheets and the contact sheet. Key contacts aren't typed here;
  // they come from the crew list by role.
  import { Building2, Settings } from "@lucide/svelte";
  import { api, errorText } from "$lib/api";
  import type { KeyContact, ProductionInfo } from "$lib/types";
  import { contactWarning } from "$lib/contactCheck";
  import Modal from "./Modal.svelte";
  import Select from "./Select.svelte";
  import { deviceTimeZone, timeZoneOptions } from "$lib/geo";
  import { onMount } from "svelte";

  let { iconOnly = false, first = false, bare = false, ondone }: {
    /** No button: opens on mount (from Settings), calls ondone when closed. */
    bare?: boolean;
    ondone?: () => void;
    /** A gear button, for the Home top bar. */
    iconOnly?: boolean;
    /** Opens right away, as the optional second step of a new production. */
    first?: boolean;
  } = $props();

  let open = $state(false);
  function close() {
    open = false;
    ondone?.();
  }
  onMount(() => {
    if (bare) void show();
  });
  let welcoming = $state(false);
  $effect(() => {
    if (first) {
      welcoming = true;
      void show();
    }
  });
  let info = $state<ProductionInfo>({ company: "", address: "", phone: "", email: "", icon: "", color: "", banner: "", photo: "", wallpaper: "", time_zone: "", board_style: "" });
  let keys = $state<KeyContact[]>([]);
  let error = $state("");

  async function show() {
    open = true;
    error = "";
    try {
      info = await api.productionInfo();
      keys = await keyContacts();
    } catch (e) {
      error = errorText(e);
    }
  }

  // The same picks the call sheet makes, so people see what will print.
  const KEY_ROLES = ["Producer", "Director", "Production manager", "1st assistant director", "Location manager"];
  async function keyContacts(): Promise<KeyContact[]> {
    const crew = await api.crew();
    return KEY_ROLES.flatMap((role) => {
      const m = crew.find((c) => c.role.trim().toLowerCase() === role.toLowerCase() && c.name);
      return m ? [{ role: m.role, name: m.name, phone: m.phone }] : [];
    });
  }

  async function save(field: keyof ProductionInfo, value: string) {
    if (value.trim() === info[field]) return;
    try {
      info = await api.updateProductionInfo({ [field]: value });
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  const fields: { key: keyof ProductionInfo; label: string; placeholder: string }[] = [
    { key: "company", label: "Company", placeholder: "Production company, school, or crew name" },
    { key: "address", label: "Office address", placeholder: "Where paperwork and questions go" },
    { key: "phone", label: "Office phone", placeholder: "Phone" },
    { key: "email", label: "Office email", placeholder: "Email" },
  ];
  /** Every zone, with this computer's on top as a quick pick. */
  const zones = $derived.by(() => {
    const all = timeZoneOptions();
    const mine = deviceTimeZone();
    const here = all.find((z) => z.value === mine);
    const kept = info.time_zone && !all.some((z) => z.value === info.time_zone) ? [{ value: info.time_zone, label: info.time_zone.replace(/_/g, " "), group: "Other" }] : [];
    return [...(here ? [{ ...here, label: `${here.label}, this computer`, group: "This Computer" }] : []), ...kept, ...all];
  });
</script>

{#if bare}<!-- opened from Settings -->
{:else if iconOnly}
  <button class="btn icon-only" onclick={() => { welcoming = false; void show(); }} title="Production details" aria-label="Production details">
    <Settings size={17} aria-hidden="true" />
  </button>
{:else}
  <button class="btn" onclick={() => { welcoming = false; void show(); }} title="Company and production office, printed at the top of call sheets">
    <Building2 size={16} aria-hidden="true" /> Production details
  </button>
{/if}

{#if open}
  <Modal title={welcoming ? "Add Production Details?" : "Production Details"} icon={Building2} onclose={close}>
    {#if welcoming}
      <p class="small muted">Optional, and you can change them any time in Settings on Home. They print at the top of call sheets and the contact sheet.</p>
    {:else}
      <p class="small muted">Printed at the top of call sheets and the contact sheet. All optional.</p>
    {/if}
    <div class="form">
      {#each fields as f (f.key)}
        <label>
          <span>{f.label}</span>
          <input class="field" value={info[f.key]} placeholder={f.placeholder} onchange={(e) => save(f.key, e.currentTarget.value)} />
          {#if (f.key === "phone" || f.key === "email") && contactWarning(f.key, String(info[f.key] ?? ""))}
            <span class="small warn" role="status">{contactWarning(f.key, String(info[f.key] ?? ""))}</span>
          {/if}
        </label>
      {/each}
      <div class="tz">
        <span>Time zone</span>
        <Select label="Time zone" value={info.time_zone} options={zones} placeholder="Pick where you're shooting…" onchange={(v) => save("time_zone", v)} />
        <span class="small muted">For sunrise and sunset on call sheets. Type a city to jump to it.</span>
      </div>
    </div>
    {#if error}<p class="small error" role="alert">{error}</p>{/if}
    <h3>Key contacts</h3>
    {#if keys.length}
      <ul class="keys">
        {#each keys as k}<li><strong>{k.role}</strong> {k.name}{k.phone ? ` · ${k.phone}` : ""}</li>{/each}
      </ul>
    {:else}
      <p class="small muted">None yet.</p>
    {/if}
    <p class="small muted">Taken from the Crew list: producer, director, production manager, 1st AD, and location manager.</p>
    {#if welcoming}<div class="done"><button class="btn primary" onclick={close}>Done</button></div>{/if}
  </Modal>
{/if}

<style>
  .warn { color: var(--warn, #b56f00); }
  .btn { display: inline-flex; align-items: center; gap: 0.35rem; }
  .form { display: grid; gap: 0.6rem; margin: 0.75rem 0; }
  label, .tz { display: grid; gap: 0.2rem; font-size: 0.85rem; font-weight: 600; }
  .tz .muted { font-weight: 400; }
  h3 { font-size: 0.9rem; margin: 1rem 0 0.4rem; }
  .keys { list-style: none; padding: 0; margin: 0 0 0.4rem; display: grid; gap: 0.25rem; font-size: 0.9rem; }
  .error { color: var(--danger); }
  .done { display: flex; justify-content: flex-end; margin-top: 0.8rem; }
</style>
