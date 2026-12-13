// Scrolling inside a pop-up, panel, or menu never scrolls the page behind
// it. A trackpad keeps sending scroll after the pop-up reaches its end (or
// when it has nothing to scroll), and the browser hands that to the page.

const OVERLAY =
  ".modal, .side-panel, [role=dialog], [role=menu], [role=listbox], .tagbar, .chat-panel, .comment-dock, .ctx, .calendar, .linked, .select-menu, .tour";
/** The dimmed layer behind a pop-up: scrolling over it moves nothing. */
const BACKDROP = ".backdrop:not(.clear)";

function canScroll(el: Element, dx: number, dy: number): boolean {
  const s = getComputedStyle(el);
  if (dy !== 0 && /auto|scroll/.test(s.overflowY) && el.scrollHeight > el.clientHeight + 1) {
    if (dy < 0 ? el.scrollTop > 0 : el.scrollTop + el.clientHeight < el.scrollHeight - 1) return true;
  }
  if (dx !== 0 && /auto|scroll/.test(s.overflowX) && el.scrollWidth > el.clientWidth + 1) {
    if (dx < 0 ? el.scrollLeft > 0 : el.scrollLeft + el.clientWidth < el.scrollWidth - 1) return true;
  }
  return false;
}

/** Stops wheel and trackpad scrolling at the edge of the pop-up it started in. */
export function lockOverlayScroll(): () => void {
  const onWheel = (e: WheelEvent) => {
    if (e.ctrlKey) return; // pinch zoom
    const start = e.target instanceof Element ? e.target : null;
    if (start?.closest(BACKDROP)) return e.preventDefault();
    const overlay = start?.closest(OVERLAY);
    if (!start || !overlay) return;
    for (let el: Element | null = start; el; el = el.parentElement) {
      if (canScroll(el, e.deltaX, e.deltaY)) return;
      if (el === overlay) break;
    }
    e.preventDefault();
  };
  window.addEventListener("wheel", onWheel, { passive: false, capture: true });
  return () => window.removeEventListener("wheel", onWheel, { capture: true });
}
