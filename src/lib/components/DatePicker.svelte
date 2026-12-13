<script lang="ts">
  // The app's own date picker, the same on every system. Click to open a
  // month calendar; arrows move a day, Page Up/Down a month, Enter picks,
  // Escape closes. Dates are stored as YYYY-MM-DD.
  import { CalendarDays, ChevronLeft, ChevronRight } from "@lucide/svelte";
  import { tick } from "svelte";
  import { addDays, fromIso, monthGrid, toIso } from "$lib/dates";

  let {
    value,
    label,
    empty = "Not set",
    class: cls = "",
    cell = false,
    disabled = false,
    onchange,
  }: {
    value: string;
    label: string;
    /** Shown when no date is set. */
    empty?: string;
    class?: string;
    /** Borderless, for table cells. */
    cell?: boolean;
    disabled?: boolean;
    onchange: (iso: string) => void;
  } = $props();

  const id = `date-${Math.random().toString(36).slice(2)}`;
  let open = $state(false);
  let focus = $state(new Date());
  let button = $state<HTMLButtonElement>();
  let panel = $state<HTMLDivElement>();
  let place = $state({ left: 0, top: 0, up: false });

  const date = $derived(fromIso(value));
  const shown = $derived(
    date ? date.toLocaleDateString(undefined, { weekday: "short", month: "short", day: "numeric", year: "numeric" }) : empty,
  );
  const weeks = $derived(monthGrid(focus.getFullYear(), focus.getMonth()));
  const monthName = $derived(focus.toLocaleDateString(undefined, { month: "long", year: "numeric" }));
  // Weekday initials in the reader's language, Sunday first (as monthGrid).
  const weekdays = Array.from({ length: 7 }, (_, i) =>
    new Date(2023, 0, 1 + i).toLocaleDateString(undefined, { weekday: "narrow" }),
  );
  const todayIso = toIso(new Date());

  function portal(node: HTMLElement) {
    document.body.append(node);
    return { destroy: () => node.remove() };
  }

  async function show() {
    if (disabled || !button) return;
    const r = button.getBoundingClientRect();
    const up = innerHeight - r.bottom < 330 && r.top > innerHeight - r.bottom;
    place = { left: Math.min(r.left, innerWidth - 290), top: up ? r.top - 4 : r.bottom + 4, up };
    focus = date ?? new Date();
    open = true;
    await tick();
    panel?.querySelector<HTMLElement>(".day.focus")?.focus();
  }

  function hide(refocus = true) {
    open = false;
    if (refocus) button?.focus();
  }

  function pick(d: Date | null) {
    const iso = d ? toIso(d) : "";
    hide();
    if (iso !== value) onchange(iso);
  }

  async function moveFocus(d: Date) {
    focus = d;
    await tick();
    panel?.querySelector<HTMLElement>(".day.focus")?.focus();
  }

  function month(step: number) {
    const d = new Date(focus);
    const day = d.getDate();
    d.setDate(1);
    d.setMonth(d.getMonth() + step);
    d.setDate(Math.min(day, new Date(d.getFullYear(), d.getMonth() + 1, 0).getDate()));
    return d;
  }

  function onkey(e: KeyboardEvent) {
    const moves: Record<string, () => Date> = {
      ArrowLeft: () => addDays(focus, -1),
      ArrowRight: () => addDays(focus, 1),
      ArrowUp: () => addDays(focus, -7),
      ArrowDown: () => addDays(focus, 7),
      PageUp: () => month(-1),
      PageDown: () => month(1),
    };
    if (moves[e.key]) {
      e.preventDefault();
      moveFocus(moves[e.key]());
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      hide();
    } else if (e.key === "Tab" && !panel?.contains(document.activeElement)) hide(false);
  }

  function outside(e: PointerEvent) {
    if (open && !button?.contains(e.target as Node) && !panel?.contains(e.target as Node)) hide(false);
  }
</script>

<svelte:window onpointerdown={outside} onresize={() => open && hide(false)} />

<button
  bind:this={button}
  type="button"
  class="date-btn {cls}"
  class:field={!cell}
  class:cell
  class:unset={!date}
  aria-label="{label}: {date ? shown : empty}"
  aria-haspopup="dialog"
  aria-expanded={open}
  {disabled}
  onclick={() => (open ? hide() : show())}
>
  <span>{shown}</span>
  <CalendarDays size={15} aria-hidden="true" />
</button>

{#if open}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    use:portal
    bind:this={panel}
    class="calendar"
    class:up={place.up}
    role="dialog"
    aria-label={label}
    tabindex="-1"
    style:left="{Math.round(place.left)}px"
    style:top={place.up ? undefined : `${Math.round(place.top)}px`}
    style:bottom={place.up ? `${Math.round(innerHeight - place.top)}px` : undefined}
    onkeydown={onkey}
  >
    <div class="head">
      <button type="button" class="nav" aria-label="Previous month" onclick={() => moveFocus(month(-1))}><ChevronLeft size={16} /></button>
      <strong id="{id}-month" aria-live="polite">{monthName}</strong>
      <button type="button" class="nav" aria-label="Next month" onclick={() => moveFocus(month(1))}><ChevronRight size={16} /></button>
    </div>
    <table role="grid" aria-labelledby="{id}-month">
      <thead><tr>{#each weekdays as w, i (i)}<th scope="col" aria-hidden="true">{w}</th>{/each}</tr></thead>
      <tbody>
        {#each weeks as week, wi (wi)}
          <tr>
            {#each week as d (toIso(d))}
              {@const iso = toIso(d)}
              <td>
                <button
                  type="button"
                  class="day"
                  class:other={d.getMonth() !== focus.getMonth()}
                  class:today={iso === todayIso}
                  class:chosen={iso === value}
                  class:focus={iso === toIso(focus)}
                  tabindex={iso === toIso(focus) ? 0 : -1}
                  aria-pressed={iso === value}
                  aria-label={d.toLocaleDateString(undefined, { weekday: "long", month: "long", day: "numeric", year: "numeric" })}
                  onclick={() => pick(d)}
                >{d.getDate()}</button>
              </td>
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
    <div class="foot">
      <button type="button" class="btn ghost small" onclick={() => pick(new Date())}>Today</button>
      {#if value}<button type="button" class="btn ghost small" onclick={() => pick(null)}>Clear</button>{/if}
    </div>
  </div>
{/if}

<style>
  .date-btn {
    display: inline-flex; align-items: center; justify-content: space-between; gap: 0.5rem;
    font: inherit; color: var(--ink); cursor: var(--cur-pointer, pointer); text-align: left; white-space: nowrap;
  }
  .date-btn :global(svg) { flex: none; color: var(--ink-3); }
  .date-btn.unset span { color: var(--ink-3); font-style: italic; }
  .date-btn:disabled { opacity: 0.55; cursor: var(--cur-not-allowed, not-allowed); }
  .cell {
    width: 100%; border: 1px solid transparent; background: transparent; border-radius: 6px; padding: 0.3rem 0.4rem;
  }
  .cell:hover { border-color: var(--border); }
  .cell:focus-visible { outline: none; border-color: var(--accent); box-shadow: var(--focus); }
  .calendar {
    position: fixed; z-index: 200; width: 17.5rem; padding: 0.6rem; display: grid; gap: 0.4rem;
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius-sm);
    box-shadow: var(--shadow-lift, 0 8px 24px rgb(0 0 0 / 0.16));
  }
  /* .up: placed by its bottom edge (no half-pixel shift, so text stays sharp). */
  .head { display: flex; align-items: center; justify-content: space-between; }
  .nav { border: 0; background: none; color: inherit; border-radius: 6px; padding: 0.25rem; display: grid; place-items: center; cursor: var(--cur-pointer, pointer); }
  .nav:hover { background: var(--surface-2); }
  table { border-collapse: collapse; width: 100%; }
  th { font-size: 0.72rem; font-weight: 600; color: var(--ink-3); padding: 0.15rem 0; }
  td { padding: 1px; text-align: center; }
  .day {
    width: 2.2rem; height: 2rem; border: 0; border-radius: 7px; background: none; color: inherit; font: inherit;
    font-variant-numeric: tabular-nums; cursor: var(--cur-pointer, pointer);
  }
  .day:hover { background: var(--surface-2); }
  .day.other { color: var(--ink-3); }
  .day.today { font-weight: 800; color: var(--accent); }
  .day.chosen { background: var(--accent); color: var(--accent-ink); font-weight: 700; }
  .day:focus-visible { outline: none; box-shadow: var(--focus); }
  .foot { display: flex; justify-content: space-between; }
</style>
