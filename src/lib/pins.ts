// Position pins: a chat message pinned to a spot on a page or inside a
// pop-up (a storyboard frame, the 3D blocking, an overhead), not to a strip
// or a shot. The spot is kept in the comment's target as
// `pin:<surface>@<x>,<y>`, where the surface names what the spot is on
// (`page:stripboard`, `frame:<id>`) and x and y are shares (0 to 1) of that
// surface's width and height. Measured on the surface itself, not the
// window, a pin keeps its spot through scrolling, zooming, and resizing.
//
// Older pins were tied to a thing on the page (`pin:strip:<id>`); they still
// show, at the thing they were left on.

export type Spot = { surface: string; x: number; y: number };

const clamp01 = (n: number) => (Number.isFinite(n) ? Math.min(1, Math.max(0, n)) : 0);

/** The comment target for a spot. */
export function spotTarget(s: Spot): string {
  return `pin:${s.surface}@${clamp01(s.x).toFixed(4)},${clamp01(s.y).toFixed(4)}`;
}

/** The spot a position pin's target names, or null for anything else. */
export function parseSpot(target: string): Spot | null {
  if (!target.startsWith("pin:")) return null;
  const at = target.lastIndexOf("@");
  if (at < 5) return null;
  const surface = target.slice(4, at);
  const [xs, ys, extra] = target.slice(at + 1).split(",");
  if (extra !== undefined) return null;
  const x = Number(xs);
  const y = Number(ys);
  if (!surface || xs === "" || ys === "" || !Number.isFinite(x) || !Number.isFinite(y)) return null;
  return { surface, x: clamp01(x), y: clamp01(y) };
}

/** The thing an older pin was tied to (its `data-pin` key), or null. */
export function legacyPinKey(target: string): string | null {
  if (!target.startsWith("pin:") || parseSpot(target)) return null;
  return target.slice(4) || null;
}

export const isPinTarget = (target: string) => target.startsWith("pin:");

/** Where a click falls on a surface, as shares of its size. */
export function spotIn(rect: { left: number; top: number; width: number; height: number }, clientX: number, clientY: number) {
  return {
    x: clamp01(rect.width ? (clientX - rect.left) / rect.width : 0),
    y: clamp01(rect.height ? (clientY - rect.top) / rect.height : 0),
  };
}

/** The surface key for a page, from its place in the app. A scene to scroll
 *  to doesn't change the page, so it isn't part of the key. */
export function pageSurface(nav: { kind: string; doc?: { id: string }; category?: string; tab?: string } | null): string {
  if (!nav) return "page:home";
  const sub = nav.doc?.id ?? nav.category ?? (nav.kind === "people" ? nav.tab : undefined);
  return sub ? `page:${nav.kind}:${sub}` : `page:${nav.kind}`;
}

/** Numbers for the open pins on screen, oldest first, so the numbers on the
 *  page match the ones in the chat panel. */
export function numberPins(
  threads: Array<{ target: string; at: string; resolved: boolean; parent?: string | null }>,
  shown: (target: string) => boolean,
): Record<string, number> {
  const firsts = new Map<string, string>();
  for (const c of threads) {
    if (c.parent || c.resolved || !isPinTarget(c.target) || !shown(c.target)) continue;
    const seen = firsts.get(c.target);
    if (!seen || c.at < seen) firsts.set(c.target, c.at);
  }
  const out: Record<string, number> = {};
  [...firsts.entries()]
    .sort((a, b) => a[1].localeCompare(b[1]) || a[0].localeCompare(b[0]))
    .forEach(([t], i) => (out[t] = i + 1));
  return out;
}
