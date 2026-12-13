<script lang="ts" module>
  export interface SelectOption {
    value: string;
    label: string;
    /** Options with the same group sit under one heading, in order. */
    group?: string;
    disabled?: boolean;
    /** Hover help for this choice. */
    title?: string;
    /** Shown in the closed box instead of the label ("CU" for "Close-up (CU)"). */
    short?: string;
    /** A color dot before the label (breakdown categories). */
    color?: string;
  }
</script>

<script lang="ts">
  // The app's own dropdown, drawn the same on every system (Linux's built-in
  // one takes the desktop theme and looks out of place). Works like a native
  // one from the keyboard: arrows, Enter, Escape, Home/End, and type to find.
  import { ChevronDown, Check } from "@lucide/svelte";
  import { tick, type Snippet } from "svelte";

  let {
    value = $bindable(""),
    options,
    label,
    placeholder = "Choose…",
    class: cls = "",
    title,
    disabled = false,
    onchange,
    trigger,
  }: {
    value?: string;
    options: SelectOption[];
    /** Read out by screen readers when there's no visible label. */
    label?: string;
    placeholder?: string;
    class?: string;
    title?: string;
    disabled?: boolean;
    onchange?: (value: string) => void;
    /** Draws the button instead of the chosen value and arrow (an icon menu). */
    trigger?: Snippet;
  } = $props();

  const id = `sel-${Math.random().toString(36).slice(2)}`;
  let open = $state(false);
  let active = $state(-1);
  let button = $state<HTMLButtonElement>();
  let list = $state<HTMLUListElement>();
  let place = $state({ left: 0, top: 0, width: 0, up: false, max: 320 });

  // The menu lives at the end of the page so no card or scroll area clips it.
  function portal(node: HTMLElement) {
    document.body.append(node);
    return { destroy: () => node.remove() };
  }

  const current = $derived(options.find((o) => o.value === value));
  const enabled = $derived(options.map((o, i) => (o.disabled ? -1 : i)).filter((i) => i >= 0));

  function position() {
    if (!button) return;
    const r = button.getBoundingClientRect();
    const below = innerHeight - r.bottom - 8;
    const above = r.top - 8;
    const up = below < 200 && above > below;
    place = { left: r.left, top: up ? r.top - 4 : r.bottom + 4, width: r.width, up, max: Math.min(320, up ? above : below) };
  }

  async function show() {
    if (disabled) return;
    position();
    open = true;
    active = Math.max(0, options.findIndex((o) => o.value === value));
    if (options[active]?.disabled) active = enabled[0] ?? -1;
    await tick();
    fit();
    reveal();
  }

  // Keep the whole menu inside the window: an icon menu (⋯) near the right
  // edge opens leftward, lined up with its button's right side.
  function fit() {
    if (!list || !button) return;
    const w = list.getBoundingClientRect().width;
    const r = button.getBoundingClientRect();
    let left = place.left;
    if (left + w > innerWidth - 8) left = trigger ? r.right - w : innerWidth - 8 - w;
    place = { ...place, left: Math.max(8, left) };
  }

  // Scrolls only the menu (scrollIntoView could scroll the page, which closes it).
  function reveal() {
    const el = list?.querySelector<HTMLElement>(`#${id}-${active}`);
    if (!list || !el) return;
    if (el.offsetTop < list.scrollTop) list.scrollTop = el.offsetTop - 4;
    else if (el.offsetTop + el.offsetHeight > list.scrollTop + list.clientHeight) list.scrollTop = el.offsetTop + el.offsetHeight - list.clientHeight + 4;
  }

  function hide(refocus = true) {
    open = false;
    if (refocus) button?.focus();
  }

  function choose(i: number) {
    const o = options[i];
    if (!o || o.disabled) return;
    hide();
    if (o.value !== value) {
      value = o.value;
      onchange?.(o.value);
    }
  }

  function move(step: number) {
    if (!enabled.length) return;
    const at = enabled.indexOf(active);
    const next = at < 0 ? (step > 0 ? 0 : enabled.length - 1) : Math.min(enabled.length - 1, Math.max(0, at + step));
    active = enabled[next];
    reveal();
  }

  let typed = "";
  let typedAt = 0;
  function find(ch: string) {
    const now = Date.now();
    typed = now - typedAt > 700 ? ch : typed + ch;
    typedAt = now;
    const hit = options.findIndex((o) => !o.disabled && o.label.toLowerCase().startsWith(typed.toLowerCase()));
    if (hit < 0) return;
    if (open) {
      active = hit;
      reveal();
    } else choose(hit);
  }

  function onkey(e: KeyboardEvent) {
    const k = e.key;
    if (!open) {
      if (k === "ArrowDown" || k === "ArrowUp" || k === "Enter" || k === " ") {
        e.preventDefault();
        show();
      } else if (k.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) find(k);
      return;
    }
    if (k === "Escape" || k === "Tab") {
      if (k === "Escape") {
        e.preventDefault();
        e.stopPropagation();
      }
      hide(k === "Escape");
    } else if (k === "ArrowDown" || k === "ArrowUp") {
      e.preventDefault();
      move(k === "ArrowDown" ? 1 : -1);
    } else if (k === "Home" || k === "End") {
      e.preventDefault();
      active = k === "Home" ? (enabled[0] ?? -1) : (enabled.at(-1) ?? -1);
    } else if (k === "Enter" || k === " ") {
      e.preventDefault();
      choose(active);
    } else if (k.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) find(k);
  }

  function outside(e: PointerEvent) {
    if (open && !button?.contains(e.target as Node) && !list?.contains(e.target as Node)) hide(false);
  }
</script>

<svelte:window onpointerdown={outside} onresize={() => open && hide(false)} onscrollcapture={(e) => open && !list?.contains(e.target as Node) && hide(false)} />

<button
  bind:this={button}
  type="button"
  class="{trigger ? '' : 'field '}select {cls}"
  class:placeholder={!current}
  role="combobox"
  aria-haspopup="listbox"
  aria-expanded={open}
  aria-controls={open ? id : undefined}
  aria-activedescendant={open && active >= 0 ? `${id}-${active}` : undefined}
  aria-label={label}
  {title}
  {disabled}
  onclick={() => (open ? hide() : show())}
  onkeydown={onkey}
>
  {#if trigger}
    {@render trigger()}
  {:else}
    <span class="value">{#if current?.color}<i class="dot" style:--c={current.color}></i>{/if}{current?.short ?? current?.label ?? placeholder}</span>
    <ChevronDown size={15} aria-hidden="true" />
  {/if}
</button>

{#if open}
  <ul
    use:portal
    bind:this={list}
    {id}
    role="listbox"
    aria-label={label}
    class="select-menu"
    class:up={place.up}
    style:left="{Math.round(place.left)}px"
    style:top={place.up ? undefined : `${Math.round(place.top)}px`}
    style:bottom={place.up ? `${Math.round(innerHeight - place.top)}px` : undefined}
    style:min-width="{place.width}px"
    style:max-height="{place.max}px"
  >
    {#each options as o, i (i)}
      {#if o.group && o.group !== options[i - 1]?.group}
        <li class="group" role="presentation">{o.group}</li>
      {/if}
      <!-- svelte-ignore a11y_click_events_have_key_events (keys go through the combobox button) -->
      <li
        id="{id}-{i}"
        role="option"
        aria-selected={o.value === value}
        aria-disabled={o.disabled || undefined}
        class:active={i === active}
        class:indent={!!o.group}
        title={o.title}
        onpointermove={() => !o.disabled && (active = i)}
        onpointerdown={(e) => e.preventDefault()}
        onclick={() => choose(i)}
      >
        <span>{#if o.color}<i class="dot" style:--c={o.color}></i>{/if}{o.label}</span>
        {#if o.value === value}<Check size={14} aria-hidden="true" />{/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  .select {
    display: inline-flex; align-items: center; justify-content: space-between; gap: 0.5rem;
    cursor: var(--cur-pointer, pointer); text-align: left; font: inherit; color: var(--ink); min-width: 0; max-width: 100%;
  }
  .select:disabled { opacity: 0.55; cursor: var(--cur-not-allowed, not-allowed); }
  .select.placeholder .value { color: var(--ink-3); }
  .select :global(svg) { flex: none; color: var(--ink-3); }
  .value { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dot { display: inline-block; width: 0.7rem; height: 0.7rem; border-radius: 50%; background: var(--c); margin-right: 0.45rem; vertical-align: -0.05rem; box-shadow: inset 0 0 0 1px rgb(0 0 0 / 0.15); }
  .select-menu {
    position: fixed; z-index: 200; margin: 0; padding: 0.3rem; list-style: none; overflow: auto;
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius-sm);
    box-shadow: var(--shadow-lift, 0 8px 24px rgb(0 0 0 / 0.16)); max-width: min(26rem, calc(100vw - 1rem));
  }
  /* .up: placed by its bottom edge (no half-pixel shift, so text stays sharp). */
  li[role="option"] {
    display: flex; align-items: center; justify-content: space-between; gap: 0.8rem;
    padding: 0.4rem 0.6rem; border-radius: 6px; cursor: var(--cur-pointer, pointer); white-space: nowrap;
  }
  li.indent { padding-left: 1.1rem; }
  li.active { background: color-mix(in srgb, var(--accent) 14%, transparent); }
  li[aria-selected="true"] { font-weight: 600; }
  li[aria-selected="true"] :global(svg) { color: var(--accent); }
  li[aria-disabled="true"] { color: var(--ink-3); cursor: var(--cur-default, default); }
  .group {
    padding: 0.45rem 0.6rem 0.2rem; font-size: 0.72rem; font-weight: 700; text-transform: uppercase;
    letter-spacing: 0.06em; color: var(--ink-3);
  }
</style>
