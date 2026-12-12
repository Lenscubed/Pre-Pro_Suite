// Coming back Home puts the card you just left in view: the whole card, with
// a small margin, at any window size. Home is still filling in when it first
// draws (pictures, counts), so the spot is held for a moment while it settles,
// unless you scroll yourself first. It jumps straight there: a smooth scroll
// fought the trackpad's leftover momentum and drifted.

const MARGIN = 24;
const SETTLE_MS = 900;

function scrollerOf(el: HTMLElement): HTMLElement | null {
  for (let p = el.parentElement; p; p = p.parentElement) {
    const s = getComputedStyle(p);
    if (/auto|scroll/.test(s.overflowY) && p.scrollHeight > p.clientHeight + 1) return p;
  }
  return null; // the window
}

/** How far to scroll so `el` shows whole (centred when it fits). */
export function offsetFor(rect: { top: number; height: number }, viewTop: number, viewHeight: number): number {
  const room = viewHeight - MARGIN * 2;
  const top = rect.top - viewTop;
  return rect.height <= room ? top - (viewHeight - rect.height) / 2 : top - MARGIN;
}

export function revealCard(find: () => HTMLElement | null): void {
  let stop = false;
  const cancel = () => (stop = true);
  const opts = { once: true, passive: true, capture: true } as const;
  for (const ev of ["wheel", "touchstart", "keydown", "pointerdown"]) window.addEventListener(ev, cancel, opts);
  const place = () => {
    const el = find();
    if (!el || stop) return;
    const box = scrollerOf(el);
    const view = box ? box.getBoundingClientRect() : { top: 0, height: window.innerHeight };
    const d = offsetFor(el.getBoundingClientRect(), view.top, box ? box.clientHeight : view.height);
    if (Math.abs(d) < 2) return;
    if (box) box.scrollTo({ top: box.scrollTop + d, behavior: "instant" });
    else window.scrollTo({ top: window.scrollY + d, behavior: "instant" });
  };
  const start = performance.now();
  const loop = () => {
    place();
    if (!stop && performance.now() - start < SETTLE_MS) requestAnimationFrame(loop);
    else for (const ev of ["wheel", "touchstart", "keydown", "pointerdown"]) window.removeEventListener(ev, cancel, { capture: true });
  };
  requestAnimationFrame(loop);
}
