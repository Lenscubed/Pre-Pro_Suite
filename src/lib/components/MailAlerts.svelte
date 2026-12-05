<script lang="ts">
  // The producer sets up change alerts once: emails go out from the
  // production's own account, never through an outside service.
  import { onMount } from "svelte";
  import { api, errorText } from "$lib/api";
  import type { MailView } from "$lib/types";

  let mail = $state<MailView | null>(null);
  let editing = $state(false);
  let form = $state({ host: "", port: 587, security: "starttls", username: "", password: "", from: "" });
  let testTo = $state("");
  let note = $state("");
  let error = $state("");
  let busy = $state(false);

  onMount(async () => {
    try {
      mail = await api.getMail();
    } catch (e) {
      error = errorText(e);
    }
  });

  function edit() {
    form = { host: mail?.host ?? "", port: mail?.port ?? 587, security: mail?.security ?? "starttls", username: mail?.username ?? "", password: "", from: mail?.from ?? "" };
    editing = true;
  }

  async function save(e: Event) {
    e.preventDefault();
    busy = true;
    error = "";
    try {
      mail = await api.setMail({ ...form, port: Number(form.port) || 0 });
      editing = false;
      note = "Saved.";
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  async function off() {
    try {
      mail = await api.setMail(null);
      note = "Alerts are off.";
    } catch (e) {
      error = errorText(e);
    }
  }

  async function test() {
    busy = true;
    error = "";
    note = "Sending…";
    try {
      note = await api.testMail(testTo || form.from || mail?.from || "");
    } catch (e) {
      note = "";
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<section class="mail">
  <h3>Email alerts</h3>
  <p class="small muted">
    When the schedule or call sheets change, everyone with an email address gets a short note with their link, a few
    minutes after the changes stop. Emails go out from your production's own email account.
  </p>
  {#if editing}
    <form class="grid" onsubmit={save}>
      <label>Email server <input class="field" bind:value={form.host} placeholder="e.g. smtp.gmail.com" /></label>
      <label>Security
        <select class="field" bind:value={form.security}>
          <option value="starttls">STARTTLS, port 587 (most providers)</option>
          <option value="tls">TLS, port 465</option>
          <option value="none">None (a mail server on your own network)</option>
        </select>
      </label>
      <label>Port <input class="field" type="number" bind:value={form.port} /></label>
      <label>Sign-in name <input class="field" bind:value={form.username} placeholder="Usually your email address" /></label>
      <label>Password <input class="field" type="password" bind:value={form.password} placeholder={mail?.has_password ? "Saved; leave empty to keep it" : "App password"} /></label>
      <label>Send from <input class="field" bind:value={form.from} placeholder="office@myfilm.com" /></label>
      <p class="small muted wide">
        Gmail and Outlook need an "app password", made in your account's security settings, instead of your normal
        password. The password is kept only on the sync server.
      </p>
      <div class="wide actions">
        <button type="button" class="btn ghost" onclick={() => (editing = false)}>Cancel</button>
        <button class="btn primary" disabled={busy || !form.host.trim() || !form.from.trim()}>Save</button>
      </div>
    </form>
  {:else if mail}
    <p class="small">Sending from <strong>{mail.from}</strong> through {mail.host}.</p>
    <div class="actions">
      <input class="field" bind:value={testTo} placeholder="Send a test to…" aria-label="Test email address" />
      <button class="btn small" onclick={test} disabled={busy}>Send test</button>
      <button class="btn ghost small" onclick={edit}>Change</button>
      <button class="btn ghost small" onclick={off}>Turn off</button>
    </div>
  {:else}
    <div><button class="btn" onclick={edit}>Set up email alerts…</button></div>
  {/if}
  {#if note}<p class="small ok">{note}</p>{/if}
  {#if error}<p class="small error" role="alert">{error}</p>{/if}
</section>

<style>
  .mail { display: grid; gap: 0.5rem; border-top: 1px solid var(--border); padding-top: 0.8rem; }
  h3 { font-size: 1rem; margin: 0; }
  .grid { display: grid; grid-template-columns: 1fr 1fr; gap: 0.5rem 0.8rem; }
  .grid label { display: grid; gap: 0.2rem; font-size: 0.85rem; font-weight: 600; }
  .wide { grid-column: 1 / -1; }
  .actions { display: flex; gap: 0.4rem; flex-wrap: wrap; align-items: center; }
  .actions .field { flex: 1 1 12rem; }
  .ok { color: var(--good); }
  .error { color: var(--danger); font-weight: 600; }
</style>
