<script lang="ts">
  import { api, errorText, inDesktopApp } from "$lib/api";
  import UpdateButton from "./UpdateButton.svelte";
  import type { InviteInfo, LanProduction, ProjectSummary, SharedProject } from "$lib/types";
  import { prefs } from "$lib/prefs.svelte";
  import { forgetProduction, openedAgo, recentProductions, type RecentProduction } from "$lib/recent";
  import { PRODUCTION_ICONS, lookOf } from "$lib/productionLook";
  import { FilePlus2, FolderOpen, FolderSync, Link2, RefreshCw, Sparkles, Wifi, X } from "@lucide/svelte";
  import { addDays, toIso } from "$lib/dates";
  import { onDestroy, untrack } from "svelte";

  let { onopen }: { onopen: (s: ProjectSummary, fresh?: boolean) => void } = $props();

  let mode = $state<"choose" | "new" | "join" | "invite">("choose");
  let link = $state("");
  let invite = $state<InviteInfo | null>(null);
  let sharedFolder = $state("");
  let found = $state<SharedProject[]>([]);
  let joining = $state<SharedProject | null>(null);
  let title = $state("");
  // Where new copies go: the last folder picked, else Documents/Pre-Pro Suite.
  let parent = $state(localStorage.getItem("prepro.lastParent") ?? "");
  if (inDesktopApp && !localStorage.getItem("prepro.lastParent")) {
    import("@tauri-apps/api/path")
      .then(async ({ documentDir, join }) => {
        if (!parent) parent = await join(await documentDir(), "Pre-Pro Suite");
      })
      .catch(() => {});
  }
  let error = $state("");
  let busy = $state(false);

  async function pickFolder(): Promise<string | null> {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const picked = await open({ directory: true, multiple: false });
    return typeof picked === "string" ? picked : null;
  }

  async function chooseParent() {
    const p = await pickFolder();
    if (p) {
      parent = p;
      localStorage.setItem("prepro.lastParent", p);
    }
  }

  async function create(e: Event) {
    e.preventDefault();
    error = "";
    busy = true;
    try {
      let path = `/demo/${title.trim()}`;
      if (inDesktopApp) {
        const { join } = await import("@tauri-apps/api/path");
        path = await join(parent, title.trim());
      }
      onopen(await api.createProject(path, title), true);
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  async function chooseShared() {
    error = "";
    const p = await pickFolder();
    if (!p) return;
    sharedFolder = p;
    try {
      found = await api.findSharedProjects(p);
      joining = found.length === 1 ? found[0] : null;
    } catch (err) {
      error = errorText(err);
    }
  }

  async function join(e: Event) {
    e.preventDefault();
    if (!joining) return;
    error = "";
    busy = true;
    try {
      const { join: joinPath } = await import("@tauri-apps/api/path");
      const path = await joinPath(parent, joining.title.replace(/[\\/:*?"<>|]+/g, "-").trim() || "Production");
      onopen(await api.joinSharedProject(joining.path, path));
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  // Same Wi-Fi: productions hosted nearby, and asking to join one by name.
  let lan = $state<LanProduction[] | null>(null);
  let lanPick = $state<LanProduction | null>(null);
  let myName = $state(prefs.myName);
  let knock = $state<{ id: string; p: LanProduction } | null>(null);
  /** People on that production's team who haven't joined yet. */
  let teamNames = $state<string[]>([]);
  $effect(() => {
    const p = lanPick;
    teamNames = [];
    if (p) api.lanNames(p.url, p.id).then((n) => { if (lanPick === p) teamNames = n; }, () => {});
  });
  const norm = (n: string) => n.trim().split(/\s+/).join(" ").toLowerCase();
  /** Names to offer: the ones that start like what's typed (all of them while it's empty). */
  const nameMatches = $derived(
    teamNames.filter((n) => !myName.trim() || norm(n).split(" ").some((w) => w.startsWith(norm(myName))) || norm(n).startsWith(norm(myName))),
  );
  const claimed = $derived(teamNames.some((n) => norm(n) === norm(myName)));
  let poll: ReturnType<typeof setInterval> | undefined;

  async function scan() {
    lan = null;
    try {
      lan = await api.lanProductions();
      if (lan.length === 1) lanPick = lan[0];
    } catch (err) {
      lan = [];
      error = errorText(err);
    }
  }

  function stopWaiting() {
    clearInterval(poll);
    poll = undefined;
    knock = null;
  }

  async function askToJoin() {
    if (!lanPick || !myName.trim()) return;
    error = "";
    busy = true;
    try {
      const p = lanPick;
      const id = await api.lanKnock(p.url, p.id, myName.trim());
      prefs.myName = myName.trim();
      prefs.apply();
      knock = { id, p };
      poll = setInterval(checkKnock, 1500);
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  async function checkKnock() {
    if (!knock) return;
    const { id, p } = knock;
    try {
      const a = await api.lanKnockStatus(p.url, id);
      if (a.state === "waiting") return;
      stopWaiting();
      if (a.state === "out" || !a.link) {
        error = "The producer didn't let you in this time.";
        return;
      }
      busy = true;
      const { join: joinPath } = await import("@tauri-apps/api/path");
      const name = p.title.replace(/[\\/:*?"<>|]+/g, "-").trim() || "Production";
      onopen(await api.joinWithLink(a.link, await joinPath(parent, name)));
    } catch (err) {
      stopWaiting();
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  $effect(() => {
    if (mode === "invite") untrack(scan);
    else untrack(stopWaiting);
  });
  onDestroy(() => clearInterval(poll));

  async function checkLink() {
    error = "";
    invite = null;
    if (!link.trim()) return;
    busy = true;
    try {
      invite = await api.checkInvite(link);
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  async function joinLink(e: Event) {
    e.preventDefault();
    if (!invite) return;
    error = "";
    busy = true;
    try {
      const { join: joinPath } = await import("@tauri-apps/api/path");
      const name = invite.production.replace(/[\\/:*?"<>|]+/g, "-").trim() || "Production";
      onopen(await api.joinWithLink(link, await joinPath(parent, name)));
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  let recent = $state<RecentProduction[]>(recentProductions());

  async function openRecent(r: RecentProduction) {
    error = "";
    busy = true;
    try {
      onopen(await api.openProject(r.path));
    } catch (err) {
      error = `${errorText(err)}. If you moved or renamed its folder, use Open production and pick it again.`;
    } finally {
      busy = false;
    }
  }

  function forget(r: RecentProduction) {
    forgetProduction(r.path);
    recent = recentProductions();
  }

  function niceDate(iso: string): string {
    const d = new Date(`${iso}T12:00:00`);
    return isNaN(d.getTime()) ? iso : d.toLocaleDateString([], { weekday: "short", month: "short", day: "numeric" });
  }

  async function openSample() {
    error = "";
    busy = true;
    try {
      const now = new Date();
      onopen(await api.openSample([toIso(addDays(now, 7)), toIso(addDays(now, 8)), toIso(addDays(now, 9)), toIso(addDays(now, 10))]));
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  async function openExisting() {
    error = "";
    try {
      const p = await pickFolder();
      if (p) onopen(await api.openProject(p));
    } catch (err) {
      error = errorText(err);
    }
  }
</script>

<main class="welcome" class:has-recent={recent.length > 0 && mode === "choose"}>
  <div class="update"><UpdateButton /></div>
  <img class="logo" src="/app-logo.svg" alt="" width={recent.length ? 84 : 132} height={recent.length ? 84 : 132} />

  <h1>Pre-Pro Suite</h1>
  {#if !recent.length}
    <p class="muted tagline">Your production paperwork, linked together. You make the film; we handle the forms.</p>
  {/if}

  {#if mode === "choose" && recent.length}
    <section class="yours" aria-label="Your productions">
      <h2>Your Productions</h2>
      <ul class="cards">
        {#each recent as r (r.path)}
          {@const lk = lookOf(r, r.title)}
          {@const RI = PRODUCTION_ICONS[lk.icon]}
          <li class="pcard" style:--c={lk.color}>
            <button class="open" onclick={() => openRecent(r)} disabled={busy} title={r.path}>
              <span class="band" class:pic={!!r.banner} style:background-image={r.banner ? `url(${r.banner})` : undefined} aria-hidden="true"><span class="pbadge">{#if r.photo}<img src={r.photo} alt="" />{:else}<RI size={22} />{/if}</span></span>
              <span class="body">
                <strong class="ptitle">{r.title}</strong>
                <span class="small muted">{r.next ? `Next shoot ${niceDate(r.next)}` : "No shoot day coming up"}</span>
                {#if r.steps}
                  <span class="progress" aria-label="{r.steps[0]} of {r.steps[1]} getting-started steps done">
                    <span style:width="{(r.steps[0] / Math.max(1, r.steps[1])) * 100}%"></span>
                  </span>
                {/if}
                <span class="small muted when">Opened {openedAgo(r.opened).replace(/^(Today|Yesterday|\d+ days ago)$/, (m) => m.toLowerCase())}</span>
              </span>
            </button>
            <button class="btn ghost icon-only forget" onclick={() => forget(r)} title="Remove from this list (the files stay)" aria-label="Remove {r.title} from this list"><X size={15} /></button>
          </li>
        {/each}
      </ul>
    </section>
    <div class="tiles small-tiles">
      <button class="tile main" onclick={() => (mode = "new")}>
        <span class="ic" aria-hidden="true"><FilePlus2 size={18} /></span>
        <strong>New production</strong>
      </button>
      <button class="tile" onclick={openExisting} disabled={!inDesktopApp} title="Pick a production folder on this computer">
        <span class="ic" aria-hidden="true"><FolderOpen size={18} /></span>
        <strong>Open production</strong>
      </button>
      <button class="tile" onclick={() => (mode = "invite")} disabled={!inDesktopApp} title="On your producer's Wi-Fi, or with their invite link">
        <span class="ic" aria-hidden="true"><Link2 size={18} /></span>
        <strong>Join a production</strong>
      </button>
      <button class="tile" onclick={() => (mode = "join")} disabled={!inDesktopApp} title="Your own production, kept in step on your computers through Dropbox, Drive, or Syncthing">
        <span class="ic" aria-hidden="true"><FolderSync size={18} /></span>
        <strong>Open a shared folder</strong>
      </button>
      <button class="tile" onclick={openSample} disabled={busy} title="A short example production to look around in">
        <span class="ic" aria-hidden="true"><Sparkles size={18} /></span>
        <strong>Explore a sample</strong>
      </button>
    </div>
  {:else if mode === "choose"}
    <div class="tiles">
      <button class="tile main" onclick={() => (mode = "new")}>
        <span class="ic" aria-hidden="true"><FilePlus2 size={22} /></span>
        <strong>New production</strong>
        <span class="small">Start fresh, then import or write your script.</span>
      </button>
      <button class="tile" onclick={openExisting} disabled={!inDesktopApp} title={inDesktopApp ? "" : "Opening folders needs the desktop app"}>
        <span class="ic" aria-hidden="true"><FolderOpen size={22} /></span>
        <strong>Open production</strong>
        <span class="small muted">Pick a production folder on this computer.</span>
      </button>
      <button class="tile" onclick={() => (mode = "invite")} disabled={!inDesktopApp} title={inDesktopApp ? "" : "Needs the desktop app"}>
        <span class="ic" aria-hidden="true"><Link2 size={22} /></span>
        <strong>Join a production</strong>
        <span class="small muted">On your producer's Wi-Fi, or with their invite link.</span>
      </button>
      <button class="tile" onclick={() => (mode = "join")} disabled={!inDesktopApp} title={inDesktopApp ? "" : "Needs the desktop app"}>
        <span class="ic" aria-hidden="true"><FolderSync size={22} /></span>
        <strong>Open a shared folder</strong>
        <span class="small muted">Your production on another of your computers, through Dropbox, Drive, or Syncthing.</span>
      </button>
    </div>
    <button class="btn ghost sample" onclick={openSample} disabled={busy}>
      <Sparkles size={16} /> Explore a sample production
    </button>
  {:else if mode === "invite"}
    <form class="card new" onsubmit={joinLink}>
      <h2>Join a Production</h2>
      <p class="muted small">You get your own copy that stays in step with everyone, even offline. Joined before? Pick the same folder and your copy picks up where it left off.</p>
      <div class="where">
        <span>Keep this computer's copy in</span>
        <button type="button" class="btn" onclick={chooseParent}>{parent || "Choose a folder…"}</button>
      </div>
      <section class="lan" aria-label="On the same Wi-Fi">
        <div class="lan-head">
          <h3><Wifi size={16} aria-hidden="true" /> On the Same Wi-Fi</h3>
          <button type="button" class="btn ghost small" onclick={scan} disabled={lan === null || !!knock}><RefreshCw size={14} aria-hidden="true" /> Look again</button>
        </div>
        {#if lan === null}
          <p class="small muted">Looking for productions nearby…</p>
        {:else if lan.length === 0}
          <p class="small muted">Nothing found. Your producer can host from their computer under Work Together, then you look again.</p>
        {:else if knock}
          <p class="waiting small"><span class="spin" aria-hidden="true"></span> Waiting for the producer of <strong>{knock.p.title}</strong> to let you in…</p>
          <button type="button" class="btn ghost small" onclick={stopWaiting}>Stop waiting</button>
        {:else}
          <div class="lan-list">
            {#each lan as p (p.id)}
              <label class="pick">
                <input type="radio" name="lan" checked={lanPick?.id === p.id} onchange={() => (lanPick = p)} />
                {p.title}
              </label>
            {/each}
          </div>
          {#if lanPick}
            <label>
              <span>Your name</span>
              <input class="field" bind:value={myName} placeholder="How the crew knows you" />
            </label>
            {#if nameMatches.length && !claimed}
              <div class="claim">
                <span class="small muted">Already on the team? Pick your name:</span>
                <div class="names">
                  {#each nameMatches.slice(0, 12) as n (n)}
                    <button type="button" class="btn ghost small" onclick={() => (myName = n)}>{n}</button>
                  {/each}
                </div>
              </div>
            {:else if claimed}
              <p class="small muted">You'll join as {myName.trim()}, already on the team.</p>
            {/if}
            <button type="button" class="btn primary" disabled={busy || !myName.trim() || !parent} onclick={askToJoin}
              title={parent ? "" : "Choose where to keep your copy first"}>Ask to join</button>
          {/if}
        {/if}
      </section>
      <p class="or small muted">or paste the invite link your producer sent you</p>
      <label>
        <span>Invite link</span>
        <input class="field" bind:value={link} placeholder="http://…/join/…" onchange={checkLink} onpaste={() => setTimeout(checkLink, 0)} />
      </label>
      {#if invite}
        <p class="found small">You're joining <strong>{invite.production}</strong> as <strong>{invite.name}</strong>. {invite.access}.</p>
      {/if}
      <div class="actions">
        <button type="button" class="btn ghost" onclick={() => (mode = "choose")}>Back</button>
        <button class="btn primary" disabled={busy || !invite || !parent}>
          {busy ? "Joining…" : !invite ? "Paste their invite link first" : !parent ? "Choose a folder first" : "Join with link"}
        </button>
      </div>
    </form>
  {:else if mode === "join"}
    <form class="card new" onsubmit={join}>
      <h2>Open a Shared Project</h2>
      <p class="muted small">
        Pick the folder your sync app (Dropbox, Google Drive, Syncthing, or similar) keeps on your computers. This is for one person on several computers; to work with a crew, join with their invite link instead.
      </p>
      <div class="where">
        <span>Shared folder</span>
        <button type="button" class="btn" onclick={chooseShared}>{sharedFolder || "Choose the shared folder…"}</button>
      </div>
      {#if sharedFolder && !found.length}
        <p class="small">No shared production in that folder yet. If someone just shared it, wait for the sync app to finish copying.</p>
      {/if}
      {#if found.length}
        <fieldset class="found">
          <legend>Production</legend>
          {#each found as p (p.project_id)}
            <label class="pick">
              <input type="radio" name="shared" checked={joining?.project_id === p.project_id} onchange={() => (joining = p)} />
              {p.title} <span class="muted small">· {p.computers} {p.computers === 1 ? "computer" : "computers"}</span>
            </label>
          {/each}
        </fieldset>
      {/if}
      <div class="where">
        <span>Keep this computer's copy in</span>
        <button type="button" class="btn" onclick={chooseParent}>{parent || "Choose a folder…"}</button>
      </div>
      <p class="muted small">Pick a normal folder on this computer, not the shared one.</p>
      <div class="actions">
        <button type="button" class="btn ghost" onclick={() => (mode = "choose")}>Back</button>
        <button class="btn primary" disabled={busy || !joining || !parent}>Open shared project</button>
      </div>
    </form>
  {:else}
    <form class="card new" onsubmit={create}>
      <h2>Start a New Production</h2>
      <label>
        <span>Title</span>
        <!-- svelte-ignore a11y_autofocus -->
        <input class="field" bind:value={title} placeholder="e.g. The Long Night" autofocus required />
      </label>
      {#if inDesktopApp}
        <div class="where">
          <span>Save in</span>
          <button type="button" class="btn" onclick={chooseParent}>{parent || "Choose a folder…"}</button>
        </div>
        <p class="muted small">A folder named after your production is created there. Copy it to back everything up.</p>
      {/if}
      <div class="actions">
        <button type="button" class="btn ghost" onclick={() => (mode = "choose")}>Back</button>
        <button class="btn primary" disabled={busy || !title.trim() || (inDesktopApp && !parent)}>Create production</button>
      </div>
    </form>
  {/if}

  {#if error}<p class="error" role="alert">{error}</p>{/if}
</main>

<style>
  .claim { display: grid; gap: 0.3rem; }
  .names { display: flex; flex-wrap: wrap; gap: 0.3rem; }
  .update { position: absolute; top: 1rem; right: 1rem; }
  .welcome {
    min-height: 100vh; position: relative; display: flex; flex-direction: column; align-items: center;
    justify-content: center; gap: 1rem; padding: 2rem; text-align: center;
  }
  h1 { font-size: 2.8rem; }
  .tagline { max-width: 34rem; font-size: 1.1rem; }
  .logo { margin-bottom: -0.5rem; animation: rise 0.5s cubic-bezier(.2,.9,.3,1.4) both; }
  @keyframes rise { from { transform: translateY(14px) scale(0.85); opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .logo { animation: none; } }
  .actions { display: flex; gap: 0.6rem; justify-content: center; margin-top: 0.5rem; }
  .tiles { display: grid; grid-template-columns: repeat(4, minmax(0, 11.5rem)); gap: 0.8rem; margin-top: 0.8rem; }
  .tile {
    display: grid; gap: 0.35rem; align-content: start; justify-items: start; text-align: left; padding: 1rem; cursor: var(--cur-pointer, pointer);
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); color: var(--ink);
    font: inherit; box-shadow: var(--shadow); transition: transform 0.15s ease, box-shadow 0.15s ease;
  }
  .tile:hover:not(:disabled) { transform: translateY(-2px); box-shadow: var(--shadow-lift); }
  .tile:disabled { opacity: 0.55; cursor: var(--cur-default, default); }
  .tile .ic { width: 40px; height: 40px; border-radius: 12px; display: grid; place-items: center; background: var(--surface-2); color: var(--accent); }
  .tile.main { background: var(--accent); color: var(--accent-ink); border-color: transparent; }
  .tile.main .ic { background: rgb(255 255 255 / 0.18); color: inherit; }
  @media (max-width: 860px) { .tiles { grid-template-columns: repeat(2, minmax(0, 13rem)); } }
  .sample { margin-top: 0.6rem; }
  .lan { display: grid; gap: 0.5rem; padding: 0.8rem; border: 1px solid var(--btn-edge); border-radius: var(--radius-sm); }
  .lan-head { display: flex; justify-content: space-between; align-items: center; gap: 0.5rem; }
  .lan h3 { display: flex; align-items: center; gap: 0.4rem; font-size: 0.95rem; margin: 0; }
  .lan-list { display: grid; gap: 0.3rem; }
  .lan .btn.primary { justify-self: start; }
  .or { text-align: center; margin: 0.2rem 0 0; }
  .waiting { display: flex; align-items: center; gap: 0.5rem; margin: 0; }
  .spin { width: 14px; height: 14px; border-radius: 50%; border: 2px solid var(--btn-edge); border-top-color: var(--accent); animation: spin 0.9s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  .welcome::before {
    content: ""; position: fixed; inset: 0; z-index: -1; pointer-events: none; opacity: 0.5;
    background-image: url("/confetti.svg"); background-size: 640px 640px;
  }
  :global([data-theme="dark"]) .welcome::before { opacity: 0.28; }
  .has-recent { justify-content: flex-start; padding-top: 3rem; }
  .has-recent h1 { font-size: 2rem; margin-top: -0.4rem; }
  .yours { width: min(68rem, 100%); text-align: left; margin-top: 0.4rem; }
  .yours h2 { font-size: 0.8rem; text-transform: uppercase; letter-spacing: 0.08em; color: var(--ink-3); margin: 0 0 0.6rem; text-align: center; }
  .cards { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(15rem, 16.5rem)); justify-content: center; gap: 1rem; }
  .pcard { position: relative; }
  .open {
    width: 100%; display: grid; padding: 0; text-align: left; cursor: var(--cur-pointer, pointer); overflow: hidden; font: inherit; color: var(--ink);
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow);
    transition: transform 0.15s ease, box-shadow 0.15s ease;
  }
  .open:hover:not(:disabled) { transform: translateY(-3px); box-shadow: var(--shadow-lift); }
  .band {
    height: 4.5rem; display: flex; align-items: flex-end; padding: 0 1rem;
    background: linear-gradient(135deg, var(--c), color-mix(in srgb, var(--c) 55%, white));
  }
  .pbadge img { width: 100%; height: 100%; object-fit: cover; border-radius: 12px; }
  .pbadge {
    width: 3rem; height: 3rem; border-radius: 14px; display: grid; place-items: center; margin-bottom: -1.2rem;
    background: var(--surface); color: var(--c); box-shadow: var(--shadow); border: 2px solid var(--surface);
  }
  .body { display: grid; gap: 0.3rem; padding: 1.6rem 1rem 1rem; }
  .ptitle { font-size: 1.1rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .progress { height: 6px; border-radius: 999px; background: var(--surface-2); overflow: hidden; margin: 0.2rem 0; }
  .progress span { display: block; height: 100%; background: var(--c); border-radius: inherit; }
  .forget { position: absolute; top: 0.45rem; right: 0.45rem; padding: 0.3rem; background: color-mix(in srgb, var(--surface) 80%, transparent); }
  .small-tiles { grid-template-columns: repeat(5, minmax(0, 9.5rem)); gap: 0.6rem; margin-top: 1.4rem; }
  .small-tiles .tile { padding: 0.7rem; gap: 0.45rem; font-size: 0.88rem; }
  .small-tiles .tile .ic { width: 32px; height: 32px; border-radius: 10px; }
  @media (max-width: 860px) { .small-tiles { grid-template-columns: repeat(3, minmax(0, 10rem)); } }
  .band.pic { background-size: cover; background-position: center; }
  .new { padding: 1.5rem; display: grid; gap: 0.9rem; width: min(28rem, 100%); text-align: left; }
  label, .where { display: grid; gap: 0.3rem; font-weight: 600; }
  .where .btn { justify-self: start; max-width: 100%; overflow: hidden; text-overflow: ellipsis; }
  .error { color: var(--danger); font-weight: 600; }
  .found { border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 0.5rem 0.8rem; display: grid; gap: 0.3rem; }
  .found legend { font-weight: 600; padding: 0 0.3rem; }
  .pick { display: flex; gap: 0.5rem; align-items: center; font-weight: 500; }
</style>
