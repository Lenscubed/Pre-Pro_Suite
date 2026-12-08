<script lang="ts">
  // Saved versions: freeze the whole production under a name ("Locked for
  // table read") and open any of them later as a separate copy. Opening a
  // copy never changes the live production, so nobody's work is lost.
  import { History, FolderOpen, Pencil, Trash2, Check, X } from "@lucide/svelte";
  import { api, errorText, inDesktopApp } from "$lib/api";
  import { prefs } from "$lib/prefs.svelte";
  import { presence } from "$lib/remote.svelte";
  import type { ProjectSummary, Version } from "$lib/types";
  import Modal from "./Modal.svelte";
  import { onMount } from "svelte";
  import { cameFrom } from "$lib/nav.svelte";

  let { onopen, current, label = false, bare = false, ondone }: {
    /** No button: opens on mount (from Settings), calls ondone when closed. */
    bare?: boolean;
    ondone?: () => void;
    /** Show the word beside the icon. */
    label?: boolean;
    /** A copy was opened and is now the open production. */
    onopen: (s: ProjectSummary) => void;
    /** The production open now, to come back to from the copy. */
    current: ProjectSummary;
  } = $props();

  let open = $state(false);
  function close() {
    open = false;
    ondone?.();
  }
  onMount(() => {
    if (bare) show();
  });
  let list = $state<Version[]>([]);
  let name = $state("");
  let error = $state("");
  let busy = $state(false);
  let editing = $state<string | null>(null);
  let editName = $state("");
  let confirmDelete = $state<Version | null>(null);

  async function load() {
    try {
      list = await api.versions();
    } catch (e) {
      error = errorText(e);
    }
  }

  function show() {
    open = true;
    error = "";
    void load();
  }

  async function save(e: Event) {
    e.preventDefault();
    busy = true;
    error = "";
    try {
      await api.saveVersion(name, presence.me || prefs.myName);
      name = "";
      await load();
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  async function rename(v: Version) {
    try {
      await api.renameVersion(v.id, editName);
      editing = null;
      await load();
    } catch (err) {
      error = errorText(err);
    }
  }

  async function remove(v: Version) {
    try {
      await api.deleteVersion(v.id);
      confirmDelete = null;
      await load();
    } catch (err) {
      error = errorText(err);
    }
  }

  async function openCopy(v: Version) {
    busy = true;
    error = "";
    try {
      // Keep where you were: save it as a version first, so nothing is lost
      // and the copy can link straight back.
      await api.saveVersion(`Before opening “${v.name}”`.slice(0, 80), presence.me || prefs.myName);
      const from = { path: current.path, title: current.title, version: v.name };
      const s = await api.openVersionAsCopy(v.id);
      Object.assign(cameFrom, from);
      close();
      onopen(s);
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  function when(iso: string) {
    const d = new Date(iso);
    return d.toLocaleString([], { month: "short", day: "numeric", year: "numeric", hour: "numeric", minute: "2-digit" });
  }
</script>

{#if !bare}
<button class="btn" class:icon-only={!label} onclick={show} title="Saved versions: keep a copy of everything as it is now" aria-label={label ? undefined : "Saved versions"}>
  <History size={label ? 16 : 17} aria-hidden="true" />{#if label} Versions{/if}
</button>
{/if}

{#if open}
  <Modal title="Saved Versions" icon={History} onclose={close}>
    <p class="small muted">Save everything as it is now, like before a table read or a big schedule change. You can open any saved version later as a separate copy. Opening one saves where you are first.</p>
    <form class="save" onsubmit={save}>
      <input class="field" bind:value={name} placeholder="Name, like “Before table read”" aria-label="Version name" maxlength="80" />
      <button class="btn primary" disabled={busy || !name.trim()}>Save version</button>
    </form>
    {#if error}<p class="small error" role="alert">{error}</p>{/if}

    {#if list.length}
      <ul class="list">
        {#each list as v (v.id)}
          <li>
            {#if editing === v.id}
              <input class="field" bind:value={editName} aria-label="New name" maxlength="80"
                onkeydown={(e) => { if (e.key === "Enter") rename(v); if (e.key === "Escape") { e.stopPropagation(); editing = null; } }} />
              <button class="btn icon-only" onclick={() => rename(v)} title="Save name" aria-label="Save name"><Check size={16} /></button>
              <button class="btn icon-only" onclick={() => (editing = null)} title="Cancel" aria-label="Cancel"><X size={16} /></button>
            {:else}
              <div class="info">
                <strong>{v.name}</strong>
                <span class="small muted">{when(v.saved_at)}{v.by ? ` · ${v.by}` : ""}</span>
              </div>
              {#if inDesktopApp}
                <button class="btn small" onclick={() => openCopy(v)} disabled={busy} title="Open this version as a separate production. The current one stays as it is.">
                  <FolderOpen size={15} aria-hidden="true" /> Open copy
                </button>
              {/if}
              <button class="btn icon-only" onclick={() => { editing = v.id; editName = v.name; }} title="Rename" aria-label="Rename {v.name}"><Pencil size={15} /></button>
              <button class="btn icon-only" onclick={() => (confirmDelete = v)} title="Delete" aria-label="Delete {v.name}"><Trash2 size={15} /></button>
            {/if}
          </li>
        {/each}
      </ul>
    {:else}
      <p class="small muted empty">No saved versions yet.</p>
    {/if}
    <p class="small muted">Saved versions stay on this computer.</p>
  </Modal>
{/if}

{#if confirmDelete}
  <Modal title="Delete this version?" icon={Trash2} onclose={() => (confirmDelete = null)}>
    <p>“{confirmDelete.name}” will be gone for good. The production itself doesn't change.</p>
    <div class="row">
      <button class="btn danger" onclick={() => confirmDelete && remove(confirmDelete)}>Delete</button>
      <button class="btn ghost" onclick={() => (confirmDelete = null)}>Keep it</button>
    </div>
  </Modal>
{/if}

<style>
  .save { display: flex; gap: 0.5rem; margin: 0.75rem 0; }
  .save .field { flex: 1; }
  .list { list-style: none; padding: 0; margin: 0.5rem 0; display: grid; gap: 0.4rem; }
  .list li { display: flex; align-items: center; gap: 0.4rem; padding: 0.5rem 0.6rem; border: 1px solid var(--border); border-radius: var(--radius-sm); }
  .list li .field { flex: 1; }
  .info { flex: 1; display: flex; flex-direction: column; min-width: 0; }
  .info strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .btn.small { display: inline-flex; align-items: center; gap: 0.3rem; }
  .row { display: flex; gap: 0.5rem; margin-top: 0.75rem; }
  .error { color: var(--danger); }
  .empty { margin: 0.75rem 0; }
</style>
