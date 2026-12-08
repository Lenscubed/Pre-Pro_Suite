<script lang="ts">
  // The map pin beside a location's address and the search beside its
  // nearest hospital. The pin sets where the location is on the map (typed,
  // read from a pasted map link, or found from the address online), which
  // call sheets use for sunrise, sunset, and weather. The hospital search
  // lists hospitals near that spot, emergency rooms first.
  import { Hospital as HospitalIcon, MapPin, Search } from "@lucide/svelte";
  import Modal from "./Modal.svelte";
  import OnlineConsent from "./OnlineConsent.svelte";
  import { api, errorText } from "$lib/api";
  import { prefs } from "$lib/prefs.svelte";
  import { distanceText, locationPosition, mapLink, parsePosition, positionText } from "$lib/geo";
  import type { Hospital, Location, LocationPatch, Place } from "$lib/types";

  let { kind, location, onchange }: {
    kind: "map" | "hospital";
    location: Location;
    onchange: (locations: Location[]) => void;
  } = $props();

  let open = $state(false);
  let busy = $state(false);
  let error = $state("");
  let places = $state<Place[] | null>(null);
  let hospitals = $state<Hospital[] | null>(null);
  let typed = $state("");

  const at = $derived(locationPosition(location));

  async function save(patch: LocationPatch) {
    try {
      onchange(await api.updateLocation(location.set, patch));
      error = "";
      return true;
    } catch (e) {
      error = errorText(e);
      return false;
    }
  }

  function show() {
    open = true;
    error = "";
    places = null;
    hospitals = null;
    typed = location.position;
  }

  async function lookUp() {
    busy = true;
    error = "";
    try {
      if (kind === "map") places = await api.lookupAddress(location.address);
      else if (at) hospitals = await api.findHospitals(at.lat, at.lon);
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  async function pickPlace(p: Place) {
    const patch: LocationPatch = { position: positionText({ lat: p.position.lat, lon: p.position.lon }) };
    if (!location.map_link.trim()) patch.map_link = mapLink(p.position);
    if (await save(patch)) open = false;
  }

  async function saveTyped() {
    const v = typed.trim();
    if (v && !parsePosition(v)) {
      error = "Write it as two numbers, like 45.5231, -122.6765.";
      return;
    }
    if (await save({ position: v })) open = false;
  }

  function hospitalText(h: Hospital) {
    return [h.name, h.address, h.phone].filter(Boolean).join(", ");
  }

  async function pickHospital(h: Hospital) {
    if (await save({ hospital: hospitalText(h) })) open = false;
  }
</script>

{#if kind === "map"}
  <button class="btn ghost small icon-btn pin" class:set={!!at} onclick={show}
    title={at ? `On the map at ${positionText(at)}` : "Set where this is on the map, for sunrise, sunset, and weather"}
    aria-label={at ? `Map position of ${location.set}` : `Set the map position of ${location.set}`}>
    <MapPin size={15} aria-hidden={true} />
  </button>
{:else if at}
  <button class="btn ghost small icon-btn" onclick={show} title="Find hospitals near {location.set}" aria-label="Find hospitals near {location.set}">
    <Search size={15} aria-hidden={true} />
  </button>
{/if}

{#if open && kind === "map"}
  <Modal title="Map Position" icon={MapPin} onclose={() => (open = false)}>
    <p class="muted small">Where {location.set} is on the map. Call sheets use it to work out sunrise and sunset, offline.</p>
    {#if location.address.trim()}
      <OnlineConsent />
      <div class="row">
        <span class="addr">{location.address}</span>
        <button class="btn small" disabled={!prefs.onlineLookups || busy} onclick={lookUp}>{busy ? "Looking…" : "Find this address"}</button>
      </div>
      {#if places}
        {#if places.length === 0}
          <p class="muted small">No match. Try adding the city, or type the position below.</p>
        {:else}
          <ul class="choices">
            {#each places as p}
              <li><button class="choice" onclick={() => pickPlace(p)}><MapPin size={14} aria-hidden={true} /> <span>{p.label}</span></button></li>
            {/each}
          </ul>
          <p class="credit">Addresses from © OpenStreetMap contributors</p>
        {/if}
      {/if}
    {/if}
    <label class="typed">
      <span>Or type it (latitude, longitude)</span>
      <input class="field" bind:value={typed} placeholder="e.g. 45.5231, -122.6765" onkeydown={(e) => e.key === "Enter" && saveTyped()} />
    </label>
    {#if !location.position && at}<p class="muted small">Read from the map link: {positionText(at)}.</p>{/if}
    {#if error}<p class="error small" role="alert">{error}</p>{/if}
    <div class="actions"><button class="btn primary" onclick={saveTyped}>Save</button></div>
  </Modal>
{/if}

{#if open && kind === "hospital"}
  <Modal title="Nearest Hospital" icon={HospitalIcon} onclose={() => (open = false)}>
    <p class="muted small">Hospitals near {location.set}. Check that the one you pick has an emergency room before the shoot.</p>
    <OnlineConsent />
    {#if !hospitals}
      <button class="btn" disabled={!prefs.onlineLookups || busy} onclick={lookUp}>{busy ? "Looking…" : "Find hospitals nearby"}</button>
    {:else if hospitals.length === 0}
      <p class="muted small">None found within 30 km. Type the nearest one by hand.</p>
    {:else}
      <ul class="choices">
        {#each hospitals as h}
          <li>
            <button class="choice" onclick={() => pickHospital(h)}>
              <span><b>{h.name}</b>{#if h.address}<br /><span class="muted small">{h.address}</span>{/if}</span>
              <span class="dist small">{distanceText(h.km)}{h.emergency ? " · ER" : ""}</span>
            </button>
          </li>
        {/each}
      </ul>
      <p class="credit">Hospitals from © OpenStreetMap contributors. "ER" means it lists an emergency room.</p>
    {/if}
    {#if error}<p class="error small" role="alert">{error}</p>{/if}
  </Modal>
{/if}

<style>
  .pin { color: var(--ink-3); }
  .pin.set { color: var(--accent, #3e63dd); }
  .row { display: flex; gap: 0.6rem; align-items: center; justify-content: space-between; margin-bottom: 0.6rem; }
  .addr { font-weight: 600; }
  .choices { list-style: none; margin: 0 0 0.4rem; padding: 0; display: grid; gap: 4px; }
  .choice { width: 100%; display: flex; gap: 0.5rem; align-items: flex-start; text-align: left; background: var(--surface-2); border: 1px solid transparent; border-radius: 7px; padding: 0.5rem 0.6rem; font: inherit; color: inherit; cursor: var(--cur-pointer, pointer); }
  .choice:hover, .choice:focus-visible { border-color: var(--ink-3); }
  .dist { margin-left: auto; white-space: nowrap; color: var(--ink-2); }
  .credit { font-size: 0.72rem; color: var(--ink-3); margin: 0 0 0.6rem; }
  .typed { display: grid; gap: 0.25rem; margin-top: 0.8rem; }
  .typed span { font-size: 0.8rem; color: var(--ink-2); }
  .actions { display: flex; justify-content: flex-end; margin-top: 0.8rem; }
</style>
