// Overheads: a top-down plan of one setup, where each department marks its
// gear. People place everything; a plan can start from a shot's 3D blocking
// (its people, props, and camera come along) or from an empty floor.
//
// Same floor as blocking.ts: meters, x right, z down the page, a turn of 0
// faces up and turns go clockwise. The drawing is plain SVG, so the same
// markup shows in the app, in thumbnails, and in the PDF.

import { FOOTPRINT, fovs, makeThing, readStage, type Stage, type Thing, type ThingKind } from "./blocking";

export type Dept = "camera" | "lighting" | "grip" | "sound" | "notes";

export type GearKind =
  | "camera" | "monitor" | "dolly" | "track"
  | "light" | "panel" | "softbox" | "practical" | "power"
  | "cstand" | "flag" | "diffusion" | "bounce"
  | "boom" | "cart"
  | "note" | "arrow";

export interface Gear {
  id: string;
  kind: GearKind;
  dept: Dept;
  /** Shown in the key, such as "Key light" or "A camera". */
  label: string;
  x: number;
  z: number;
  turn: number;
  /** 1 is normal; dolly track and arrows use it as their length in meters. */
  size: number;
  /** Lights: how wide the beam spreads, in degrees. */
  spread?: number;
  /** Cameras: focal length in mm, for the view wedge. */
  lens?: number;
  /** The equipment list row it stands for. */
  equipment?: string;
}

export interface Plan {
  v: 1;
  /** People, props, and walls: from the 3D blocking, or placed here. */
  set: Thing[];
  gear: Gear[];
}

export const DEPTS: Array<{ id: Dept; label: string; color: string; equipment: string }> = [
  { id: "camera", label: "Camera", color: "#3e63dd", equipment: "Camera" },
  { id: "lighting", label: "Lighting", color: "#e5871a", equipment: "Grip and electric" },
  { id: "grip", label: "Grip", color: "#8e4ec6", equipment: "Grip and electric" },
  { id: "sound", label: "Sound", color: "#12a594", equipment: "Sound" },
  { id: "notes", label: "Notes", color: "#6f6e77", equipment: "" },
];

export const deptOf = (d: Dept) => DEPTS.find((x) => x.id === d) ?? DEPTS[4];

export const GEAR: Array<{ kind: GearKind; dept: Dept; label: string; size?: number; spread?: number }> = [
  { kind: "camera", dept: "camera", label: "Camera" },
  { kind: "monitor", dept: "camera", label: "Monitor" },
  { kind: "dolly", dept: "grip", label: "Dolly" },
  { kind: "track", dept: "grip", label: "Dolly track", size: 3 },
  { kind: "light", dept: "lighting", label: "Light", spread: 40 },
  { kind: "panel", dept: "lighting", label: "LED panel", spread: 90 },
  { kind: "softbox", dept: "lighting", label: "Softbox", spread: 100 },
  { kind: "practical", dept: "lighting", label: "Practical lamp" },
  { kind: "power", dept: "lighting", label: "Power" },
  { kind: "cstand", dept: "grip", label: "C-stand" },
  { kind: "flag", dept: "grip", label: "Flag" },
  { kind: "diffusion", dept: "grip", label: "Diffusion frame" },
  { kind: "bounce", dept: "grip", label: "Bounce board" },
  { kind: "boom", dept: "sound", label: "Boom mic" },
  { kind: "cart", dept: "sound", label: "Sound cart" },
  { kind: "note", dept: "notes", label: "Note" },
  { kind: "arrow", dept: "notes", label: "Move", size: 2 },
];

export const gearInfo = (k: GearKind) => GEAR.find((g) => g.kind === k)!;
const LIGHTS: GearKind[] = ["light", "panel", "softbox"];
export function isLight(k: GearKind): boolean {
  return LIGHTS.includes(k);
}

let seq = 0;
const newId = () => `${Date.now().toString(36)}${(seq++).toString(36)}${Math.random().toString(36).slice(2, 6)}`;

export function newPlan(): Plan {
  return { v: 1, set: [], gear: [] };
}

/**
 * A saved plan, checked field by field (it may come from another computer,
 * and it is drawn as markup), or an empty one when it can't be read.
 */
export function readPlan(json: string): Plan {
  if (!json) return newPlan();
  try {
    const p = JSON.parse(json) as Partial<Plan>;
    const num = (x: unknown, d: number) => (typeof x === "number" && isFinite(x) ? x : d);
    const str = (x: unknown, max = 60) => (typeof x === "string" ? x.slice(0, max) : "");
    const set = readStage(JSON.stringify({ things: Array.isArray(p.set) ? p.set : [] })).things;
    const gear = (Array.isArray(p.gear) ? p.gear : [])
      .filter((g): g is Gear => !!g && typeof g === "object" && GEAR.some((x) => x.kind === g.kind))
      .map((g) => {
        const info = gearInfo(g.kind);
        return {
          id: str(g.id, 80) || newId(),
          kind: g.kind,
          dept: DEPTS.some((d) => d.id === g.dept) ? g.dept : info.dept,
          label: str(g.label),
          x: num(g.x, 0),
          z: num(g.z, 0),
          turn: num(g.turn, 0),
          size: Math.min(20, Math.max(0.3, num(g.size, info.size ?? 1))),
          ...(isLight(g.kind) ? { spread: Math.min(170, Math.max(5, num(g.spread, info.spread ?? 40))) } : {}),
          ...(g.kind === "camera" ? { lens: Math.min(400, Math.max(8, num(g.lens, 35))) } : {}),
          ...(typeof g.equipment === "string" && g.equipment ? { equipment: g.equipment.slice(0, 80) } : {}),
        } satisfies Gear;
      });
    return { v: 1, set, gear };
  } catch {
    return newPlan();
  }
}

export function makeGear(kind: GearKind, at: { x: number; z: number }, plan: Plan): Gear {
  const info = gearInfo(kind);
  const same = plan.gear.filter((g) => g.kind === kind).length;
  const label = kind === "camera" ? `${String.fromCharCode(65 + Math.min(25, same))} camera` : info.label;
  return {
    id: newId(), kind, dept: info.dept, label, x: at.x, z: at.z, turn: 0, size: info.size ?? 1,
    ...(info.spread ? { spread: info.spread } : {}),
    ...(kind === "camera" ? { lens: 35 } : {}),
  };
}

export function makeSetPiece(kind: ThingKind, at: { x: number; z: number }, plan: Plan, label = ""): Thing {
  return makeThing(kind, { v: 1, things: plan.set, camera: { x: 0, z: 0, height: 1.6, pan: 0, tilt: 0, roll: 0, lens: 35, aspect: "16:9" }, names: true } as Stage, at, label);
}

/**
 * The set and camera from a 3D blocking stage. Gear already on the plan
 * stays; the blocking's camera replaces the "A camera" it brought before.
 */
export function fromStage(stageJson: string, keep: Plan = newPlan()): Plan {
  const stage = readStage(stageJson);
  const c = stage.camera;
  const cam: Gear = {
    id: keep.gear.find((g) => g.kind === "camera" && g.label === "A camera")?.id ?? newId(),
    kind: "camera", dept: "camera", label: "A camera", x: c.x, z: c.z, turn: c.pan, size: 1, lens: c.lens,
  };
  const others = keep.gear.filter((g) => g.id !== cam.id);
  const old = keep.gear.find((g) => g.id === cam.id);
  return {
    v: 1,
    set: structuredClone(stage.things),
    gear: [{ ...cam, equipment: old?.equipment }, ...others],
  };
}

/** The area the plan covers, with room around it, in meters. */
export function bounds(plan: Plan): { x: number; z: number; w: number; h: number } {
  const pts: Array<[number, number, number]> = [
    ...plan.set.map((t): [number, number, number] => [t.x, t.z, Math.max(...FOOTPRINT[t.kind]) * t.scale / 2]),
    ...plan.gear.map((g): [number, number, number] => [g.x, g.z, g.kind === "track" || g.kind === "arrow" ? g.size : 0.6]),
  ];
  if (!pts.length) return { x: -4, z: -4, w: 8, h: 8 };
  let [x0, z0, x1, z1] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const [x, z, r] of pts) {
    x0 = Math.min(x0, x - r);
    z0 = Math.min(z0, z - r);
    x1 = Math.max(x1, x + r);
    z1 = Math.max(z1, z + r);
  }
  const pad = 0.9;
  let w = Math.max(5, x1 - x0 + pad * 2);
  let h = Math.max(3.5, z1 - z0 + pad * 2);
  // Landscape, like the page it prints on.
  if (w < h * 1.3) w = h * 1.3;
  else if (h < w / 1.6) h = w / 1.6;
  return { x: (x0 + x1) / 2 - w / 2, z: (z0 + z1) / 2 - h / 2, w, h };
}

const esc = (s: string) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
const n = (v: number) => Math.round(v * 1000) / 1000;

/** A set piece at the origin, facing up. */
export function setPieceSvg(t: Thing): string {
  const [w0, d0] = FOOTPRINT[t.kind];
  const w = w0 * t.scale;
  const d = d0 * t.scale;
  if (t.kind === "person") {
    return `<ellipse rx="${n(0.27 * t.scale)}" ry="${n(0.16 * t.scale)}" fill="${t.color}"/>` +
      `<circle r="${n(0.11 * t.scale)}" fill="${t.color}" stroke="#fff" stroke-width="0.03"/>` +
      `<path d="M-0.06,${n(-0.1 * t.scale)} L0,${n(-0.22 * t.scale)} L0.06,${n(-0.1 * t.scale)} Z" fill="#222"/>`;
  }
  if (t.kind === "door") {
    // The door leaf and the arc it swings through.
    return `<rect x="${n(-w / 2)}" y="${n(-d / 2)}" width="${n(w)}" height="${n(d)}" fill="${t.color}"/>` +
      `<path d="M${n(-w / 2)},0 A${n(w)},${n(w)} 0 0 1 ${n(w / 2)},${n(-w)}" fill="none" stroke="#999" stroke-width="0.02" stroke-dasharray="0.08 0.06"/>`;
  }
  return `<rect x="${n(-w / 2)}" y="${n(-d / 2)}" width="${n(w)}" height="${n(d)}" rx="0.04" fill="${t.color}"/>` +
    `<line x1="${n(-w / 2)}" x2="${n(w / 2)}" y1="${n(-d / 2)}" y2="${n(-d / 2)}" stroke="#222" stroke-width="0.04"/>`;
}

/** The beam or view wedge of a light or camera, drawn under everything. */
export function wedgeSvg(g: Gear): string {
  const c = deptOf(g.dept).color;
  if (g.kind === "camera") {
    const half = fovs({ x: 0, z: 0, height: 1.6, pan: 0, tilt: 0, roll: 0, lens: g.lens ?? 35, aspect: "16:9" }).h / 2;
    const L = 6;
    const s = Math.tan(half) * L;
    return `<path d="M0,0 L${n(-s)},${-L} L${n(s)},${-L} Z" fill="${c}" fill-opacity="0.08" stroke="${c}" stroke-opacity="0.4" stroke-width="0.025"/>`;
  }
  if (isLight(g.kind)) {
    const half = ((g.spread ?? 40) * Math.PI) / 360;
    const L = 3.2;
    const s = Math.tan(Math.min(half, 1.45)) * L;
    return `<path d="M0,0 L${n(-s)},${-L} L${n(s)},${-L} Z" fill="${c}" fill-opacity="0.12" stroke="none"/>`;
  }
  return "";
}

/** A piece of gear at the origin, facing up. */
export function gearSvg(g: Gear): string {
  const c = deptOf(g.dept).color;
  const s = g.size;
  switch (g.kind) {
    case "camera":
      return `<rect x="-0.28" y="-0.05" width="0.56" height="0.4" rx="0.06" fill="${c}"/>` +
        `<path d="M-0.16,-0.05 L-0.24,-0.3 L0.24,-0.3 L0.16,-0.05 Z" fill="${c}"/>`;
    case "monitor":
      return `<rect x="-0.3" y="-0.06" width="0.6" height="0.12" rx="0.02" fill="${c}"/><line x1="0" y1="0.06" x2="0" y2="0.25" stroke="${c}" stroke-width="0.04"/>`;
    case "dolly":
      return `<rect x="-0.35" y="-0.5" width="0.7" height="1" rx="0.08" fill="none" stroke="${c}" stroke-width="0.06"/>` +
        [-0.35, 0.35].flatMap((x) => [-0.45, 0.45].map((z) => `<circle cx="${x}" cy="${z}" r="0.07" fill="${c}"/>`)).join("");
    case "track": {
      const L = s;
      const ties = Array.from({ length: Math.max(2, Math.round(L / 0.4) + 1) }, (_, i) => -L / 2 + (L * i) / Math.max(1, Math.round(L / 0.4)))
        .map((z) => `<line x1="-0.32" x2="0.32" y1="${n(z)}" y2="${n(z)}" stroke="${c}" stroke-width="0.03"/>`).join("");
      return `<line x1="-0.24" x2="-0.24" y1="${n(-L / 2)}" y2="${n(L / 2)}" stroke="${c}" stroke-width="0.05"/>` +
        `<line x1="0.24" x2="0.24" y1="${n(-L / 2)}" y2="${n(L / 2)}" stroke="${c}" stroke-width="0.05"/>` + ties;
    }
    case "light":
      return `<circle r="${n(0.22 * s)}" fill="${c}"/><rect x="${n(-0.2 * s)}" y="${n(-0.32 * s)}" width="${n(0.4 * s)}" height="${n(0.12 * s)}" fill="${c}"/>`;
    case "panel":
      return `<rect x="${n(-0.4 * s)}" y="${n(-0.1 * s)}" width="${n(0.8 * s)}" height="${n(0.16 * s)}" rx="0.03" fill="${c}"/>`;
    case "softbox":
      return `<path d="M${n(-0.18 * s)},${n(0.12 * s)} L${n(-0.45 * s)},${n(-0.25 * s)} L${n(0.45 * s)},${n(-0.25 * s)} L${n(0.18 * s)},${n(0.12 * s)} Z" fill="${c}"/>`;
    case "practical":
      return `<circle r="${n(0.5 * s)}" fill="${c}" fill-opacity="0.15"/><circle r="${n(0.14 * s)}" fill="${c}"/>`;
    case "power":
      return `<rect x="-0.3" y="-0.22" width="0.6" height="0.44" rx="0.05" fill="${c}"/><path d="M0.04,-0.16 L-0.1,0.03 L0,0.03 L-0.04,0.16 L0.1,-0.03 L0,-0.03 Z" fill="#fff"/>`;
    case "cstand":
      return [0, 120, 240].map((a) => `<line x1="0" y1="0" x2="${n(Math.sin((a * Math.PI) / 180) * 0.3 * s)}" y2="${n(-Math.cos((a * Math.PI) / 180) * 0.3 * s)}" stroke="${c}" stroke-width="0.05"/>`).join("") +
        `<circle r="0.07" fill="${c}"/>`;
    case "flag":
      return `<rect x="${n(-0.45 * s)}" y="-0.05" width="${n(0.9 * s)}" height="0.1" fill="#222"/>`;
    case "diffusion":
      return `<rect x="${n(-0.6 * s)}" y="-0.05" width="${n(1.2 * s)}" height="0.1" fill="#fff" stroke="${c}" stroke-width="0.03" stroke-dasharray="0.08 0.05"/>`;
    case "bounce":
      return `<rect x="${n(-0.5 * s)}" y="-0.04" width="${n(1 * s)}" height="0.08" fill="#fff" stroke="${c}" stroke-width="0.03"/>`;
    case "boom":
      return `<line x1="0" y1="0.4" x2="0" y2="-0.9" stroke="${c}" stroke-width="0.04"/><ellipse cy="-0.95" rx="0.06" ry="0.16" fill="${c}"/><circle cy="0.4" r="0.1" fill="${c}"/>`;
    case "cart":
      return `<rect x="-0.4" y="-0.3" width="0.8" height="0.6" rx="0.06" fill="${c}"/>`;
    case "note":
      return `<circle r="0.12" fill="${c}"/>`;
    case "arrow": {
      const L = s;
      return `<line x1="0" y1="${n(L / 2)}" x2="0" y2="${n(-L / 2 + 0.2)}" stroke="${c}" stroke-width="0.06" stroke-dasharray="0.15 0.08"/>` +
        `<path d="M-0.16,${n(-L / 2 + 0.22)} L0,${n(-L / 2)} L0.16,${n(-L / 2 + 0.22)} Z" fill="${c}"/>`;
    }
  }
}

/** Where a gear's number badge sits, so it doesn't cover the shape. */
export function badgeAt(g: Gear): { x: number; z: number } {
  return { x: g.x + 0.42, z: g.z - 0.42 };
}

export function badgeSvg(g: Gear, number: number): string {
  const b = badgeAt(g);
  const c = deptOf(g.dept).color;
  return `<circle cx="${n(b.x)}" cy="${n(b.z)}" r="0.2" fill="#fff" stroke="${c}" stroke-width="0.04"/>` +
    `<text x="${n(b.x)}" y="${n(b.z + 0.075)}" text-anchor="middle" font-family="Atkinson Hyperlegible, sans-serif" font-weight="700" font-size="0.21" fill="#222">${number}</text>`;
}

function nameSvg(x: number, z: number, text: string, size = 0.3): string {
  return `<text x="${n(x)}" y="${n(z)}" text-anchor="middle" font-family="Atkinson Hyperlegible, sans-serif" font-weight="700" font-size="${size}" fill="#222" stroke="#fff" stroke-width="0.07" paint-order="stroke">${esc(text)}</text>`;
}

/** The whole plan as a standalone SVG: for thumbnails and the PDF. */
export function planSvg(plan: Plan, hidden: Dept[] = []): string {
  const b = bounds(plan);
  const gear = plan.gear.map((g, i) => ({ g, i })).filter(({ g }) => !hidden.includes(g.dept));
  const at = (x: number, z: number, turn: number, inner: string) => `<g transform="translate(${n(x)} ${n(z)}) rotate(${n(turn)})">${inner}</g>`;
  const grid: string[] = [];
  for (let x = Math.ceil(b.x); x <= b.x + b.w; x++) grid.push(`<line x1="${x}" x2="${x}" y1="${n(b.z)}" y2="${n(b.z + b.h)}"/>`);
  for (let z = Math.ceil(b.z); z <= b.z + b.h; z++) grid.push(`<line y1="${z}" y2="${z}" x1="${n(b.x)}" x2="${n(b.x + b.w)}"/>`);
  const sx = b.x + 0.4;
  const sz = b.z + b.h - 0.35;
  return [
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${n(b.x)} ${n(b.z)} ${n(b.w)} ${n(b.h)}" width="${Math.round(b.w * 100)}" height="${Math.round(b.h * 100)}">`,
    `<rect x="${n(b.x)}" y="${n(b.z)}" width="${n(b.w)}" height="${n(b.h)}" fill="#fff"/>`,
    `<g stroke="#e4e4e7" stroke-width="0.015">${grid.join("")}</g>`,
    ...gear.map(({ g }) => at(g.x, g.z, g.turn, wedgeSvg(g))),
    ...plan.set.map((t) => at(t.x, t.z, t.turn, setPieceSvg(t))),
    ...gear.map(({ g }) => at(g.x, g.z, g.turn, gearSvg(g))),
    ...plan.set.filter((t) => t.label).map((t) => nameSvg(t.x, t.z + 0.55 * Math.max(1, t.scale) + (t.kind === "car" ? 2 : 0), t.label)),
    ...gear.filter(({ g }) => g.kind === "note" && g.label).map(({ g }) => nameSvg(g.x, g.z + 0.42, g.label, 0.26)),
    ...gear.map(({ g, i }) => badgeSvg(g, i + 1)),
    `<g stroke="#222" stroke-width="0.03"><line x1="${n(sx)}" x2="${n(sx + 1)}" y1="${n(sz)}" y2="${n(sz)}"/><line x1="${n(sx)}" x2="${n(sx)}" y1="${n(sz - 0.08)}" y2="${n(sz + 0.08)}"/><line x1="${n(sx + 1)}" x2="${n(sx + 1)}" y1="${n(sz - 0.08)}" y2="${n(sz + 0.08)}"/></g>`,
    `<text x="${n(sx + 0.5)}" y="${n(sz - 0.12)}" text-anchor="middle" font-family="Atkinson Hyperlegible, sans-serif" font-size="0.2" fill="#222">1 m</text>`,
    `</svg>`,
  ].join("");
}
