// Middle-click scrolling, as in most Linux and Windows browsers. Linux's web
// view (WebKitGTK) doesn't have it, so the app adds it there: middle-click a
// page, then move the mouse away from the mark to scroll, faster the further
// you go. Any click or Escape stops it.

const DEAD_ZONE = 12;

/** The nearest element under `el` that can scroll, or the page itself. */
function scroller(el: Element | null): HTMLElement {
  for (let e = el; e && e !== document.body; e = e.parentElement) {
    const s = getComputedStyle(e);
    const y = /(auto|scroll)/.test(s.overflowY) && e.scrollHeight > e.clientHeight;
    const x = /(auto|scroll)/.test(s.overflowX) && e.scrollWidth > e.clientWidth;
    if (x || y) return e as HTMLElement;
  }
  return (document.scrollingElement as HTMLElement) ?? document.documentElement;
}

/** Speed in pixels per frame for a mouse `d` pixels from the mark. */
export function speed(d: number): number {
  const a = Math.abs(d) - DEAD_ZONE;
  if (a <= 0) return 0;
  return Math.sign(d) * Math.min(60, (a / 6) ** 1.35);
}

/** Turns middle-click scrolling on. Returns a function that turns it off. */
export function enableAutoscroll(): () => void {
  let active: { el: HTMLElement; x: number; y: number; mx: number; my: number; mark: HTMLElement; frame: number } | null = null;

  function stop() {
    if (!active) return;
    cancelAnimationFrame(active.frame);
    active.mark.remove();
    document.documentElement.classList.remove("autoscrolling");
    active = null;
  }

  function tick() {
    if (!active) return;
    active.el.scrollBy(speed(active.mx - active.x), speed(active.my - active.y));
    active.frame = requestAnimationFrame(tick);
  }

  function down(e: MouseEvent) {
    if (active) {
      // The click that stops scrolling does nothing else.
      e.preventDefault();
      e.stopPropagation();
      const swallow = (c: Event) => (c.preventDefault(), c.stopPropagation());
      window.addEventListener("click", swallow, { capture: true, once: true });
      setTimeout(() => window.removeEventListener("click", swallow, true), 400);
      stop();
      return;
    }
    if (e.button !== 1) return;
    // Middle-click on a link or a text field keeps its usual meaning.
    if ((e.target as Element).closest("a, input, textarea, select, [contenteditable='true']")) return;
    e.preventDefault();
    const mark = document.createElement("div");
    mark.className = "autoscroll-mark";
    mark.style.left = `${e.clientX}px`;
    mark.style.top = `${e.clientY}px`;
    document.body.append(mark);
    document.documentElement.classList.add("autoscrolling");
    active = { el: scroller(e.target as Element), x: e.clientX, y: e.clientY, mx: e.clientX, my: e.clientY, mark, frame: 0 };
    active.frame = requestAnimationFrame(tick);
  }

  function move(e: MouseEvent) {
    if (!active) return;
    active.mx = e.clientX;
    active.my = e.clientY;
  }

  function up(e: MouseEvent) {
    // Holding the middle button and dragging stops when it's let go.
    if (active && e.button === 1 && Math.hypot(e.clientX - active.x, e.clientY - active.y) > DEAD_ZONE) stop();
  }

  const key = (e: KeyboardEvent) => e.key === "Escape" && active && (e.preventDefault(), stop());
  // The browser's own paste-on-middle-click would fire on mouseup otherwise.
  const aux = (e: MouseEvent) => e.button === 1 && active && e.preventDefault();

  window.addEventListener("mousedown", down, true);
  window.addEventListener("mousemove", move, true);
  window.addEventListener("mouseup", up, true);
  window.addEventListener("auxclick", aux, true);
  window.addEventListener("keydown", key, true);
  window.addEventListener("blur", stop);
  return () => {
    stop();
    window.removeEventListener("mousedown", down, true);
    window.removeEventListener("mousemove", move, true);
    window.removeEventListener("mouseup", up, true);
    window.removeEventListener("auxclick", aux, true);
    window.removeEventListener("keydown", key, true);
    window.removeEventListener("blur", stop);
  };
}

/** Only where the web view lacks it: Linux. Chromium-based views (Windows) have their own. */
export function needsAutoscroll(ua = navigator.userAgent): boolean {
  return /Linux/.test(ua) && !/Android|CrOS|Chrome\//.test(ua);
}
