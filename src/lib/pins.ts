// Position pins: a chat message pinned to a spot on a page or inside a
// pop-up (a storyboard frame, the 3D blocking, an overhead), not to a strip
// or a shot. The spot is kept in the comment's target as
// `pin:<surface>@<x>,<y>`, where the surface names what the spot is on
// (`page:stripboard`, `frame:<id>`) and x and y are shares (0 to 1) of that
// surface's width and height. Measured on the surface itself, not the
// window, a pin keeps its spot through scrolling, zooming, and resizing.
//
// On pages, which reflow when the window changes size, a pin also keeps an
// anchor: the path to the thing that was clicked (child numbers from the
// surface down) and the spot as shares of that thing's own box, after a
// `;`: `pin:page:stripboard@0.5000,0.3000;2.0.5.1:0.2500:0.6000`. While that
// thing is still there, the pin follows it; otherwise the shares of the
// surface place it.
//
// Older pins were tied to a thing on the page (`pin:strip:<id>`); they still
// show, at the thing they were left on.

export type Anchor = { path: number[]; x: number; y: number };
export type Spot = { surface: string; x: number; y: number; anchor?: Anchor };

/** Deepest anchor kept: deeper clicks anchor to their ancestor at this depth. */
const MAX_DEPTH = 24;

const clamp01 = (n: number) => (Number.isFinite(n) ? Math.min(1, Math.max(0, n)) : 0);

/** The comment target for a spot. */
export function spotTarget(s: Spot): string {
  const base = `pin:${s.surface}@${clamp01(s.x).toFixed(4)},${clamp01(s.y).toFixed(4)}`;
  const a = s.anchor;
  return a && a.path.length ? `${base};${a.path.join(".")}:${clamp01(a.x).toFixed(4)}:${clamp01(a.y).toFixed(4)}` : base;
}

function parseAnchor(text: string): Anchor | undefined {
  const [p, xs, ys, extra] = text.split(":");
  if (extra !== undefined || !p || !/^\d+(\.\d+)*$/.test(p)) return undefined;
  const x = Number(xs);
  const y = Number(ys);
  if (xs === "" || ys === "" || !Number.isFinite(x) || !Number.isFinite(y)) return undefined;
  return { path: p.split(".").map(Number).slice(0, MAX_DEPTH), x: clamp01(x), y: clamp01(y) };
}

/** The spot a position pin's target names, or null for anything else. */
export function parseSpot(target: string): Spot | null {
  if (!target.startsWith("pin:")) return null;
  const at = target.lastIndexOf("@");
  if (at < 5) return null;
  const surface = target.slice(4, at);
  const [coords, anchorText] = target.slice(at + 1).split(";", 2);
  const [xs, ys, extra] = coords.split(",");
  if (extra !== undefined) return null;
  const x = Number(xs);
  const y = Number(ys);
  if (!surface || xs === "" || ys === "" || !Number.isFinite(x) || !Number.isFinite(y)) return null;
  const anchor = anchorText ? parseAnchor(anchorText) : undefined;
  return anchor ? { surface, x: clamp01(x), y: clamp01(y), anchor } : { surface, x: clamp01(x), y: clamp01(y) };
}

/** The anchor for a click on `el` inside `surface`, or undefined when `el`
 *  isn't inside it. */
export function anchorFor(surface: Element, el: Element, clientX: number, clientY: number): Anchor | undefined {
  const chain: Element[] = [];
  for (let e: Element | null = el; e && e !== surface; e = e.parentElement) chain.unshift(e);
  if (!chain.length || chain[0].parentElement !== surface) return undefined;
  const kept = chain.slice(0, MAX_DEPTH);
  const path = kept.map((e) => Array.prototype.indexOf.call(e.parentElement!.children, e) as number);
  const r = kept[kept.length - 1].getBoundingClientRect();
  if (!r.width || !r.height) return undefined;
  return { path, ...spotIn(r, clientX, clientY) };
}

/** The element an anchor names, or null when the page changed under it. */
export function resolveAnchor(surface: Element, a: Anchor): Element | null {
  let e: Element | null = surface;
  for (const i of a.path) {
    e = e?.children[i] ?? null;
    if (!e) return null;
  }
  return e === surface ? null : e;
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
