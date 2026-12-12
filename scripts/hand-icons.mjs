// @ts-nocheck: a build-time Vite plugin, plain JavaScript (checked by running it).
// Redraws every Lucide icon "by hand" when the app is built (the "quick pen"
// style Jonathan picked for the Paper look, 2026-12-12): the same shapes and
// line weight, with a gentle wobble along each line, open strokes running a
// little past their ends, and closed shapes whose start overlaps their end.
//
// It runs as a Vite plugin on @lucide/svelte's icon files, so every icon the
// app uses (now or later) is redrawn, with nothing to keep in step by hand.
// Each icon is drawn the same way every time (the wobble is seeded by its name).

import { svgPathProperties } from "svg-path-properties";

const STEP = 0.35; // sample spacing, in the icon's 24-unit grid
const AMP = 0.2; // wobble size
const FREQ = 0.45; // wobble waviness
const OVERSHOOT = 1.1; // how far open strokes run past their ends
const LAP = 1.6; // how far a closed shape's start runs over its end

/** A small seeded random generator, so each icon always comes out the same. */
function random(seedText) {
  let seed = 7;
  for (const ch of seedText) seed = (seed * 31 + ch.charCodeAt(0)) % 2147483647;
  seed = seed || 1;
  return () => {
    seed = (seed * 16807) % 2147483647;
    return seed / 2147483647;
  };
}

const num = (v, d = 0) => (v === undefined ? d : Number(v));

/** Any Lucide element as path data. */
export function toPathData(tag, a) {
  switch (tag) {
    case "path":
      return a.d;
    case "line":
      return `M${num(a.x1)} ${num(a.y1)}L${num(a.x2)} ${num(a.y2)}`;
    case "polyline":
    case "polygon": {
      const n = String(a.points).trim().split(/[\s,]+/).map(Number);
      let d = `M${n[0]} ${n[1]}`;
      for (let i = 2; i + 1 < n.length; i += 2) d += `L${n[i]} ${n[i + 1]}`;
      return tag === "polygon" ? d + "Z" : d;
    }
    case "circle":
    case "ellipse": {
      const cx = num(a.cx), cy = num(a.cy);
      const rx = tag === "circle" ? num(a.r) : num(a.rx), ry = tag === "circle" ? num(a.r) : num(a.ry);
      return `M${cx - rx} ${cy}A${rx} ${ry} 0 1 0 ${cx + rx} ${cy}A${rx} ${ry} 0 1 0 ${cx - rx} ${cy}Z`;
    }
    case "rect": {
      const x = num(a.x), y = num(a.y), w = num(a.width), h = num(a.height);
      const rx = Math.min(num(a.rx, num(a.ry)), w / 2), ry = Math.min(num(a.ry, num(a.rx)), h / 2);
      if (!rx) return `M${x} ${y}H${x + w}V${y + h}H${x}Z`;
      return (
        `M${x + rx} ${y}H${x + w - rx}A${rx} ${ry} 0 0 1 ${x + w} ${y + ry}V${y + h - ry}` +
        `A${rx} ${ry} 0 0 1 ${x + w - rx} ${y + h}H${x + rx}A${rx} ${ry} 0 0 1 ${x} ${y + h - ry}` +
        `V${y + ry}A${rx} ${ry} 0 0 1 ${x + rx} ${y}Z`
      );
    }
    default:
      return null;
  }
}

/** The separate strokes in path data, as lists of points along each. */
function strokes(d) {
  const parts = new svgPathProperties(d).getParts();
  const groups = [];
  for (const p of parts) {
    const last = groups.at(-1);
    const prev = last?.at(-1);
    if (prev && Math.hypot(prev.end.x - p.start.x, prev.end.y - p.start.y) < 0.01) last.push(p);
    else groups.push([p]);
  }
  return groups.map((g) => {
    const length = g.reduce((s, p) => s + p.length, 0);
    const pts = [{ x: g[0].start.x, y: g[0].start.y }];
    for (const p of g) {
      const n = Math.max(1, Math.ceil(p.length / STEP));
      for (let i = 1; i <= n; i++) {
        const q = p.getPointAtLength((p.length * i) / n);
        pts.push({ x: q.x, y: q.y });
      }
    }
    const end = pts.at(-1);
    const closed = length > 1 && Math.hypot(end.x - pts[0].x, end.y - pts[0].y) < 0.05;
    return { pts, length, closed };
  });
}

function wobble(pts, rnd) {
  const a1 = rnd() * 6.283, a2 = rnd() * 6.283;
  let along = 0;
  return pts.map((p, i) => {
    if (i) along += Math.hypot(p.x - pts[i - 1].x, p.y - pts[i - 1].y);
    const q = pts[Math.min(i + 1, pts.length - 1)], r = pts[Math.max(i - 1, 0)];
    const tx = q.x - r.x, ty = q.y - r.y, l = Math.hypot(tx, ty) || 1;
    const off = AMP * (Math.sin(along * FREQ + a1) * 0.65 + Math.sin(along * FREQ * 2.3 + a2) * 0.35);
    return { x: p.x - (ty / l) * off, y: p.y + (tx / l) * off };
  });
}

function extend(p, q, by) {
  const dx = p.x - q.x, dy = p.y - q.y, l = Math.hypot(dx, dy) || 1;
  return { x: p.x + (dx / l) * by, y: p.y + (dy / l) * by };
}

const f = (v) => +v.toFixed(2);
const line = (pts) => "M" + pts.map((p) => `${f(p.x)} ${f(p.y)}`).join("L");

/** One element of an icon, redrawn by hand, as path data (or null to keep it as is). */
export function handDraw(tag, attrs, seedText) {
  const d = toPathData(tag, attrs);
  if (!d) return null;
  const rnd = random(seedText);
  const out = [];
  for (const s of strokes(d)) {
    // Dots and tiny marks stay exactly as they are.
    if (s.length < 1) {
      out.push(line([s.pts[0], s.pts.at(-1)]));
      continue;
    }
    let pts = wobble(s.pts, rnd);
    if (s.closed) {
      // The pen comes back around and runs a little past where it started.
      const k = Math.min(pts.length - 1, Math.ceil(Math.min(LAP, s.length * 0.15) / STEP));
      pts = [...pts, ...pts.slice(1, k + 1).map((p) => ({ x: p.x + 0.15, y: p.y + 0.12 }))];
    } else {
      const by = Math.min(OVERSHOOT, s.length * 0.2);
      pts = [extend(pts[0], pts[Math.min(3, pts.length - 1)], by), ...pts, extend(pts.at(-1), pts[Math.max(pts.length - 4, 0)], by)];
    }
    out.push(line(pts));
  }
  return out.join("");
}

/** An icon's node list, every element redrawn. */
export function handDrawIcon(name, node) {
  return node.map(([tag, attrs], i) => {
    try {
      const d = handDraw(tag, attrs, `${name}:${i}`);
      if (!d || /NaN|Infinity/.test(d)) return [tag, attrs];
      const { key } = attrs;
      return ["path", key ? { d, key } : { d }];
    } catch {
      return [tag, attrs];
    }
  });
}

const ICON_FILE = /@lucide[\\/]svelte[\\/]dist[\\/]icons[\\/][^\\/]+\.svelte$/;
const DATA = /__iconData = (\{.*?\});/s;

/** The Vite plugin: rewrites each Lucide icon file's drawing before Svelte compiles it. */
export function handIcons() {
  return {
    name: "prepro-hand-icons",
    enforce: "pre",
    transform(code, id) {
      if (!ICON_FILE.test(id.split("?")[0])) return null;
      const m = code.match(DATA);
      if (!m) return null;
      const data = JSON.parse(m[1]);
      data.node = handDrawIcon(data.name, data.node);
      return { code: code.replace(m[0], `__iconData = ${JSON.stringify(data)};`), map: null };
    },
  };
}
