<script lang="ts">
  // The app's own right-click menu: Cut, Copy, Paste, and Select all. The
  // system's menu is drawn outside the page, where the app's pointer can't
  // follow (it vanished), and it offered things like Reload that lose work.
  // Menu items keep the focus where it was, so the selection stays put.
  import { Clipboard, ClipboardPaste, Copy, Scissors, TextSelect } from "@lucide/svelte";
  import { onDestroy, onMount, tick } from "svelte";

  let at = $state<{ x: number; y: number } | null>(null);
  let editable = $state(false);
  let selected = $state(false);
  let note = $state("");
  let menu = $state<HTMLDivElement>();
  let target: HTMLElement | null = null;

  const isField = (el: Element | null): el is HTMLInputElement | HTMLTextAreaElement =>
    el instanceof HTMLTextAreaElement || (el instanceof HTMLInputElement && /^(text|search|email|tel|url|number|password|)$/.test(el.type));

  function selectionText(): string {
    if (isField(target)) {
      const { selectionStart: a, selectionEnd: b, value } = target;
      return a != null && b != null ? value.slice(a, b) : "";
    }
    return getSelection()?.toString() ?? "";
  }

  async function open(e: MouseEvent) {
    // Shift + right-click still gives the system's menu, for spelling and the like.
    if (e.shiftKey || e.defaultPrevented) return;
    e.preventDefault();
    const el = e.target instanceof Element ? e.target : null;
    target = (el?.closest("input, textarea, [contenteditable='true'], .ProseMirror") as HTMLElement | null) ?? null;
    editable = !!target && !(target as HTMLInputElement).readOnly && !(target as HTMLInputElement).disabled;
    selected = !!selectionText();
    note = "";
    at = { x: e.clientX, y: e.clientY };
    await tick();
    if (!menu) return;
    const r = menu.getBoundingClientRect();
    at = { x: Math.max(4, Math.min(e.clientX, innerWidth - r.width - 4)), y: Math.max(4, Math.min(e.clientY, innerHeight - r.height - 4)) };
  }

  function close() {
    at = null;
    note = "";
  }

  function run(cmd: "cut" | "copy") {
    target?.focus();
    document.execCommand(cmd);
    close();
  }

  async function paste() {
    target?.focus();
    try {
      const text = await navigator.clipboard.readText();
      if (text) document.execCommand("insertText", false, text);
      close();
    } catch {
      if (document.execCommand("paste")) return close();
      note = "Press Ctrl+V to paste here.";
    }
  }

  function selectAll() {
    if (isField(target)) target.select();
    else if (target) {
      target.focus();
      document.execCommand("selectAll");
    } else document.execCommand("selectAll");
    close();
  }

  const away = (e: Event) => {
    if (at && !(e.target instanceof Node && menu?.contains(e.target))) close();
  };
  const key = (e: KeyboardEvent) => {
    if (at && e.key === "Escape") {
      e.stopPropagation();
      close();
    }
  };
  onMount(() => {
    document.addEventListener("contextmenu", open);
    document.addEventListener("pointerdown", away, true);
    document.addEventListener("keydown", key, true);
    addEventListener("blur", close);
    addEventListener("scroll", close, true);
  });
  onDestroy(() => {
    document.removeEventListener("contextmenu", open);
    document.removeEventListener("pointerdown", away, true);
    document.removeEventListener("keydown", key, true);
    removeEventListener("blur", close);
    removeEventListener("scroll", close, true);
  });
</script>

{#if at}
  <div class="ctx card" role="menu" tabindex="-1" bind:this={menu} style:left="{Math.round(at.x)}px" style:top="{Math.round(at.y)}px" onmousedown={(e) => e.preventDefault()}>
    {#if editable}
      <button role="menuitem" disabled={!selected} onclick={() => run("cut")}><Scissors size={15} aria-hidden="true" /> Cut <kbd>Ctrl+X</kbd></button>
    {/if}
    <button role="menuitem" disabled={!selected} onclick={() => run("copy")}><Copy size={15} aria-hidden="true" /> Copy <kbd>Ctrl+C</kbd></button>
    {#if editable}
      <button role="menuitem" onclick={paste}><ClipboardPaste size={15} aria-hidden="true" /> Paste <kbd>Ctrl+V</kbd></button>
    {/if}
    <span class="sep" aria-hidden="true"></span>
    <button role="menuitem" onclick={selectAll}><TextSelect size={15} aria-hidden="true" /> Select all <kbd>Ctrl+A</kbd></button>
    {#if note}<p class="note small"><Clipboard size={13} aria-hidden="true" /> {note}</p>{/if}
  </div>
{/if}

<style>
  .ctx {
    position: fixed; z-index: 200; min-width: 12rem; padding: 0.3rem; display: grid; gap: 1px; box-shadow: var(--shadow-lift);
  }
  button {
    display: flex; align-items: center; gap: 0.55rem; width: 100%; border: 0; background: none; font: inherit; font-size: 0.9rem;
    color: var(--ink); padding: 0.4rem 0.6rem; border-radius: 6px; text-align: left; cursor: var(--cur-pointer, pointer);
  }
  button:hover:not(:disabled), button:focus-visible { background: var(--surface-2); outline: none; }
  button:disabled { color: var(--ink-3, var(--muted)); cursor: var(--cur-default, default); }
  kbd { margin-left: auto; font: inherit; font-size: 0.75rem; color: var(--ink-3, var(--muted)); }
  .sep { height: 1px; background: var(--border); margin: 0.2rem 0.3rem; }
  .note { display: flex; align-items: center; gap: 0.35rem; margin: 0.2rem 0.5rem 0.3rem; color: var(--ink-2, var(--muted)); }
</style>
