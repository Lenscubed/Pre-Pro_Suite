// 3D blocking for storyboards: what a person placed on a simple stage
// (mannequins and basic props) and where they put the camera. The app never
// places or poses anything by itself; this only stores and measures what
// the person set up, so a saved view can fill in the shot's lens, size, and
// angle when they ask.
//
// Units are meters and degrees. The floor is x (right) and z (toward the
// viewer in the plan, "down"); y is up. A turn of 0 faces -z ("up" in the
// plan), and turns go clockwise when seen from above.

export type ThingKind = "person" | "box" | "chair" | "table" | "door" | "car" | "wall";

export type PoseName = "stand" | "walk" | "sit" | "point" | "arms-up" | "kneel";

export interface Thing {
  id: string;
  kind: ThingKind;
  /** A name the person typed, such as a character's name. */
  label: string;
  x: number;
  z: number;
  /** Which way it faces, in degrees. */
  turn: number;
  /** 1 is life size. */
  scale: number;
  color: string;
  /** People only. */
  pose?: PoseName;
  /** People only: head turn and arm raises, in degrees. */
  head?: number;
  leftArm?: number;
  rightArm?: number;
}

export interface StageCamera {
  x: number;
  z: number;
  /** Lens height above the floor. */
  height: number;
  /** Which way it looks, like a thing's turn. */
  pan: number;
  /** Up is positive. */
  tilt: number;
  /** Sideways lean, for a Dutch angle. */
  roll: number;
  /** Focal length in mm, on a Super 35 sensor. */
  lens: number;
  /** Width over height, such as "16:9" or "2.39:1". */
  aspect: string;
}

export interface Stage {
  v: 1;
  things: Thing[];
  camera: StageCamera;
  /** Draw names over people in the saved picture. */
  names: boolean;
  /** Sky preset (SKIES); "" is the plain studio backdrop. */
  sky: SkyName | "";
}

export type SkyName = "day" | "overcast" | "golden" | "dusk" | "night" | "dawn";

/** Sky colors for the 3D view, to show the time of day at a glance. */
export const SKIES: Array<{ value: SkyName | ""; label: string; top: string; horizon: string; sun: string; sunLevel: number; fill: number }> = [
  { value: "", label: "Plain", top: "#eceae4", horizon: "#eceae4", sun: "#ffffff", sunLevel: 1.6, fill: 1.7 },
  { value: "day", label: "Day", top: "#6fa6dc", horizon: "#dcebf5", sun: "#fff6e8", sunLevel: 1.7, fill: 1.6 },
  { value: "overcast", label: "Overcast", top: "#a3abb3", horizon: "#dadcdd", sun: "#f2f4f6", sunLevel: 0.7, fill: 2 },
  { value: "golden", label: "Golden hour", top: "#8ea2cf", horizon: "#f7c88a", sun: "#ffc07a", sunLevel: 1.5, fill: 1.3 },
  { value: "dusk", label: "Dusk", top: "#2c3566", horizon: "#d3889a", sun: "#ff9f8a", sunLevel: 0.7, fill: 1 },
  { value: "dawn", label: "Dawn", top: "#7489bd", horizon: "#f4c2ad", sun: "#ffd7c2", sunLevel: 1, fill: 1.3 },
  { value: "night", label: "Night", top: "#070b1d", horizon: "#1f2b4d", sun: "#9db4ff", sunLevel: 0.6, fill: 1.05 },
];

export function skyOf(name: string) {
  return SKIES.find((s) => s.value === name) ?? SKIES[0];
}

/**
 * A sky to start with, from the scene heading's time of day ("NIGHT",
 * "DUSK") and the call sheet's weather when someone typed it.
 */
export function autoSky(time: string | null | undefined, weather = ""): SkyName | "" {
  const t = (time ?? "").toUpperCase();
  const grey = /rain|cloud|overcast|storm|fog|mist|snow|drizzle|shower|grey|gray/i.test(weather);
  if (/NIGHT|MIDNIGHT/.test(t)) return "night";
  if (/DUSK|EVENING|TWILIGHT/.test(t)) return "dusk";
  if (/SUNSET|MAGIC HOUR|GOLDEN/.test(t)) return grey ? "overcast" : "golden";
  if (/DAWN|SUNRISE/.test(t)) return grey ? "overcast" : "dawn";
  if (/DAY|MORNING|NOON|AFTERNOON/.test(t)) return grey ? "overcast" : "day";
  return "";
}

export const KINDS: Array<{ kind: ThingKind; label: string }> = [
  { kind: "person", label: "Person" },
  { kind: "box", label: "Box" },
  { kind: "chair", label: "Chair" },
  { kind: "table", label: "Table" },
  { kind: "door", label: "Door" },
  { kind: "car", label: "Car" },
  { kind: "wall", label: "Wall" },
];

export const POSES: Array<{ value: PoseName; label: string }> = [
  { value: "stand", label: "Standing" },
  { value: "walk", label: "Walking" },
  { value: "sit", label: "Sitting" },
  { value: "point", label: "Pointing" },
  { value: "arms-up", label: "Arms up" },
  { value: "kneel", label: "Kneeling" },
];

export const LENSES = [12, 18, 24, 28, 35, 40, 50, 65, 85, 100, 135];

export const ASPECTS: Array<{ value: string; label: string; ratio: number }> = [
  { value: "16:9", label: "16:9 (HD video)", ratio: 16 / 9 },
  { value: "1.85:1", label: "1.85:1 (flat)", ratio: 1.85 },
  { value: "2.39:1", label: "2.39:1 (scope)", ratio: 2.39 },
  { value: "4:3", label: "4:3", ratio: 4 / 3 },
  { value: "1:1", label: "1:1 (square)", ratio: 1 },
  { value: "9:16", label: "9:16 (phone, upright)", ratio: 9 / 16 },
];

/** Colors for people, so two mannequins are easy to tell apart. */
export const PERSON_COLORS = ["#5b7bd5", "#d9644a", "#3f9b6e", "#b65bc9", "#d4a13a", "#4aa3b8"];
export const PROP_COLOR = "#a8a29a";

/** Footprint (width along x, depth along z) at scale 1, for the plan. */
export const FOOTPRINT: Record<ThingKind, [number, number]> = {
  person: [0.5, 0.3],
  box: [0.6, 0.6],
  chair: [0.5, 0.5],
  table: [1.4, 0.8],
  door: [1.0, 0.12],
  car: [1.8, 4.4],
  wall: [3.0, 0.12],
};

export function aspectRatio(a: string): number {
  return ASPECTS.find((x) => x.value === a)?.ratio ?? 16 / 9;
}

/** Super 35 sensor width; the height follows the aspect ratio. */
const SENSOR_W = 24.89;

export function fovs(cam: StageCamera): { h: number; v: number } {
  const h = 2 * Math.atan(SENSOR_W / (2 * Math.max(1, cam.lens)));
  const v = 2 * Math.atan(Math.tan(h / 2) / aspectRatio(cam.aspect));
  return { h, v };
}

export function newStage(): Stage {
  return {
    v: 1,
    things: [],
    camera: { x: 0, z: 5, height: 1.6, pan: 0, tilt: 0, roll: 0, lens: 35, aspect: "16:9" },
    names: false,
    sky: "",
  };
}

/** A saved stage, or a new one when it can't be read. */
export function readStage(json: string): Stage {
  const fresh = newStage();
  if (!json) return fresh;
  try {
    const v = JSON.parse(json);
    if (!v || typeof v !== "object" || !Array.isArray(v.things)) return fresh;
    const num = (x: unknown, d: number) => (typeof x === "number" && isFinite(x) ? x : d);
    const kinds = new Set(KINDS.map((k) => k.kind));
    const poses = new Set(POSES.map((p) => p.value));
    const c = v.camera ?? {};
    return {
      v: 1,
      names: !!v.names,
      sky: SKIES.some((k) => k.value === v.sky) ? v.sky : "",
      camera: {
        x: num(c.x, fresh.camera.x),
        z: num(c.z, fresh.camera.z),
        height: num(c.height, fresh.camera.height),
        pan: num(c.pan, 0),
        tilt: num(c.tilt, 0),
        roll: num(c.roll, 0),
        lens: num(c.lens, 35),
        aspect: ASPECTS.some((a) => a.value === c.aspect) ? c.aspect : "16:9",
      },
      things: v.things
        .filter((t: Thing) => t && kinds.has(t.kind))
        .map((t: Thing) => ({
          id: typeof t.id === "string" ? t.id : crypto.randomUUID(),
          kind: t.kind,
          label: typeof t.label === "string" ? t.label.slice(0, 60) : "",
          x: num(t.x, 0),
          z: num(t.z, 0),
          turn: num(t.turn, 0),
          scale: Math.min(3, Math.max(0.3, num(t.scale, 1))),
          // Only a plain hex color: these go into drawings as markup.
          color: typeof t.color === "string" && /^#[0-9a-f]{3,8}$/i.test(t.color) ? t.color : PROP_COLOR,
          ...(t.kind === "person"
            ? { pose: poses.has(t.pose as PoseName) ? t.pose : "stand", head: num(t.head, 0), leftArm: num(t.leftArm, 0), rightArm: num(t.rightArm, 0) }
            : {}),
        })),
    };
  } catch {
    return fresh;
  }
}

/** How tall a person stands in this pose, in meters at scale 1, and where their eyes are. */
export function personHeight(t: Thing): { top: number; eyes: number } {
  const s = t.scale;
  switch (t.pose) {
    case "sit":
      return { top: 1.3 * s, eyes: 1.18 * s };
    case "kneel":
      return { top: 1.25 * s, eyes: 1.13 * s };
    case "arms-up":
      return { top: 1.75 * s, eyes: 1.63 * s };
    default:
      return { top: 1.75 * s, eyes: 1.63 * s };
  }
}

const rad = (d: number) => (d * Math.PI) / 180;

/** A point in camera space: right, up, and forward distance. */
function toCamera(cam: StageCamera, x: number, y: number, z: number): { r: number; u: number; f: number } {
  const dx = x - cam.x;
  const dy = y - cam.height;
  const dz = z - cam.z;
  // Undo the pan (turning about y), then the tilt (about the camera's x).
  const p = rad(cam.pan);
  const fx = Math.sin(p);
  const fz = -Math.cos(p);
  const right = dx * Math.cos(p) + dz * Math.sin(p);
  const ahead = dx * fx + dz * fz;
  const t = rad(cam.tilt);
  const f = ahead * Math.cos(t) + dy * Math.sin(t);
  const u = -ahead * Math.sin(t) + dy * Math.cos(t);
  return { r: right, u, f };
}

/** People the camera sees (their middle is in frame), nearest first. */
export function peopleInView(stage: Stage): Array<{ t: Thing; dist: number }> {
  const cam = stage.camera;
  const { h, v } = fovs(cam);
  return stage.things
    .filter((t) => t.kind === "person")
    .map((t) => {
      const { top } = personHeight(t);
      // In view when the face, chest, or hips are in frame.
      const pts = [0.92, 0.72, 0.5].map((k) => toCamera(cam, t.x, top * k, t.z));
      const inView = pts.some((c) => c.f > 0.2 && Math.abs(Math.atan2(c.r, c.f)) <= h / 2 + 0.02 && Math.abs(Math.atan2(c.u, c.f)) <= v / 2 + 0.02);
      return { t, dist: pts[1].f, inView };
    })
    .filter((x) => x.inView)
    .sort((a, b) => a.dist - b.dist)
    .map(({ t, dist }) => ({ t, dist }));
}

/**
 * The shot size this view would be, from how much of the nearest person
 * the frame covers top to bottom. "" when nobody is in view.
 */
export function shotSize(stage: Stage): string {
  const seen = peopleInView(stage);
  if (!seen.length) return "";
  const near = seen[0];
  const { v } = fovs(stage.camera);
  const frameHeight = 2 * near.dist * Math.tan(v / 2);
  const cover = frameHeight / personHeight(near.t).top;
  let size: string;
  if (cover > 6) size = "EWS";
  else if (cover > 2) size = "WS";
  else if (cover > 1.1) size = "FS";
  else if (cover > 0.75) size = "MWS";
  else if (cover > 0.5) size = "MS";
  else if (cover > 0.3) size = "MCU";
  else if (cover > 0.14) size = "CU";
  else size = "ECU";
  // Two people at a similar distance, framed from the knees up or wider.
  if (seen.length === 2 && ["FS", "MWS", "MS"].includes(size) && seen[1].dist < near.dist * 1.6) return "2S";
  return size;
}

/** Where the camera looks from, in the shot list's words. */
export function shotAngle(stage: Stage): string {
  const cam = stage.camera;
  if (Math.abs(cam.roll) >= 5) return "Dutch angle";
  if (cam.tilt <= -55) return "Overhead";
  const near = peopleInView(stage)[0];
  const eyes = near ? personHeight(near.t).eyes : 1.6;
  if (cam.tilt <= -12 || cam.height > eyes + 0.6) return "High angle";
  if (cam.tilt >= 12 || cam.height < eyes - 0.7) return "Low angle";
  return "Eye level";
}

export function lensText(cam: StageCamera): string {
  return `${Math.round(cam.lens)}mm`;
}

/** Makes a thing of a kind, at a spot, with the next person color. */
export function makeThing(kind: ThingKind, stage: Stage, at: { x: number; z: number }, label = ""): Thing {
  const people = stage.things.filter((t) => t.kind === "person").length;
  const base: Thing = {
    id: crypto.randomUUID(),
    kind,
    label,
    x: Math.round(at.x * 10) / 10,
    z: Math.round(at.z * 10) / 10,
    turn: 0,
    scale: 1,
    color: kind === "person" ? PERSON_COLORS[people % PERSON_COLORS.length] : PROP_COLOR,
  };
  return kind === "person" ? { ...base, pose: "stand", head: 0, leftArm: 0, rightArm: 0, turn: 180 } : base;
}
