// An in-memory stand-in for the Rust core, used when the UI runs in a plain
// browser (`pnpm dev`, UI tests, screenshots). The desktop app never uses it.

import palette from "../../crates/prepro-core/src/default_palette.json";
import sampleScript from "../../crates/prepro-core/src/sample.fountain?raw";
import * as Y from "yjs";
import { autoCalls, planDay } from "./dayPlan";
import { sunTimes } from "./geo";
import { fromBase64, toBase64 } from "./base64";
import * as script from "./mockScript";
import { PRO_FEATURES } from "./pro";
import { doodCodes, WORK_CODES } from "./dood";
import { rowTotal } from "./money";
import { castText, DEFAULT_RULES, scheduleWarnings } from "./rest";
import { penaltiesOf } from "./mealPenalties";
import { accessForRole } from "./roles";
import { compareEpisodes, dayLabel, sceneNum } from "./strips";
import { tidyName } from "./tidyName";
import type {
  KnockAnswer,
  KnockView,
  LanProduction,
  Hospital,
  PagesInfo,
  Place,
  TaggingModelStatus,
  TaggingResult,
  Frame,
  Overhead,
  OverheadPatch,
  ReviewStat,
  ExhibitG,
  ActorTimes,
  ActorTimesPatch,
  KeyContact,
  ProductionInfo,
  ProductionInfoPatch,
  Revision,
  RestRules,
  ScheduleWarning,
  ScheduleVersions,
  Publishing,
  Opened,
  DailyReport,
  DailyReportPatch,
  SceneStatus,
  RefImage,
  ScheduleCompare,
  DayOutOfDays,
  DoodMark,
  ProTools,
  Comment,
  NewComment,
  Profile,
  ProfilePatch,
  InviteInfo,
  MailView,
  Member,
  Access,
  ServerStatus,
  SharedProject,
  SyncStatus,
  Board,
  EquipmentItem,
  EquipmentPatch,
  SceneShots,
  Shot,
  ShotPatch,
  CallSheet,
  CallTimes,
  CastCall,
  CastCallPatch,
  CastMember,
  CastPatch,
  CrewMember,
  CrewPatch,
  DayNeeds,
  Location,
  LocationPatch,
  BoardDay,
  BoardStrip,
  CategoryStyle,
  DayPatch,
  SceneStrip,
  Episode,
  Version,
  Clash,
  DepartmentItem,
  DocumentKind,
  DocumentMeta,
  Element,
  ElementPatch,
  ImportResult,
  ImportDraft,
  ProjectSummary,
  Scene,
  TextHit,
  UndoState,
} from "./types";

export const DEFAULT_PALETTE = palette as CategoryStyle[];

interface MockProject {
  title: string;
  path: string;
  palette: CategoryStyle[];
  pro: ProTools;
  documents: DocumentMeta[];
  savedVersions: Version[];
  elements: Element[];
  docs: Map<string, Y.Doc>;
  /** Shoot days; strips are "s:<sid>" or "b:<text>" like the core's stripboard. */
  days: Array<{ id: string; date: string; notes: string; strips: string[]; second_unit?: boolean }>;
  /** Records keyed like the core: cast by element id, locations by SET, crew by id, calls by day id. */
  cast: Record<string, Record<string, string>>;
  locations: Record<string, Record<string, string>>;
  crew: Record<string, Record<string, string>>;
  /** Production details and per-scene synopses, like the core's catalog maps. */
  production: Record<string, string>;
  /** Storyboard frames by id (fields shot, blob, mime, drawn, caption, pos), like the core. */
  frames: Record<string, Record<string, string>>;
  /** Overheads by id (fields sid, shot, frame, title, plan, picture, pos), like the core. */
  overheads?: Record<string, Record<string, string>>;
  synopses: Record<string, string>;
  /** Estimated minutes per scene, by scene id. */
  estimates: Record<string, number>;
  calls: Record<string, Record<string, string>>;
  /** Day out of days marks, keyed "<day>|<cast element id or name:NAME>" like the core. */
  dood: Record<string, DoodMark>;
  rules: RestRules;
  /** Schedule versions by id and the live schedule's name, like the core's stripboard maps. */
  versions: Record<string, { name: string; saved: string; days: MockProject["days"] }>;
  /** Published call sheets keyed "<day>|<version>" and first opens keyed "<day>|<version>|<name>", like the core. */
  published: Record<string, { day: string; version: number; published_at: string; by: string; sheet: CallSheet }>;
  /** Script id → date its page numbers were locked. */
  pagesLocked: Record<string, string>;
  opened: Record<string, Opened>;
  /** Daily report fields by day id, like the core's "reports" map. */
  reports: Record<string, Record<string, string>>;
  /** Actor time sheet fields by day id, like the core's "exhibit_g" map. */
  exhibit?: Record<string, Record<string, string>>;
  scheduleName: string;
  /** Shots by id (fields incl. sid) and their order per scene, like the core. */
  shots: Record<string, Record<string, string>>;
  shotOrder: Record<string, string[]>;
  equipment: Record<string, Record<string, string>>;
  /** Mirrors equipment_dismissed: breakdown elements whose rows were deleted. */
  equipmentDismissed?: string[];
  /** Things to check marked as OK, by key. */
  clashesOk?: string[];
  /** Comments by id, like the core's comments document. */
  comments: Record<string, Record<string, string>>;
  /** Reference pictures by id, and blobs as data URLs by hash. */
  images: Record<string, Omit<RefImage, "available">>;
  blobs: Record<string, string>;
  /** Profile pictures: lowercased name → blob. */
  avatars: Record<string, string>;
  /** Each person's color: lowercased name → "#rrggbb". */
  colors?: Record<string, string>;
  /** This computer's crew line ("You"), like `.device/` in the core. */
  me?: string;
}

let project: MockProject | null = null;

function cleanVersionName(name: string): string {
  const n = name.trim();
  if (!n) throw new Error("give the version a name");
  return [...n].slice(0, 80).join("");
}

function need(): MockProject {
  if (!project) throw new Error("no project is open");
  return project;
}

function doc(id: string): Y.Doc {
  const d = need().docs.get(id);
  if (!d) throw new Error(`no document with id ${id} in this project`);
  return d;
}

function uuid(): string {
  return crypto.randomUUID();
}

function summary(): ProjectSummary {
  const p = need();
  return {
    title: p.title,
    path: p.path,
    documents: p.documents,
    categories: p.palette.map((category) => ({
      category,
      count: p.elements.filter((e) => e.category === category.id).length,
    })),
    element_total: p.elements.length,
    read_only: [],
    read_only_areas: [],
    access: null,
    pro: structuredClone(p.pro),
  };
}

let demoServer: { me: string; members: Member[]; knocks: KnockView[] } | null = null;
/** Same-Wi-Fi requests this browser made: id → answer once the demo producer answers. */
const demoKnocks = new Map<string, KnockAnswer>();

function episodeNumber(id: string): string {
  const n = doc(id).getMap("episode").get("number");
  return typeof n === "string" ? n.trim() : "";
}

function episodes(): Episode[] {
  return need()
    .documents.filter((d) => d.kind === "script")
    .map((d) => ({ script: d.id, title: d.title, number: episodeNumber(d.id) }))
    .sort((a, b) => compareEpisodes(a.number, b.number));
}

function allStrips(): SceneStrip[] {
  const p = need();
  const epOn = p.pro.enabled && p.pro.features.includes("tv_episodes");
  const list = epOn
    ? episodes().map((e) => ({ id: e.script, episode: e.number || null }))
    : p.documents.filter((d) => d.kind === "script").map((d) => ({ id: d.id, episode: null as string | null }));
  const numbers = new Map(castList().map((m) => [m.element.name.toUpperCase(), { n: m.number, name: m.element.name }]));
  // Like Workspace::all_strips: speakers count only once they're cast.
  const all = list.map((d) => ({ d, scenes: script.scenes(doc(d.id)) }));
  const onCast = new Set([...all.flatMap((x) => [...script.castNames(x.scenes).keys()]), ...[...numbers.keys()].map(script.matchKey)]);
  return all
    .flatMap(({ d, scenes }) =>
      scenes.map((s) => {
        const seen = new Set<string>();
        const cast = [
          ...s.tags.filter((t) => t.category === "cast" && t.status === "accepted").map((t) => t.name),
          ...s.speaking.filter((n) => onCast.has(script.matchKey(n))),
        ].filter((n) => !seen.has(n.toUpperCase()) && seen.add(n.toUpperCase()));
        // Numbered cast first, lowest first; the rest keep their order.
        const people = cast
          .map((n) => {
            const known = numbers.get(n.toUpperCase());
            return { n: known?.name ?? tidyName("cast", n), id: known?.n ?? null };
          })
          .sort((a, b) => (a.id ?? Infinity) - (b.id ?? Infinity));
        return {
          sid: s.sid, script: d.id, number: s.number, heading: s.heading, int_ext: s.int_ext, set: s.set, time: s.time, eighths: s.eighths,
          cast: people.map((x) => x.n), cast_ids: people.map((x) => x.id), episode: d.episode, synopsis: p.synopses[s.sid] ?? "", minutes: p.estimates[s.sid] ?? null,
        };
      }),
    );
}

function frameList(shot: string | null): Frame[] {
  const p = need();
  return Object.entries(p.frames)
    .filter(([, f]) => f.blob && (shot === null || f.shot === shot))
    .sort(([a, x], [b, y]) => x.shot.localeCompare(y.shot) || Number(x.pos) - Number(y.pos) || a.localeCompare(b))
    .map(([id, f]) => ({ id, shot: f.shot, blob: f.blob, mime: f.mime, drawn: f.drawn === "yes", caption: f.caption ?? "", available: f.blob in p.blobs, stage: f.stage ?? "" }));
}

function frameRecord(id: string): Record<string, string> {
  const f = need().frames[id];
  if (!f) throw new Error("that frame is gone");
  return f;
}

/** Stores a picture like the core's blobs; throws the core's errors. */
function mockPicture(data: string): { blob: string; mime: string } {
  const bytes = fromBase64(data);
  if (bytes.length > 12 * 1024 * 1024) throw new Error("that picture is too big (over 12 MB)");
  const mime = imageMime(bytes);
  if (!mime) throw new Error("that file isn't a picture the app can show (use JPEG, PNG, WebP, or GIF)");
  const blob = `mock-${data.length}-${data.slice(-24)}`;
  need().blobs[blob] = `data:${mime};base64,${data}`;
  return { blob, mime };
}

function productionInfo(): ProductionInfo {
  const r = need().production;
  return {
    company: r.company ?? "", address: r.address ?? "", phone: r.phone ?? "", email: r.email ?? "",
    icon: r.icon ?? "", color: r.color ?? "", banner: r.banner ?? "", photo: r.photo ?? "", wallpaper: r.wallpaper ?? "", time_zone: r.time_zone ?? "",
    board_style: (["pictures", "drawings", "blocking"].includes(r.board_style ?? "") ? r.board_style : "") as ProductionInfo["board_style"],
  };
}

const KEY_ROLES = ["Producer", "Director", "Production manager", "1st assistant director", "Location manager"];

function keyContacts(): KeyContact[] {
  const crew = crewList();
  return KEY_ROLES.flatMap((role) => {
    const m = crew.find((c) => c.role.trim().toLowerCase() === role.toLowerCase() && c.name);
    return m ? [{ role: m.role, name: m.name, phone: m.phone }] : [];
  });
}

function board(): Board {
  const all = allStrips();
  const scheduled = new Set<string>();
  const count = { main: 0, second: 0 };
  const days: BoardDay[] = need().days.map((d) => {
    const strips: BoardStrip[] = d.strips.map((raw) => {
      if (raw.startsWith("b:")) return { kind: "banner", text: raw.slice(2) };
      const sid = raw.slice(2);
      scheduled.add(sid);
      const scene = all.find((s) => s.sid === sid);
      return scene ? { kind: "scene", scene } : { kind: "missing", sid };
    });
    const eighths = strips.reduce((n, s) => n + (s.kind === "scene" ? s.scene.eighths : 0), 0);
    const second_unit = !!d.second_unit;
    const number = second_unit ? ++count.second : ++count.main;
    return { id: d.id, date: d.date, notes: d.notes, strips, eighths, second_unit, number };
  });
  return { days, unscheduled: all.filter((s) => !scheduled.has(s.sid)) };
}

const cmp = (a: number, b: number) => (a < b ? -1 : a > b ? 1 : 0);

function writeRecord(store: Record<string, Record<string, string>>, key: string, patch: object) {
  const r = (store[key] ??= {});
  for (const [k, v] of Object.entries(patch)) if (typeof v === "string") r[k] = v.trim();
}

const VISUAL_EFFECTS = "visual_effects";

/** Elements done in post, like Workspace::post_elements. */
function postElements(): Set<string> {
  return new Set(need().elements.filter((e) => e.in_post || e.category === VISUAL_EFFECTS).map((e) => e.id));
}

function scriptDocs(): Y.Doc[] {
  return need().documents.filter((d) => d.kind === "script").map((d) => doc(d.id));
}

function writeShot(id: string, patch: ShotPatch, sid?: string) {
  const { done, vfx, ...text } = patch;
  // Mirrors shots::clean_covers: "7-3" turns around, anything else clears.
  if (text.covers !== undefined) {
    const m = /^\s*(\d+)\s*-\s*(\d+)\s*$/.exec(text.covers);
    text.covers = m ? `${Math.min(+m[1], +m[2])}-${Math.max(+m[1], +m[2])}` : "";
  }
  writeRecord(need().shots, id, { ...text, ...(sid ? { sid } : {}), ...(done === undefined ? {} : { done: done ? "yes" : "" }), ...(vfx === undefined ? {} : { vfx: vfx ? "yes" : "" }) });
}

function checkOverhead(sid: string, p: OverheadPatch) {
  if (p.title !== undefined && p.title.trim().length > 120) throw new Error("keep the name short (120 characters at most)");
  if (p.shot && !shotList().some((s) => s.scene.sid === sid && s.shots.some((x) => x.id === p.shot)))
    throw new Error("that shot isn't on this scene's shot list");
  if (p.frame && !frameList(null).some((f) => f.id === p.frame)) throw new Error("that storyboard frame is gone");
  if (p.plan !== undefined) {
    if (p.plan.length > 256 * 1024) throw new Error("that overhead is too big");
    if (p.plan) {
      let v: unknown = null;
      try {
        v = JSON.parse(p.plan);
      } catch {
        v = null;
      }
      if (!v || typeof v !== "object" || Array.isArray(v)) throw new Error("that overhead couldn't be read");
    }
  }
  if (p.picture !== undefined) {
    if (p.picture.length > 2 * 1024 * 1024) throw new Error("that drawing is too big");
    if (p.picture && !p.picture.trimStart().startsWith("<svg")) throw new Error("that drawing couldn't be read");
  }
}

function writeOverhead(id: string, p: OverheadPatch) {
  const r = need().overheads![id];
  for (const k of ["title", "shot", "frame", "plan", "picture"] as const) if (p[k] !== undefined) r[k] = p[k]!.trim();
}

function shotList(): SceneShots[] {
  const p = need();
  return allStrips().map((scene) => {
    const order = p.shotOrder[scene.sid] ?? [];
    const mine = Object.entries(p.shots)
      .filter(([, f]) => f.sid === scene.sid)
      .sort(([a], [b]) => (order.indexOf(a) + 1 || 1e9) - (order.indexOf(b) + 1 || 1e9) || a.localeCompare(b));
    return {
      scene,
      shots: mine.map(([id, f], i) => ({
        id, sid: scene.sid, number: `${scene.number}${letters(i)}`, size: f.size ?? "", angle: f.angle ?? "", movement: f.movement ?? "",
        lens: f.lens ?? "", description: f.description ?? "", notes: f.notes ?? "", done: f.done === "yes",
        vfx: f.vfx === "yes", plate: f.plate ?? "", covers: f.covers ?? "", off_camera: f.off_camera ?? "",
      })),
    };
  });
}

function orphanShots(): Shot[] {
  const live = new Set(allStrips().map((s) => s.sid));
  return Object.entries(need().shots)
    .filter(([, f]) => !live.has(f.sid))
    .sort(([a, x], [b, y]) => (x.sid ?? "").localeCompare(y.sid ?? "") || a.localeCompare(b))
    .map(([id, f], i) => ({
      id, sid: f.sid, number: `X${i + 1}`, size: f.size ?? "", angle: f.angle ?? "", movement: f.movement ?? "",
      lens: f.lens ?? "", description: f.description ?? "", notes: f.notes ?? "", done: f.done === "yes",
      vfx: f.vfx === "yes", plate: f.plate ?? "",
    }));
}

function letters(n: number): string {
  let s = "";
  for (n += 1; n > 0; n = Math.floor((n - 1) / 26)) s = String.fromCharCode(65 + ((n - 1) % 26)) + s;
  return s;
}

function equipmentList(): EquipmentItem[] {
  const shootDays = board().days.length;
  return Object.entries(need().equipment)
    .map(([id, f]) => {
      const per = (f.rate_per === "week" || f.rate_per === "flat" ? f.rate_per : "day") as EquipmentItem["rate_per"];
      const a = Date.parse(f.pickup ?? "");
      const b = Date.parse(f.return_date ?? "");
      const rental = Number.isFinite(a) && Number.isFinite(b) && b >= a ? Math.round((b - a) / 86400000) + 1 : null;
      const days = rental ?? (shootDays > 0 ? shootDays : null);
      return {
        id, department: f.department ?? "", name: f.name ?? "", quantity: f.quantity ?? "", vendor: f.vendor ?? "", pickup: f.pickup ?? "",
        return_date: f.return_date ?? "", cost: f.cost ?? "", notes: f.notes ?? "", element: f.element || null,
        rate: f.rate ?? "", rate_per: per, days, total_cents: rowTotal(f.rate ?? "", per, f.quantity ?? "", f.cost ?? "", days),
      };
    })
    .sort((a, b) => a.department.toLowerCase().localeCompare(b.department.toLowerCase()) || a.name.toLowerCase().localeCompare(b.name.toLowerCase()));
}

function castList(): CastMember[] {
  const p = need();
  const out: CastMember[] = script.department(scriptDocs(), p.elements, "cast").map((d) => {
    const r = p.cast[d.element.id] ?? {};
    const fixed = Number(r.number) > 0 ? Number(r.number) : 0;
    return { element: d.element, number: fixed, number_fixed: fixed > 0, actor: r.actor ?? "", phone: r.phone ?? "", email: r.email ?? "", scenes: d.scenes, eighths: d.eighths, minor: r.minor === "yes" };
  });
  const taken = new Set(out.filter((c) => c.number_fixed).map((c) => c.number));
  let next = 1;
  for (const c of out
    .filter((c) => !c.number_fixed)
    .sort((a, b) => b.eighths - a.eighths || b.scenes.length - a.scenes.length || a.element.name.localeCompare(b.element.name))) {
    while (taken.has(next)) next++;
    c.number = next;
    taken.add(next);
  }
  return out.sort((a, b) => a.number - b.number);
}

function locationList(): Location[] {
  const p = need();
  const order: string[] = [];
  const scenesBySet: Record<string, string[]> = {};
  for (const d of scriptDocs())
    for (const s of script.scenes(d)) {
      const key = s.set.trim().toUpperCase();
      if (!key) continue;
      if (!scenesBySet[key]) order.push(key);
      (scenesBySet[key] ??= []).push(s.number);
    }
  const placed = (set: string) => (Number(p.locations[set]?.order) > 0 ? Number(p.locations[set].order) : Infinity);
  order.sort((a, b) => cmp(placed(a), placed(b)));
  return order.map((set) => {
    const r = p.locations[set] ?? {};
    return { set, scenes: scenesBySet[set], address: r.address ?? "", contact: r.contact ?? "", phone: r.phone ?? "", parking: r.parking ?? "", hospital: r.hospital ?? "", notes: r.notes ?? "", permit: r.permit ?? "", directions: r.directions ?? "", map_link: r.map_link ?? "", position: r.position ?? "" };
  });
}

const COMMENT_TARGET = /^(scene|day|shot|element|location|general|pin):.{1,300}$/;

/** Mirrors the core: `@Name` for a known crew member or actor, longest name first. */
/** One entry per person, every job joined: mirrors core people::one_per_person. */
export function onePerPerson(crew: CrewMember[]): CrewMember[] {
  const out: CrewMember[] = [];
  for (const c of crew) {
    const key = c.name.trim().toLowerCase();
    const o = key ? out.find((x) => x.name.trim().toLowerCase() === key) : undefined;
    if (!o) {
      out.push({ ...c });
      continue;
    }
    const role = c.role.trim();
    if (role && !o.role.split(", ").some((r) => r.toLowerCase() === role.toLowerCase())) o.role = o.role.trim() ? `${o.role}, ${role}` : role;
    if (!o.phone.trim()) o.phone = c.phone;
    if (!o.email.trim()) o.email = c.email;
    if (!o.department.trim()) o.department = c.department;
  }
  return out;
}

function mentionable(): string[] {
  const authors = Object.values(need().comments).map((r) => r.author ?? "");
  return [...new Set([...crewList().map((c) => c.name), ...castList().map((c) => c.actor), ...authors].map((n) => n.trim()).filter(Boolean))].sort();
}

function commentMentions(text: string): string[] {
  const names = mentionable().sort((a, b) => b.length - a.length);
  const lower = text.toLowerCase();
  const out: string[] = [];
  for (const n of names) {
    if (lower.includes("@" + n.toLowerCase()) && !out.some((o) => o.toLowerCase().startsWith(n.toLowerCase()))) out.push(n);
  }
  return out;
}

function commentList(target?: string | null): Comment[] {
  return Object.entries(need().comments)
    .map(([id, r]) => ({
      id, target: r.target ?? "", author: r.author ?? "", text: r.text ?? "", at: r.at ?? "",
      resolved: r.resolved === "yes", mentions: commentMentions(r.text ?? ""),
      parent: r.parent || null, place: r.place ?? "", link: r.link ?? "",
    }))
    .filter((c) => !target || c.target === target)
    .sort((a, b) => a.at.localeCompare(b.at) || a.id.localeCompare(b.id));
}

function commentTarget(id: string): string {
  const r = need().comments[id];
  if (!r) throw new Error("that comment is gone");
  return r.target;
}

function crewList(): CrewMember[] {
  const crew = need().crew;
  const placed = (id: string) => (Number(crew[id]?.order) > 0 ? Number(crew[id].order) : Infinity);
  return Object.entries(crew)
    .map(([id, r]) => ({ id, name: r.name ?? "", role: r.role ?? "", department: r.department ?? "", phone: r.phone ?? "", email: r.email ?? "" }))
    .sort((a, b) => cmp(placed(a.id), placed(b.id)) || a.department.localeCompare(b.department) || a.role.localeCompare(b.role) || a.name.localeCompare(b.name));
}

/** Saves a dragged order like the core: positions from 1, anyone left out after. */
function saveOrder(records: Record<string, Record<string, string>>, given: string[], all: string[], field: string) {
  const keys = [...given.filter((k) => all.includes(k)), ...all.filter((k) => !given.includes(k))];
  keys.forEach((k, i) => writeRecord(records, k, { [field]: String(i + 1) }));
}

function dayOutOfDays(): DayOutOfDays {
  const b = board();
  const members = castList();
  const n = b.days.length;
  type Acc = { element: string | null; number: number | null; character: string; actor: string; work: boolean[] };
  const rows: Acc[] = [];
  b.days.forEach((d, i) => {
    for (const s of d.strips) {
      if (s.kind !== "scene") continue;
      for (const name of s.scene.cast) {
        const m = members.find((x) => x.element.name.toLowerCase() === name.toLowerCase());
        const character = m?.element.name ?? name;
        let r = rows.find((x) => x.character.toLowerCase() === character.toLowerCase());
        if (!r) rows.push((r = { element: m?.element.id ?? null, number: m?.number || null, character, actor: m?.actor ?? "", work: Array(n).fill(false) }));
        r.work[i] = true;
      }
    }
  });
  for (const m of members)
    if (!rows.some((r) => r.character.toLowerCase() === m.element.name.toLowerCase()))
      rows.push({ element: m.element.id, number: m.number || null, character: m.element.name, actor: m.actor, work: Array(n).fill(false) });
  rows.sort((a, c) => (a.number ?? 1e9) - (c.number ?? 1e9) || (a.character < c.character ? -1 : a.character > c.character ? 1 : 0));
  const days = b.days.map((d) => ({ id: d.id, date: d.date, label: dayLabel(d) }));
  const marks = need().dood;
  return {
    days,
    rows: rows.map((r) => {
      const key = r.element ?? `name:${r.character.trim().toUpperCase()}`;
      const cells = doodCodes(r.work, days.map((d) => marks[`${d.id}|${key}`] ?? null));
      const count = (f: (c: string) => boolean) => cells.filter(f).length;
      const work = count((c) => WORK_CODES.includes(c));
      const hold = count((c) => c === "H");
      const travel = count((c) => c === "T");
      const used = cells.flatMap((c, i) => (WORK_CODES.includes(c) || c === "T" ? [i] : []));
      return {
        element: r.element, number: r.number, character: r.character, actor: r.actor, cells, work, hold, travel,
        total: work + hold + travel, start: used.length ? days[used[0]].date : "", finish: used.length ? days[used[used.length - 1]].date : "",
      };
    }),
  };
}

function dailyReport(day: string): DailyReport {
  const sheet = callSheet(day);
  const r = need().reports[day] ?? {};
  const f = (k: string) => r[k] ?? "";
  const shots = mock.shot_list();
  const scenes = sheet.scenes.map((scene) => {
    const list = shots.find((x) => x.scene.sid === scene.sid)?.shots ?? [];
    const st = f(`scene:${scene.sid}`);
    const status: SceneStatus = st === "done" || st === "partial" || st === "not_shot" ? st : "unknown";
    return { scene, status, shots_done: list.filter((x) => x.done).length, shots_total: list.length };
  });
  const castKey = (element: string | null, character: string) => `cast:${element ?? character.toUpperCase()}`;
  return {
    day, day_number: sheet.day_number, day_count: sheet.day_count, second_unit: sheet.second_unit, date: sheet.date, production: sheet.production,
    planned: sheet.times,
    actual: { crew_call: f("crew_call"), first_shot: f("first_shot"), lunch_start: f("lunch_start"), lunch_end: f("lunch_end"), camera_wrap: f("camera_wrap"), wrap: f("wrap") },
    scenes,
    eighths_scheduled: sheet.eighths,
    eighths_done: scenes.filter((s) => s.status === "done").reduce((n, s) => n + s.scene.eighths, 0),
    shots_done: scenes.reduce((n, s) => n + s.shots_done, 0),
    shots_total: scenes.reduce((n, s) => n + s.shots_total, 0),
    cast: sheet.cast.map((c) => {
      const k = castKey(c.element, c.character);
      return { element: c.element, character: c.character, actor: c.actor, called: castText(sheet, c), arrived: f(`${k}:arrived`), wrapped: f(`${k}:wrapped`) };
    }),
    delays: f("delays"), incidents: f("incidents"), notes: f("notes"),
  };
}

const TIME_FIELDS = ["makeup_in", "on_set", "meal1_out", "meal1_in", "meal2_out", "meal2_in", "dismissed", "makeup_out", "stunt", "outfits"] as const;

function exhibitG(day: string): ExhibitG {
  const sheet = callSheet(day);
  const fields = (need().exhibit ??= {})[day] ?? {};
  const dood = dayOutOfDays();
  const col = dood.days.findIndex((d) => d.id === day);
  const rows: ActorTimes[] = sheet.cast.map((c) => {
    const k = `cast:${c.element ?? c.character.toUpperCase()}`;
    const row = dood.rows.find((r) => (r.element && c.element ? r.element === c.element : r.character.toUpperCase() === c.character.toUpperCase()));
    const r = {
      element: c.element, number: c.number, character: c.character, actor: c.actor,
      status: (col >= 0 ? row?.cells[col] : "") ?? "", called: castText(sheet, c),
      ...Object.fromEntries(TIME_FIELDS.map((f) => [f, fields[`${k}:${f}`] ?? ""])),
      penalties: null,
    } as ActorTimes;
    r.penalties = penaltiesOf(r);
    return r;
  });
  return {
    day, day_number: sheet.day_number, day_count: sheet.day_count, second_unit: sheet.second_unit, date: sheet.date, production: sheet.production,
    rows, penalties: rows.reduce((n, r) => n + (r.penalties ?? 0), 0),
  };
}

function changeReport(day: string, patch: Record<string, string | null | undefined>): DailyReport {
  if (!need().days.some((d) => d.id === day)) throw new Error(`no shoot day with id ${day}`);
  writeRecord(need().reports, day, patch);
  return dailyReport(day);
}

function imageMime(bytes: Uint8Array): string | null {
  const starts = (sig: number[]) => sig.every((b, i) => bytes[i] === b);
  if (starts([0x89, 0x50, 0x4e, 0x47])) return "image/png";
  if (starts([0xff, 0xd8, 0xff])) return "image/jpeg";
  if (starts([0x47, 0x49, 0x46, 0x38])) return "image/gif";
  if (starts([0x52, 0x49, 0x46, 0x46]) && String.fromCharCode(...bytes.subarray(8, 12)) === "WEBP") return "image/webp";
  return null;
}

function refImages(target: string | null): RefImage[] {
  return Object.values(need().images)
    .filter((i) => target === null || i.target === target)
    .map((i) => ({ ...i, available: i.blob in need().blobs }))
    .sort((a, b) => a.at.localeCompare(b.at) || a.id.localeCompare(b.id));
}

function publishing(day: string): Publishing {
  const live = callSheet(day);
  const p = need();
  const copies = Object.values(p.published).filter((x) => x.day === day).sort((a, b) => b.version - a.version);
  const versions = copies.map((c) => {
    const prefix = `${day}|${String(c.version).padStart(4, "0")}|`;
    const opened = Object.entries(p.opened).filter(([k]) => k.startsWith(prefix)).map(([, o]) => o).sort((a, b) => a.at.localeCompare(b.at) || a.name.localeCompare(b.name));
    return { version: c.version, published_at: c.published_at, by: c.by, opened };
  });
  const latest = copies[0];
  if (!latest) return { day, versions, changed: false, not_opened: [] };
  const frozen = { ...latest.sheet, day_count: live.day_count, production: live.production };
  const seen = new Set<string>();
  const opened = new Set(versions[0].opened.map((o) => o.name.trim().toLowerCase()));
  const people = [...latest.sheet.crew.map((c) => c.member.name), ...latest.sheet.cast.map((c) => c.actor)].filter((n) => {
    const k = n.trim().toLowerCase();
    return k && !seen.has(k) && (seen.add(k), true);
  });
  return {
    day,
    versions,
    changed: JSON.stringify(frozen) !== JSON.stringify(live),
    not_opened: people.filter((n) => !opened.has(n.trim().toLowerCase())),
  };
}

function callSheet(dayId: string): CallSheet {
  const b = board();
  const index = b.days.findIndex((d) => d.id === dayId);
  if (index < 0) throw new Error(`no shoot day with id ${dayId}`);
  const d = b.days[index];
  const f = need().calls[dayId] ?? {};
  const get = (k: string) => f[k] ?? "";
  const scenes = d.strips.flatMap((s) => (s.kind === "scene" ? [s.scene] : []));
  const banners: string[] = [];
  const bannerBefore: number[] = [];
  let seen = 0;
  for (const s of d.strips) {
    if (s.kind === "scene") seen++;
    else if (s.kind === "banner") { banners.push(s.text); bannerBefore.push(seen); }
  }
  const times: CallTimes = {
    crew_call: get("crew_call"), shoot_call: get("shoot_call"), lunch: get("lunch"), wrap: get("wrap"), weather: get("weather"),
    sunrise: get("sunrise"), sunset: get("sunset"), notes: d.notes || get("notes"), setup: get("setup"), prep: get("prep"), wrap_out: get("wrap_out"),
  };
  const sets = [...new Set(scenes.map((s) => s.set.trim().toUpperCase()))];
  const allLocations = locationList();
  const members = castList();
  const cast: CastCall[] = [];
  for (const s of scenes)
    for (const name of s.cast) {
      const m = members.find((x) => x.element.name.toLowerCase() === name.toLowerCase());
      const character = m?.element.name ?? name;
      const existing = cast.find((c) => c.character.toLowerCase() === character.toLowerCase());
      if (existing) {
        if (!existing.scenes.includes(s.number)) existing.scenes.push(s.number);
        continue;
      }
      const key = `cast:${m?.element.id ?? character.toUpperCase()}`;
      cast.push({
        element: m?.element.id ?? null, number: m?.number ?? null, character, actor: m?.actor ?? "", phone: m?.phone ?? "",
        scenes: [s.number], pickup: get(`${key}:pickup`), makeup: get(`${key}:makeup`), on_set: get(`${key}:on_set`),
      });
    }
  cast.sort((a, b) => (a.number ?? 1e9) - (b.number ?? 1e9) || a.character.localeCompare(b.character));
  const sids = new Set(scenes.map((s) => s.sid));
  const dayScenes = scriptDocs().flatMap((x) => script.scenes(x)).filter((s) => sids.has(s.sid));
  const post = postElements();
  const needs: DayNeeds[] = need()
    .palette.filter((c) => c.id !== "cast" && c.id !== VISUAL_EFFECTS)
    .map((c) => {
      const seen = new Set<string>();
      const items = dayScenes
        .flatMap((s) => s.tags)
        .filter((t) => t.category === c.id && t.status === "accepted" && !(t.element && post.has(t.element)))
        // Items go by their catalog name ("Revolver"), not the script's words ("REVOLVER").
        .map((t) => need().elements.find((e) => e.id === t.element)?.name ?? tidyName(c.id, t.name))
        .filter((n) => !seen.has(n.toLowerCase()) && seen.add(n.toLowerCase()));
      return { category: c.id, label: c.label, color: c.color, items };
    })
    .filter((n) => n.items.length);
  return {
    day: d.id, day_number: d.number, day_count: b.days.filter((x) => x.second_unit === d.second_unit).length, second_unit: d.second_unit, date: d.date, production: need().title,
    times,
    scenes, banners, banner_before: bannerBefore, eighths: d.eighths,
    locations: sets.flatMap((k) => allLocations.filter((l) => l.set === k)),
    cast, crew: onePerPerson(crewList()).map((member) => ({ member, call: get(`crew:${member.id}`) })), needs,
    info: productionInfo(), key_contacts: keyContacts(),
    plan: planDay(times, scenes, banners.map((b, i) => [b, bannerBefore[i]] as [string, number])),
    auto: autoCalls(times),
    sun: sunTimes(d.date, productionInfo().time_zone, sets.flatMap((k) => allLocations.filter((l) => l.set === k)), get("crew_call"), get("shoot_call")),
  };
}

function day(id: string) {
  const d = need().days.find((x) => x.id === id);
  if (!d) throw new Error(`no shoot day with id ${id}`);
  return d;
}

function checkDate(date: string): string {
  const d = date.trim();
  if (d && !/^\d{4}-\d{2}-\d{2}$/.test(d)) throw new Error(`"${d}" is not a date (use YYYY-MM-DD)`);
  return d;
}

function cleanName(name: string): string {
  const n = name.trim();
  if (!n) throw new Error("an element needs a name");
  return n;
}

function checkCategory(id: string) {
  if (!need().palette.some((c) => c.id === id)) throw new Error(`unknown breakdown category "${id}"`);
}

/** Mirrors SAMPLE_TAGS in crates/prepro-core/src/sample.rs: longer names first. */
const SAMPLE_TAGS: Array<[string, string]> = [
  ["LADY MACBETH", "cast"],
  ["MACBETH", "cast"],
  ["BANQUO", "cast"],
  ["DUNCAN", "cast"],
  ["FIRST WITCH", "cast"],
  ["SECOND WITCH", "cast"],
  ["THIRD WITCH", "cast"],
  ["MALCOLM", "cast"],
  ["ROSS", "cast"],
  ["letter", "props"],
  ["torch", "props"],
  ["dishes", "props"],
  ["Thunder", "special_effects"],
  ["lightning", "special_effects"],
  ["Alarum", "sound_music"],
  ["Hautboys", "sound_music"],
  ["Flourish", "sound_music"],
  ["bell", "sound_music"],
  ["Attendants", "extras_atmosphere"],
  ["Servants", "extras_atmosphere"],
  ["bleeding", "makeup_hair"],
];
/** Mirrors ESTIMATES, DAYS, and CALLS in crates/prepro-core/src/sample.rs. */
const SAMPLE_ESTIMATES = [30, 90, 180, 75, 90, 45, 120, 75];
const SAMPLE_DAYS = [[0, 2], [1, 5], [3, 4], [6, 7]];
const SAMPLE_CALLS = [["6:00 AM", "7:00 AM"], ["6:00 AM", "7:00 AM"], ["8:00 AM", "9:00 AM"], ["4:00 PM", "5:00 PM"]];

export const mock = {
  default_palette: () => DEFAULT_PALETTE,
  undo: (): UndoState => mockUndo.undo(),
  redo: (): UndoState => mockUndo.redo(),
  set_undo_paused: (a: { paused: boolean }): UndoState => mockUndo.set_undo_paused(a),
  create_project({ path, title }: { path: string; title: string }): ProjectSummary {
    const t = title.trim();
    if (!t) throw new Error("the project needs a title");
    project = {
      title: t,
      path,
      palette: structuredClone(DEFAULT_PALETTE),
      pro: { enabled: false, features: [] },
      documents: [{ id: uuid(), kind: "catalog", title: "Catalog", created_at: new Date().toISOString() }],
      savedVersions: [],
      elements: [],
      docs: new Map(),
      days: [],
      cast: {},
      locations: {},
      crew: {},
      production: {},
      frames: {},
      synopses: {},
      estimates: {},
      calls: {},
      dood: {},
      rules: { ...DEFAULT_RULES },
      versions: {},
      published: {},
      pagesLocked: {},
      opened: {},
      reports: {},
      scheduleName: "",
      shots: {},
      shotOrder: {},
      equipment: {},
      comments: {},
      images: {},
      blobs: {},
      avatars: {},
    };
    return summary();
  },
  /** Mirrors crates/prepro-core/src/sample.rs. */
  open_sample({ days }: { days: [string, string, string, string] }): ProjectSummary {
    mock.create_project({ path: "/demo/Sample production", title: "Macbeth (Sample)" });
    const id = mock.import_script({ source: sampleScript, fileName: "Macbeth" }).document.id;
    script.acceptWords(doc(id), SAMPLE_TAGS, (category, name) => mock.resolve_element({ category, name }).id);
    mock.reorder_cast({ elements: ["MACBETH", "LADY MACBETH"].map((name) => mock.resolve_element({ category: "cast", name }).id) });
    const sids = board().unscheduled.map((s) => s.sid);
    sids.forEach((sid, i) => mock.set_estimate({ sid, minutes: SAMPLE_ESTIMATES[i] ?? null }));
    SAMPLE_DAYS.forEach((scenes, n) => {
      const day = mock.add_shoot_day({ date: days[n] }).days[n].id;
      scenes.forEach((i, index) => sids[i] && mock.move_strip({ sid: sids[i], day, index }));
      mock.update_call_times({ day, patch: { crew_call: SAMPLE_CALLS[n][0], shoot_call: SAMPLE_CALLS[n][1] } });
    });
    for (const [size, description] of [["WS", "The desert place, three witches"], ["MS", "First and Second Witch"], ["CU", "Third Witch"]])
      mock.add_shot({ sid: sids[0], patch: { size, description } as ShotPatch });
    return summary();
  },
  open_project({ path }: { path: string }): ProjectSummary {
    throw new Error(`${path} can only be opened in the desktop app`);
  },
  close_project() {
    project = null;
  },
  project_summary: summary,
  list_elements: (): Element[] =>
    [...need().elements].sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: "base" })),
  search_elements: ({ text }: { text: string }): Element[] =>
    mock.list_elements().filter((e) => e.name.toLowerCase().includes(text.trim().toLowerCase())),
  add_element({ category, name, notes }: { category: string; name: string; notes: string }): Element {
    checkCategory(category);
    const e: Element = { id: uuid(), category, name: cleanName(name), notes: notes.trim(), from_script: false };
    need().elements.push(e);
    return e;
  },
  update_element({ id, patch }: { id: string; patch: ElementPatch }): Element {
    const e = need().elements.find((x) => x.id === id);
    if (!e) throw new Error(`no element with id ${id}`);
    if (patch.category !== undefined) checkCategory(patch.category);
    if (patch.category !== undefined) e.category = patch.category;
    if (patch.name !== undefined) e.name = cleanName(patch.name);
    if (patch.notes !== undefined) e.notes = patch.notes.trim();
    if (patch.from_script !== undefined) e.from_script = patch.from_script;
    if (patch.in_post !== undefined) e.in_post = patch.in_post;
    if (patch.name !== undefined) for (const d of scriptDocs()) script.renameTags(d, e.id, e.name);
    return { ...e };
  },
  remove_element({ id }: { id: string }) {
    const p = need();
    const before = p.elements.length;
    p.elements = p.elements.filter((e) => e.id !== id);
    if (p.elements.length === before) throw new Error(`no element with id ${id}`);
  },
  add_document({ kind, title }: { kind: DocumentKind; title: string }): DocumentMeta {
    const d = { id: uuid(), kind, title: title.trim(), created_at: new Date().toISOString() };
    need().documents.push(d);
    return d;
  },
  resolve_element({ category, name }: { category: string; name: string }): Element {
    const found = need().elements.find((e) => e.category === category && e.name.toLowerCase() === name.trim().toLowerCase());
    const e = found ?? mock.add_element({ category, name: tidyName(category, name), notes: "" });
    e.from_script = true;
    return { ...e };
  },
  unused_elements(): string[] {
    const p = need();
    const used = new Set<string>();
    for (const c of new Set(p.elements.map((e) => e.category)))
      for (const d of script.department(scriptDocs(), p.elements, c)) if (d.scenes.length) used.add(d.element.id);
    // Like Workspace::unused_elements: still in the script by name counts too.
    const named = new Set(scriptDocs().flatMap((d) => script.scenes(d)).flatMap((s) => s.tags)
      .filter((t) => t.status === "accepted").flatMap((t) => [...(t.words ?? []), t.name].map((w) => `${t.category}|${script.matchKey(w)}`)));
    return p.elements.filter((e) => e.from_script && !used.has(e.id) && !named.has(`${e.category}|${script.matchKey(e.name)}`)).map((e) => e.id);
  },
  /** Mirrors Workspace::remove_script: the document leaves for good. */
  remove_script({ id }: { id: string }): void {
    const p = need();
    const i = p.documents.findIndex((d) => d.id === id && d.kind === "script");
    if (i < 0) throw new Error("that script is already gone");
    p.documents.splice(i, 1);
    p.docs.delete(id);
  },
  new_script({ title }: { title: string }): ImportResult {
    const document = mock.add_document({ kind: "script", title: title.trim() || "Script" });
    const doc = new Y.Doc();
    doc.transact(() => {
      const el = new Y.XmlElement("scene_heading");
      el.setAttribute("sid", crypto.randomUUID());
      el.setAttribute("number", "1");
      doc.getXmlFragment("script").push([el]);
    });
    need().docs.set(document.id, doc);
    return { document, scenes: 1, suggestions: 0 };
  },
  import_script_file(): ImportResult {
    throw new Error("reading PDF and Word files needs the desktop app");
  },
  import_script({ source, fileName }: { source: string; fileName: string }): ImportResult {
    const p = need();
    const fromFile = script.looksLikeFdx(source) ? script.parseFdx(source).title : /^Title:\s*(.+)$/im.exec(source)?.[1]?.trim();
    const title = fromFile || fileName.replace(/\.[^.]+$/, "") || "Script";
    const document = mock.add_document({ kind: "script", title });
    const doc = new Y.Doc();
    script.writeScript(doc, source);
    // Like the core: suggestions wait for "Find suggestions".
    p.docs.set(document.id, doc);
    return { document, scenes: script.scenes(doc).length, suggestions: 0 };
  },
  import_draft({ id, source }: { id: string; source: string }): ImportDraft {
    const p = need();
    const d = doc(id);
    const document = p.documents.find((x) => x.id === id);
    if (!document) throw new Error(`no document with id ${id}`);
    const rev = p.pro.enabled && p.pro.features.includes("revisions") ? (script.revisions(d).at(-1)?.id ?? null) : null;
    const changes = script.replaceDraft(d, source, rev);
    return { document, scenes: script.scenes(d).length, suggestions: 0, changes };
  },
  import_draft_file(): ImportDraft {
    throw new Error("reading PDF and Word files needs the desktop app");
  },
  doc_state({ id }: { id: string }): string {
    return toBase64(Y.encodeStateAsUpdate(doc(id)));
  },
  apply_update({ id, update }: { id: string; update: string }) {
    Y.applyUpdate(doc(id), fromBase64(update));
  },
  suggest_tags({ id }: { id: string }): { update: string; count: number } {
    const d = doc(id);
    const before = Y.encodeStateVector(d);
    const count = script.suggest(d, need().elements);
    return { update: toBase64(Y.encodeStateAsUpdate(d, before)), count };
  },
  search_script({ id, query }: { id: string; query: string }): TextHit[] {
    return script.search(doc(id), query);
  },
  list_scenes({ id }: { id: string }): Scene[] {
    const synopses = need().synopses;
    return script.scenes(doc(id)).map((s) => ({ ...s, synopsis: synopses[s.sid] ?? "" }));
  },
  production_info: (): ProductionInfo => productionInfo(),
  update_production_info({ patch }: { patch: ProductionInfoPatch }): ProductionInfo {
    const r = need().production;
    for (const [k, v] of Object.entries(patch)) {
      if (v === undefined || v === null) continue;
      // Banners are only cleared this way; pictures go through set_production_banner.
      if ((k === "banner" || k === "photo" || k === "wallpaper") && v !== "") continue;
      if (k === "board_style" && !["", "pictures", "drawings", "blocking"].includes(String(v))) continue;
      r[k] = String(v).trim();
    }
    return productionInfo();
  },
  set_production_banner({ data }: { data: string }): ProductionInfo {
    const bytes = fromBase64(data);
    if (bytes.length > 12 * 1024 * 1024) throw new Error("that picture is too big (over 12 MB)");
    const mime = imageMime(bytes);
    if (!mime) throw new Error("that file isn't a picture the app can show (use JPEG, PNG, WebP, or GIF)");
    const blob = `mock-${data.length}-${data.slice(-24)}`;
    need().blobs[blob] = `data:${mime};base64,${data}`;
    need().production.banner = blob;
    return productionInfo();
  },
  set_production_wallpaper({ data }: { data: string }): ProductionInfo {
    const bytes = fromBase64(data);
    if (bytes.length > 12 * 1024 * 1024) throw new Error("that picture is too big (over 12 MB)");
    const mime = imageMime(bytes);
    if (!mime) throw new Error("that file isn't a picture the app can show (use JPEG, PNG, WebP, or GIF)");
    const blob = `mock-${data.length}-${data.slice(-24)}`;
    need().blobs[blob] = `data:${mime};base64,${data}`;
    need().production.wallpaper = blob;
    return productionInfo();
  },
  set_production_photo({ data }: { data: string }): ProductionInfo {
    const bytes = fromBase64(data);
    if (bytes.length > 12 * 1024 * 1024) throw new Error("that picture is too big (over 12 MB)");
    const mime = imageMime(bytes);
    if (!mime) throw new Error("that file isn't a picture the app can show (use JPEG, PNG, WebP, or GIF)");
    const blob = `mock-${data.length}-${data.slice(-24)}`;
    need().blobs[blob] = `data:${mime};base64,${data}`;
    need().production.photo = blob;
    return productionInfo();
  },
  set_estimate({ sid, minutes }: { sid: string; minutes: number | null }): void {
    if (minutes != null && minutes > 24 * 60) throw new Error("a scene can't take more than a day");
    const p = need();
    if (minutes) p.estimates[sid] = minutes;
    else delete p.estimates[sid];
  },
  set_synopsis({ sid, text }: { sid: string; text: string }): void {
    const t = text.split(/\s+/).filter(Boolean).join(" ");
    if ([...t].length > 160) throw new Error("keep the synopsis to one short line (160 characters at most)");
    const p = need();
    if (t) p.synopses[sid] = t;
    else delete p.synopses[sid];
  },
  export_contacts_pdf(): void {
    throw new Error("saving a PDF needs the desktop app");
  },
  script_revisions: ({ id }: { id: string }): Revision[] => script.revisions(doc(id)),
  start_revision: ({ id, before }: { id: string; before?: string | null }): Revision[] => script.startRevision(doc(id), before ?? ""),
  revision_before: ({ id }: { id: string }): string | null => script.revisionBefore(doc(id)),
  cancel_revision: ({ id }: { id: string }): Revision[] => script.cancelRevision(doc(id)),
  list_episodes: (): Episode[] => episodes(),
  list_versions: (): Version[] => [...need().savedVersions].sort((a, b) => b.saved_at.localeCompare(a.saved_at)),
  save_version({ name, by }: { name: string; by: string }): Version {
    const p = need();
    const n = name.trim();
    if (!n) throw new Error('give the version a name, like "Table read draft"');
    if ([...n].length > 80) throw new Error("keep the version name under 80 characters");
    const v = { id: uuid(), name: n, saved_at: new Date().toISOString(), by: by.trim(), documents: p.documents.length };
    p.savedVersions.push(v);
    return v;
  },
  rename_version({ id, name }: { id: string; name: string }): Version {
    const v = need().savedVersions.find((x) => x.id === id);
    if (!v) throw new Error("that saved version isn't on this computer");
    if (!name.trim()) throw new Error("the version needs a name");
    v.name = name.trim();
    return v;
  },
  delete_version({ id }: { id: string }): void {
    const p = need();
    p.savedVersions = p.savedVersions.filter((v) => v.id !== id);
  },
  open_version_as_copy(): ProjectSummary {
    throw new Error("opening a saved version needs the desktop app");
  },
  set_episode({ id, number }: { id: string; number: string }): Episode[] {
    const n = number.trim();
    if ([...n].length > 12) throw new Error("keep the episode number short, like 101 or 3");
    if (n && episodes().some((e) => e.script !== id && e.number.toLowerCase() === n.toLowerCase())) {
      throw new Error(`another script is already episode ${n}`);
    }
    const m = doc(id).getMap("episode");
    if (n) m.set("number", n);
    else m.delete("number");
    return episodes();
  },
  department({ category }: { category: string }): DepartmentItem[] {
    const p = need();
    return script.department([...p.docs.values()], p.elements, category);
  },
  // Saving files needs the desktop app; the browser prints instead (see savePdf).
  prepare_list_import(): never {
    throw new Error("importing a spreadsheet needs the desktop app");
  },
  import_list(): never {
    throw new Error("importing a spreadsheet needs the desktop app");
  },
  export_fdx(): void {
    throw new Error("saving a Final Draft file needs the desktop app");
  },
  export_spreadsheet(): void {
    throw new Error("saving a spreadsheet needs the desktop app");
  },
  export_breakdown_pdf(): void {
    throw new Error("saving a PDF needs the desktop app");
  },
  export_department_pdf(): void {
    throw new Error("saving a PDF needs the desktop app");
  },
  board: (): Board => board(),
  add_shoot_day({ date }: { date: string }): Board {
    checkDate(date);
    need().days.push({ id: uuid(), date: date.trim(), notes: "", strips: [] });
    return board();
  },
  update_shoot_day({ id, patch }: { id: string; patch: DayPatch }): Board {
    const d = day(id);
    if (patch.date != null) d.date = checkDate(patch.date);
    if (patch.notes != null) {
      d.notes = patch.notes.trim();
      writeRecord(need().calls, id, { notes: "" });
    }
    if (patch.second_unit != null) d.second_unit = patch.second_unit;
    return board();
  },
  remove_shoot_day({ id }: { id: string }): Board {
    const p = need();
    day(id);
    p.days = p.days.filter((d) => d.id !== id);
    return board();
  },
  move_shoot_day({ id, to }: { id: string; to: number }): Board {
    const p = need();
    const d = day(id);
    p.days = p.days.filter((x) => x !== d);
    p.days.splice(Math.min(to, p.days.length), 0, d);
    return board();
  },
  move_strip({ sid, day: dayId, index }: { sid: string; day: string | null; index: number }): Board {
    const target = dayId ? day(dayId) : null;
    if (target && !allStrips().some((s) => s.sid === sid)) throw new Error("that scene isn't in any script");
    const key = `s:${sid}`;
    for (const d of need().days) {
      for (let i = d.strips.length - 1; i >= 0; i--) {
        if (d.strips[i] !== key) continue;
        if (d === target && i < index) index--;
        d.strips.splice(i, 1);
      }
    }
    target?.strips.splice(Math.min(index, target.strips.length), 0, key);
    return board();
  },
  add_banner({ day: dayId, index, text }: { day: string; index: number; text: string }): Board {
    if (!text.trim()) throw new Error("a banner needs some text");
    const d = day(dayId);
    d.strips.splice(Math.min(index, d.strips.length), 0, `b:${text.trim()}`);
    return board();
  },
  move_banner({ fromDay, from, toDay, to }: { fromDay: string; from: number; toDay: string; to: number }): Board {
    const a = day(fromDay);
    const b = day(toDay);
    const key = a.strips[from];
    if (!key?.startsWith("b:")) throw new Error("there is no banner there");
    a.strips.splice(from, 1);
    if (a === b && from < to) to--;
    b.strips.splice(Math.min(to, b.strips.length), 0, key);
    return board();
  },
  remove_banner({ day: dayId, index }: { day: string; index: number }): Board {
    const d = day(dayId);
    if (!d.strips[index]?.startsWith("b:")) throw new Error("there is no banner there");
    d.strips.splice(index, 1);
    return board();
  },
  cast_list: (): CastMember[] => castList(),
  day_out_of_days: dayOutOfDays,
  rest_rules: (): RestRules => ({ ...need().rules }),
  set_rest_rules({ rules }: { rules: RestRules }): RestRules {
    for (const [v, what] of [[rules.crew_rest, "crew rest"], [rules.cast_rest, "cast rest"], [rules.minor_hours, "a minor's hours"]] as const)
      if (!(v > 0 && v <= 24)) throw new Error(`${what} must be between 0 and 24 hours`);
    need().rules = { ...rules };
    return { ...rules };
  },
  schedule_versions(): ScheduleVersions {
    const p = need();
    return {
      current: p.scheduleName.trim() || "Main schedule",
      versions: Object.entries(p.versions)
        .map(([id, v]) => ({ id, name: v.name, saved: v.saved, days: v.days.length, scenes: v.days.flatMap((d) => d.strips).filter((s) => s.startsWith("s:")).length }))
        .sort((a, b) => b.saved.localeCompare(a.saved) || a.id.localeCompare(b.id)),
    };
  },
  save_schedule_version({ name }: { name: string }): ScheduleVersions {
    const n = cleanVersionName(name);
    need().versions[uuid()] = { name: n, saved: new Date().toISOString(), days: structuredClone(need().days) };
    return mock.schedule_versions();
  },
  switch_schedule_version({ id }: { id: string }): Board {
    const p = need();
    const other = p.versions[id];
    if (!other) throw new Error(`no schedule version with id ${id}`);
    const current = p.scheduleName.trim() || "Main schedule";
    p.versions[id] = { name: current, saved: new Date().toISOString(), days: p.days };
    p.days = structuredClone(other.days);
    p.scheduleName = other.name;
    return board();
  },
  rename_schedule_version({ id, name }: { id: string | null; name: string }): ScheduleVersions {
    const n = cleanVersionName(name);
    if (id === null) need().scheduleName = n;
    else if (need().versions[id]) need().versions[id].name = n;
    else throw new Error(`no schedule version with id ${id}`);
    return mock.schedule_versions();
  },
  delete_schedule_version({ id }: { id: string }): ScheduleVersions {
    if (!need().versions[id]) throw new Error(`no schedule version with id ${id}`);
    delete need().versions[id];
    return mock.schedule_versions();
  },
  compare_schedule_version({ id }: { id: string }): ScheduleCompare {
    const p = need();
    const other = p.versions[id];
    if (!other) throw new Error(`no schedule version with id ${id}`);
    const dayOf = (days: MockProject["days"]) => {
      const m = new Map<string, number>();
      days.forEach((d, i) => d.strips.forEach((s) => s.startsWith("s:") && !m.has(s.slice(2)) && m.set(s.slice(2), i + 1)));
      return m;
    };
    const lastDate = (days: MockProject["days"]) => days.map((d) => d.date).filter(Boolean).sort().at(-1) ?? "";
    const [here, there] = [dayOf(p.days), dayOf(other.days)];
    return {
      current: p.scheduleName.trim() || "Main schedule",
      other: other.name,
      current_days: p.days.length,
      other_days: other.days.length,
      current_end: lastDate(p.days),
      other_end: lastDate(other.days),
      changes: allStrips()
        .filter((s) => (here.get(s.sid) ?? null) !== (there.get(s.sid) ?? null))
        .map((s) => ({ sid: s.sid, number: sceneNum(s), heading: s.heading, current_day: here.get(s.sid) ?? null, other_day: there.get(s.sid) ?? null })),
    };
  },
  set_clash_ok({ key, ok }: { key: string; ok: boolean }): Clash[] {
    const rest = (need().clashesOk ?? []).filter((k) => k !== key);
    need().clashesOk = ok ? [...rest, key] : rest;
    return mock.list_clashes();
  },
  list_clashes(): Clash[] {
    // Mirrors the core's checks, except rented equipment dates.
    const found: Omit<Clash, "key" | "ok">[] = [];
    const out = { push: (c: Omit<Clash, "key" | "ok" | "subject"> & { subject?: string }) => found.push({ subject: "", ...c }) };
    const key = (s: string) => s.trim().toUpperCase();
    const cue = (s: string) => key(s.split("(")[0]);
    const actorOf = new Map(castList().filter((c) => c.actor.trim()).map((c) => [cue(c.element.name), c.actor.trim()]));
    const nice = (d: string) => {
      const t = new Date(d + "T12:00:00");
      return isNaN(t.getTime()) ? d : t.toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric" }).replace(",", "");
    };
    const b = board();
    const scenes = (d: Board["days"][number]) => d.strips.flatMap((s) => (s.kind === "scene" ? [s.scene] : []));
    const label = (d: Board["days"][number]) => (d.second_unit ? `2nd unit day ${d.number}` : `Day ${d.number}`);
    const byDate = new Map<string, Board["days"]>();
    for (const d of b.days) if (d.date) byDate.set(d.date, [...(byDate.get(d.date) ?? []), d]);
    for (const [date, days] of [...byDate].sort()) {
      for (const unit of [false, true]) {
        const same = days.filter((d) => !!d.second_unit === unit);
        if (same.length > 1) out.push({ severity: "clash", kind: "same_date", fix_in: "stripboard", day: same[1].id, message: `${same.map(label).join(" and ")} are both on ${nice(date)}.` });
      }
      const main = days.filter((d) => !d.second_unit), second = days.filter((d) => d.second_unit);
      if (!main.length || !second.length) continue;
      const people = (ds: typeof days) => new Map(ds.flatMap(scenes).flatMap((s) => s.cast).flatMap((c) => { const a = actorOf.get(cue(c)); return a ? [[key(a), a] as const] : []; }));
      const a = people(main), bb = people(second);
      for (const k of [...a.keys()].filter((k) => bb.has(k)).sort())
        out.push({ severity: "clash", kind: "actor_two_units", fix_in: "stripboard", day: second[0].id, subject: a.get(k), message: `${a.get(k)} is needed by both units on ${nice(date)}.` });
      const sets = (ds: typeof days) => new Set(ds.flatMap(scenes).map((s) => key(s.set)).filter(Boolean));
      const sb = sets(second);
      for (const set of [...sets(main)].filter((s) => sb.has(s)).sort())
        out.push({ severity: "clash", kind: "set_two_units", fix_in: "stripboard", day: second[0].id, subject: set, message: `Both units are at ${set} on ${nice(date)}.` });
    }
    const noActor = new Map<string, [string, string]>();
    const usedSets = new Map<string, string>();
    for (const d of b.days) {
      const sc = scenes(d);
      for (const s of sc) {
        const who = new Map<string, string[]>();
        for (const c of s.cast) {
          const a = actorOf.get(cue(c));
          if (a) who.set(a, [...(who.get(a) ?? []), cue(c)]);
          else if (!noActor.has(cue(c))) noActor.set(cue(c), [c.split("(")[0].trim(), d.id]);
        }
        for (const [a, cs] of [...who].sort()) if (cs.length > 1)
          out.push({ severity: "clash", kind: "actor_two_parts", fix_in: "people", day: d.id, subject: a, message: `${a} plays ${cs.join(" and ")} in scene ${s.number}.` });
        if (s.set.trim() && !usedSets.has(key(s.set))) usedSets.set(key(s.set), d.id);
      }
      if (sc.length && !d.date) out.push({ severity: "missing", kind: "no_date", fix_in: "stripboard", day: d.id, message: `${label(d)} has scenes but no date.` });
    }
    for (const [, [c, day]] of [...noActor].sort()) out.push({ severity: "missing", kind: "no_actor", fix_in: "people", day, subject: c, message: `${c} is scheduled but has no actor yet.` });
    const place = new Map(locationList().map((l) => [key(l.set), l]));
    for (const [set, day] of [...usedSets].sort()) {
      const l = place.get(set);
      if (!l?.address.trim()) out.push({ severity: "missing", kind: "no_address", fix_in: "people", day, subject: l?.set ?? set, message: `${set} is scheduled but has no address.` });
      if (!l?.hospital.trim()) out.push({ severity: "missing", kind: "no_hospital", fix_in: "people", day, subject: l?.set ?? set, message: `${set} has no nearest hospital for the call sheet.` });
    }
    const ok = new Set(need().clashesOk ?? []);
    return found
      .map((c) => ({ ...c, key: `${c.kind}:${c.message.toLowerCase()}`, ok: false }))
      .map((c) => ({ ...c, ok: ok.has(c.key) }))
      .sort((x, y) => (x.severity === y.severity ? 0 : x.severity === "clash" ? -1 : 1));
  },
  schedule_warnings(): ScheduleWarning[] {
    const minors = new Set(castList().filter((c) => c.minor).map((c) => c.element.id));
    return scheduleWarnings(board().days.map((d) => callSheet(d.id)), need().rules, minors);
  },
  set_dood_mark({ day, element, character, mark }: { day: string; element: string | null; character: string; mark: DoodMark | null }): DayOutOfDays {
    if (!board().days.some((d) => d.id === day)) throw new Error(`no shoot day with id ${day}`);
    if (!element && !character.trim()) throw new Error("say whose day this is");
    const key = `${day}|${element ?? `name:${character.trim().toUpperCase()}`}`;
    if (mark) need().dood[key] = mark;
    else delete need().dood[key];
    return dayOutOfDays();
  },
  update_cast({ element, patch }: { element: string; patch: CastPatch }): CastMember[] {
    if (!need().elements.some((e) => e.id === element && e.category === "cast")) throw new Error(`no element with id ${element}`);
    const n = patch.number?.trim();
    if (n && !(Number.isInteger(Number(n)) && Number(n) > 0)) throw new Error(`"${n}" is not a cast number (use 1, 2, 3…)`);
    const { minor, ...rest } = patch;
    writeRecord(need().cast, element, minor === undefined ? rest : { ...rest, minor: minor ? "yes" : "" });
    return castList();
  },
  locations: (): Location[] => locationList(),
  update_location({ set, patch }: { set: string; patch: LocationPatch }): Location[] {
    const key = set.trim().toUpperCase();
    if (!key) throw new Error("a location needs a set name");
    writeRecord(need().locations, key, patch);
    return locationList();
  },
  crew: (): CrewMember[] => crewList(),
  me({ knownAs }: { knownAs?: string | null }): Profile | null {
    const crew = crewList();
    const same = (n: string) => (c: CrewMember) => !!n.trim() && c.name.trim().toLowerCase() === n.trim().toLowerCase();
    const main = crew.find((c) => c.id === need().me) ?? (knownAs ? crew.find(same(knownAs)) : undefined);
    if (!main) return knownAs?.trim() ? { id: "00000000-0000-0000-0000-000000000000", name: knownAs.trim(), roles: [] } : null;
    const roles = [main.role, ...crew.filter((c) => same(main.name)(c) && c.id !== main.id).map((c) => c.role)];
    return { id: main.id, name: main.name, roles: [...new Set(roles.filter((r) => r.trim()))] };
  },
  set_me({ patch }: { patch: ProfilePatch }): Profile {
    const p = need();
    const name = patch.name?.trim();
    if (patch.name !== undefined && !name) throw new Error("type your name");
    const same = (n: string) => (c: CrewMember) => c.name.trim().toLowerCase() === n.trim().toLowerCase();
    let main = crewList().find((c) => c.id === p.me);
    if (!main) {
      if (!name) throw new Error("type your name");
      main = crewList().find(same(name));
      if (!main) {
        const id = uuid();
        writeRecord(p.crew, id, { name, role: "Producer", department: "Production" });
        main = crewList().find((c) => c.id === id)!;
      }
      p.me = main.id;
    }
    const old = main.name;
    if (name && name !== old) {
      for (const c of crewList().filter(same(old))) writeRecord(p.crew, c.id, { name });
      // Your messages, picture, and color follow the new name (core rename_person).
      for (const r of Object.values(p.comments)) if ((r.author ?? "").trim().toLowerCase() === old.trim().toLowerCase()) r.author = name;
      const [ok, nk] = [old.trim().toLowerCase(), name.toLowerCase()];
      for (const m of [p.avatars, p.colors ?? {}]) if (ok !== nk && m[ok] && !m[nk]) { m[nk] = m[ok]; delete m[ok]; }
    }
    const now = name ?? old;
    if (patch.director !== undefined) {
      const dirs = crewList().filter((c) => same(now)(c) && c.id !== main!.id && c.role.toLowerCase() === "director");
      if (patch.director && !dirs.length && main.role.toLowerCase() !== "director") {
        writeRecord(p.crew, uuid(), { name: now, role: "Director", department: "Direction", phone: main.phone, email: main.email });
      } else if (!patch.director) for (const d of dirs) delete p.crew[d.id];
    }
    return mock.me({})!;
  },
  add_crew({ patch }: { patch: CrewPatch }): CrewMember[] {
    if (!patch.name?.trim()) throw new Error("a crew member needs a name");
    writeRecord(need().crew, uuid(), patch);
    return crewList();
  },
  update_crew({ id, patch }: { id: string; patch: CrewPatch }): CrewMember[] {
    if (!need().crew[id]) throw new Error(`no crew member with id ${id}`);
    if (patch.name !== undefined && !patch.name.trim()) throw new Error("a crew member needs a name");
    writeRecord(need().crew, id, patch);
    return crewList();
  },
  reorder_cast({ elements }: { elements: string[] }): CastMember[] {
    saveOrder(need().cast, elements, castList().map((c) => c.element.id), "number");
    return castList();
  },
  reorder_crew({ ids }: { ids: string[] }): CrewMember[] {
    saveOrder(need().crew, ids, crewList().map((c) => c.id), "order");
    return crewList();
  },
  reorder_locations({ sets }: { sets: string[] }): Location[] {
    saveOrder(need().locations, sets.map((s) => s.trim().toUpperCase()), locationList().map((l) => l.set), "order");
    return locationList();
  },
  remove_crew({ id }: { id: string }): CrewMember[] {
    const p = need();
    const kept = p.crew[id];
    delete p.crew[id];
    return crewList();
  },
  call_sheet: ({ day: d }: { day: string }): CallSheet => callSheet(d),
  // Online lookups: canned answers, since the mock never goes online.
  lookup_address: ({ address }: { address: string }): Place[] =>
    address.trim() ? [{ label: `${address.trim()}, Portland, Oregon, United States`, position: { lat: 45.5231, lon: -122.6765 } }] : [],
  find_hospitals: (): Hospital[] => [
    { name: "Legacy Good Samaritan Medical Center", address: "1015 NW 22nd Ave, Portland", phone: "503-413-7711", km: 2.1, emergency: true },
    { name: "OHSU Hospital", address: "3181 SW Sam Jackson Park Rd, Portland", phone: "", km: 3.4, emergency: true },
  ],
  fetch_forecast: ({ date }: { date: string }): string | null => (date ? "Chance Rain, high 48°F, low 39°F" : null),
  update_call_times({ day: d, patch }: { day: string; patch: Partial<CallTimes> }): CallSheet {
    const shootDay = day(d);
    if (patch.notes != null) {
      // One field with the stripboard's notes for the day.
      shootDay.notes = patch.notes.trim();
      patch = { ...patch, notes: "" };
    }
    writeRecord(need().calls, d, patch);
    return callSheet(d);
  },
  update_cast_call({ day: d, element, character, patch }: { day: string; element: string | null; character: string; patch: CastCallPatch }): CallSheet {
    day(d);
    const key = `cast:${element ?? character.trim().toUpperCase()}`;
    writeRecord(need().calls, d, Object.fromEntries(Object.entries(patch).map(([k, v]) => [`${key}:${k}`, v])));
    return callSheet(d);
  },
  update_crew_call({ day: d, crew, call }: { day: string; crew: string; call: string }): CallSheet {
    day(d);
    writeRecord(need().calls, d, { [`crew:${crew}`]: call });
    return callSheet(d);
  },
  shot_list: (): SceneShots[] => shotList(),
  orphan_shots: (): Shot[] => orphanShots(),
  add_shot({ sid, patch }: { sid: string; patch: ShotPatch }): SceneShots[] {
    if (!allStrips().some((s) => s.sid === sid)) throw new Error("that scene isn't in any script");
    const id = uuid();
    writeShot(id, { ...patch }, sid);
    (need().shotOrder[sid] ??= []).push(id);
    return shotList();
  },
  update_shot({ id, patch }: { id: string; patch: ShotPatch }): SceneShots[] {
    if (!need().shots[id]) throw new Error(`no shot with id ${id}`);
    writeShot(id, patch);
    return shotList();
  },
  remove_shot({ id }: { id: string }): SceneShots[] {
    const p = need();
    const s = p.shots[id];
    if (!s) throw new Error(`no shot with id ${id}`);
    const at = (p.shotOrder[s.sid] ?? []).indexOf(id);
    delete p.shots[id];
    p.shotOrder[s.sid] = (p.shotOrder[s.sid] ?? []).filter((x) => x !== id);
    return shotList();
  },
  move_shot({ id, to }: { id: string; to: number }): SceneShots[] {
    const p = need();
    const s = p.shots[id];
    if (!s) throw new Error(`no shot with id ${id}`);
    const ids = (shotList().find((x) => x.scene.sid === s.sid)?.shots ?? []).map((x) => x.id).filter((x) => x !== id);
    ids.splice(Math.min(to, ids.length), 0, id);
    p.shotOrder[s.sid] = ids;
    return shotList();
  },
  export_shot_list_pdf(): void {
    throw new Error("saving a PDF needs the desktop app");
  },
  equipment: (): EquipmentItem[] => equipmentList(),
  add_equipment({ patch }: { patch: EquipmentPatch }): EquipmentItem[] {
    if (!patch.name?.trim()) throw new Error("an equipment row needs a name");
    checkDate(patch.pickup ?? "");
    checkDate(patch.return_date ?? "");
    writeRecord(need().equipment, uuid(), patch);
    return equipmentList();
  },
  update_equipment({ id, patch }: { id: string; patch: EquipmentPatch }): EquipmentItem[] {
    if (!need().equipment[id]) throw new Error(`no equipment row with id ${id}`);
    if (patch.name !== undefined && !patch.name.trim()) throw new Error("an equipment row needs a name");
    checkDate(patch.pickup ?? "");
    checkDate(patch.return_date ?? "");
    if (patch.rate_per !== undefined && !["day", "week", "flat"].includes(patch.rate_per)) throw new Error(`a rate is per day, week, or flat, not "${patch.rate_per}"`);
    writeRecord(need().equipment, id, patch);
    // Like Workspace::update_equipment: a breakdown row's name is its tag name.
    const el = need().elements.find((e) => e.id === need().equipment[id].element);
    if (el && patch.name !== undefined && el.name !== patch.name.trim()) mock.update_element({ id: el.id, patch: { name: patch.name } });
    return equipmentList();
  },
  remove_equipment({ id }: { id: string }): EquipmentItem[] {
    const p = need();
    const el = p.equipment[id]?.element;
    if (el) need().equipmentDismissed = [...(need().equipmentDismissed ?? []), el];
    delete need().equipment[id];
    return equipmentList();
  },
  equipment_from_breakdown({ category, department }: { category: string; department: string }): { items: EquipmentItem[]; added: number } {
    checkCategory(category);
    const linked = new Set([...equipmentList().map((e) => e.element), ...(need().equipmentDismissed ?? [])]);
    const add = need().elements.filter((e) => e.category === category && !linked.has(e.id) && !e.in_post);
    for (const e of add) writeRecord(need().equipment, uuid(), { department, name: e.name, quantity: "1", notes: e.notes || undefined, element: e.id });
    return { items: equipmentList(), added: add.length };
  },
  export_equipment_pdf(): void {
    throw new Error("saving a PDF needs the desktop app");
  },
  // Sync needs real folders and other computers, so the browser preview only
  // shows the settings; it never pretends to sync.
  sync_status(): SyncStatus {
    need();
    return { folder: null };
  },
  share_to_folder(): SyncStatus {
    throw new Error("sharing needs the desktop app");
  },
  stop_folder_sync(): SyncStatus {
    return { folder: null };
  },
  find_shared_projects(): SharedProject[] {
    throw new Error("opening a shared project needs the desktop app");
  },
  join_shared_project(): ProjectSummary {
    throw new Error("opening a shared project needs the desktop app");
  },
  server_status(): ServerStatus {
    if (demoServer) {
      const producer = { producer: true, script: true, breakdown: true, schedule: true };
      return {
        url: "http://192.168.1.20:7878", connected: true, server_name: "This computer", my_name: demoServer.me, access: producer,
        access_text: "Producer", people: demoServer.members.slice(0, 1).map((m) => ({ member: m.id, name: m.name, place: "stripboard" })),
        members: demoServer.members, problem: null, mail: null, mail_result: null,
        hosting: { address: "http://192.168.1.20:7878", setup_code: "4821-7730" }, knocks: demoServer.knocks, paused: false, rejected: false,
      };
    }
    return {
      url: null, connected: false, server_name: "", my_name: "", access: null, access_text: "",
      people: [], members: [], problem: null, mail: null, mail_result: null, hosting: null, knocks: [], paused: false, rejected: false,
    };
  },
  /** Screenshots and tests only: pretend this browser is hosting, so the crew screens can be seen. */
  demo_hosting({ me }: { me: string }): void {
    demoServer = { me, members: [], knocks: [] };
  },
  /** Screenshots and tests only: someone on the same Wi-Fi asks to join the demo host. */
  demo_knock({ name }: { name: string }): void {
    demoServer?.knocks.push({ id: uuid(), name });
  },
  lan_productions(): LanProduction[] {
    return [{ id: "demo-production", title: "The Long Night", url: "http://192.168.1.20:7878" }];
  },
  lan_knock({ name }: { url: string; project: string; name: string }): string {
    if (!name.trim()) throw new Error("give your name");
    const id = uuid();
    demoKnocks.set(id, { state: "waiting", link: null });
    return id;
  },
  lan_names(): string[] {
    return ["Bo Diaz", "Sam Lee"];
  },
  lan_knock_status({ id }: { url: string; id: string }): KnockAnswer {
    return demoKnocks.get(id) ?? { state: "out", link: null };
  },
  answer_knock({ knock, role, person }: { knock: string; role: string | null; person?: string | null }): void {
    if (!demoServer) throw new Error("needs the desktop app");
    const k = demoServer.knocks.find((x) => x.id === knock);
    if (!k) throw new Error("they stopped waiting");
    demoServer.knocks = demoServer.knocks.filter((x) => x.id !== knock);
    const norm = (n: string) => n.trim().split(/\s+/).join(" ").toLowerCase();
    const name = person?.trim() || k.name;
    if (role !== null && !demoServer.members.some((m) => norm(m.name) === norm(name))) {
      mock.invite({ name, email: "", role, access: null });
    }
  },
  host_here(): ServerStatus {
    throw new Error("hosting needs the desktop app");
  },
  connect_server(): ServerStatus {
    throw new Error("connecting to a sync server needs the desktop app");
  },
  stop_server_sync(): ServerStatus {
    return mock.server_status();
  },
  reconnect_server(): ServerStatus {
    return mock.server_status();
  },
  leave_production(): ServerStatus {
    return mock.server_status();
  },
  check_invite(): InviteInfo {
    throw new Error("joining needs the desktop app");
  },
  join_with_link(): ProjectSummary {
    throw new Error("joining needs the desktop app");
  },
  set_place(): void {},
  send_cursor(): void {},
  members(): Member[] {
    return demoServer?.members ?? [];
  },
  invite({ name, email, role, access }: { name: string; email: string; role: string; access: Access | null }): Member[] {
    if (!demoServer) throw new Error("inviting needs the desktop app");
    if (!name.trim()) throw new Error("the person needs a name");
    const norm = (n: string) => n.trim().split(/\s+/).join(" ").toLowerCase();
    if (demoServer.members.some((m) => norm(m.name) === norm(name))) {
      throw new Error(`${name.trim()} is already invited; copy their link from the list instead`);
    }
    demoServer.members.push({
      id: uuid(), name: name.trim(), email: email.trim(), role, access: access ?? accessForRole(role),
      link: `http://192.168.1.20:7878/join/${uuid().slice(0, 12)}`, alerts: !!email.trim(),
    });
    return demoServer.members;
  },
  update_member({ member, role, access, alerts }: { member: string; role: string | null; access: Access | null; alerts: boolean | null }): Member[] {
    if (!demoServer) throw new Error("needs the desktop app");
    const m = demoServer.members.find((x) => x.id === member);
    if (m) {
      if (role !== null) { m.role = role; m.access = accessForRole(role); }
      if (access) m.access = access;
      if (alerts !== null) m.alerts = alerts;
    }
    return demoServer.members;
  },
  remove_member({ member }: { member: string }): Member[] {
    if (!demoServer) throw new Error("needs the desktop app");
    demoServer.members = demoServer.members.filter((m) => m.id !== member);
    return demoServer.members;
  },
  new_link({ member }: { member: string }): Member[] {
    if (!demoServer) throw new Error("needs the desktop app");
    const m = demoServer.members.find((x) => x.id === member);
    if (m) m.link = `http://192.168.1.20:7878/join/${uuid().slice(0, 12)}`;
    return demoServer.members;
  },
  comments: ({ target }: { target?: string | null }): Comment[] => commentList(target),
  comment_counts(): Record<string, number> {
    const out: Record<string, number> = {};
    for (const c of commentList()) if (!c.resolved && !c.parent) out[c.target] = (out[c.target] ?? 0) + 1;
    return out;
  },
  add_comment({ comment }: { comment: NewComment }): Comment[] {
    const { author, text } = comment;
    let target = comment.target;
    let parent = "";
    if (comment.parent) {
      const c = commentList().find((x) => x.id === comment.parent);
      if (!c) throw new Error("that comment is gone");
      target = c.target;
      parent = c.parent ?? c.id;
    }
    const t = text.trim();
    if (!t) throw new Error("the comment is empty");
    if ([...t].length > 4000) throw new Error("keep comments under 4,000 characters");
    if (!COMMENT_TARGET.test(target)) throw new Error(`can't comment on "${target}"`);
    writeRecord(need().comments, uuid(), {
      target, author: author.trim() || "Someone", text: t, at: new Date().toISOString(), parent,
      place: (comment.place ?? "").trim().slice(0, 200), link: (comment.link ?? "").slice(0, 2000),
    });
    return commentList(target);
  },
  avatars(): Record<string, string> {
    return { ...need().avatars };
  },
  mention_names(): string[] {
    return mentionable();
  },
  person_colors(): Record<string, string> {
    return { ...(need().colors ?? {}) };
  },
  set_person_color({ name, color }: { name: string; color: string | null }): Record<string, string> {
    const key = name.trim().toLowerCase();
    if (!key) throw new Error("type your name first");
    const p = need();
    p.colors ??= {};
    if (color === null) delete p.colors[key];
    else if (/^#[0-9a-f]{6}$/i.test(color.trim())) p.colors[key] = color.trim().toLowerCase();
    else throw new Error("pick a color from the list");
    return { ...p.colors };
  },
  set_avatar({ name, data }: { name: string; data: string | null }): Record<string, string> {
    const key = name.trim().toLowerCase();
    if (!key) throw new Error("type your name first");
    if (data === null) {
      delete need().avatars[key];
    } else {
      const bytes = fromBase64(data);
      if (bytes.length > 256 * 1024) throw new Error("that picture is too big for a profile picture");
      const mime = imageMime(bytes);
      if (!mime) throw new Error("that file isn't a picture the app can show (use JPEG, PNG, WebP, or GIF)");
      const blob = `mock-${data.length}-${data.slice(-24)}`;
      need().blobs[blob] = `data:${mime};base64,${data}`;
      need().avatars[key] = blob;
    }
    return { ...need().avatars };
  },
  resolve_comment({ id, resolved }: { id: string; resolved: boolean }): Comment[] {
    const target = commentTarget(id);
    need().comments[id].resolved = resolved ? "yes" : "";
    return commentList(target);
  },
  remove_comment({ id }: { id: string }): Comment[] {
    const target = commentTarget(id);
    delete need().comments[id];
    for (const [k, r] of Object.entries(need().comments)) if (r.parent === id) delete need().comments[k];
    return commentList(target);
  },
  get_mail(): MailView | null {
    return null;
  },
  set_mail(): MailView | null {
    throw new Error("email alerts need the desktop app");
  },
  test_mail(): string {
    throw new Error("email alerts need the desktop app");
  },
  send_invite(): string {
    throw new Error("email needs the desktop app");
  },
  publish_call_sheet({ day, by }: { day: string; by: string }): Publishing {
    const sheet = callSheet(day);
    const p = need();
    const version = Math.max(0, ...Object.values(p.published).filter((x) => x.day === day).map((x) => x.version)) + 1;
    p.published[`${day}|${String(version).padStart(4, "0")}`] = { day, version, published_at: new Date().toISOString(), by: by.trim().slice(0, 80), sheet: structuredClone(sheet) };
    return publishing(day);
  },
  call_sheet_publishing: ({ day }: { day: string }): Publishing => publishing(day),
  /** Test hook: what the server does when someone opens the phone view. */
  record_call_sheet_opened({ day, version, name }: { day: string; version: number; name: string }): boolean {
    const k = `${day}|${String(version).padStart(4, "0")}|${name.trim().toLowerCase()}`;
    if (!name.trim() || need().opened[k]) return false;
    need().opened[k] = { name: name.trim(), at: new Date().toISOString() };
    return true;
  },
  sent_call_sheets: (): string[] => [...new Set(Object.values(need().published).map((x) => x.day))],
  // Printed pages: the mock counts about 54 lines a page and keeps the lock date.
  pages_info({ script: id }: { script: string }): PagesInfo {
    const lines = script.scenes(doc(id)).reduce((n, s) => n + Math.max(1, s.eighths) * 7, 0);
    const lockedAt = need().pagesLocked[id] ?? null;
    return { count: Math.max(1, Math.ceil(lines / 54)), locked_at: lockedAt, added: [] };
  },
  lock_pages({ script: id, lock }: { script: string; lock: boolean }): PagesInfo {
    if (lock) need().pagesLocked[id] = new Date().toISOString().slice(0, 10);
    else delete need().pagesLocked[id];
    return mock.pages_info({ script: id });
  },
  export_script_pdf(): void {
    throw new Error("saving a PDF needs the desktop app");
  },
  export_sides_pdf(): void {
    throw new Error("saving a PDF needs the desktop app");
  },
  export_package(): number {
    throw new Error("saving a package needs the desktop app");
  },
  export_published_call_sheet_pdf(): void {
    throw new Error("saving a PDF needs the desktop app");
  },
  daily_report: ({ day }: { day: string }): DailyReport => dailyReport(day),
  exhibit_g: ({ day }: { day: string }): ExhibitG => exhibitG(day),
  set_actor_times({ day, element, character, patch }: { day: string; element: string | null; character: string; patch: ActorTimesPatch }): ExhibitG {
    if (!need().days.some((d) => d.id === day)) throw new Error(`no shoot day with id ${day}`);
    const k = `cast:${element ?? character.toUpperCase()}`;
    const keyed: Record<string, string> = {};
    for (const f of TIME_FIELDS) if (typeof patch[f] === "string") keyed[`${k}:${f}`] = patch[f]!;
    writeRecord((need().exhibit ??= {}), day, keyed);
    return exhibitG(day);
  },
  export_exhibit_g_pdf(): void {
    throw new Error("saving a PDF needs the desktop app");
  },
  update_daily_report: ({ day, patch }: { day: string; patch: DailyReportPatch }): DailyReport => changeReport(day, patch),
  set_report_scene: ({ day, sid, status }: { day: string; sid: string; status: SceneStatus }): DailyReport =>
    changeReport(day, { [`scene:${sid}`]: status === "unknown" ? "" : status }),
  set_report_cast({ day, element, character, arrived, wrapped }: { day: string; element: string | null; character: string; arrived: string | null; wrapped: string | null }): DailyReport {
    const k = `cast:${element ?? character.trim().toUpperCase()}`;
    return changeReport(day, { [`${k}:arrived`]: arrived, [`${k}:wrapped`]: wrapped });
  },
  export_daily_report_pdf(): void {
    throw new Error("saving a PDF needs the desktop app");
  },
  reference_images: ({ target }: { target: string | null }): RefImage[] => refImages(target),
  reference_image_counts(): Record<string, number> {
    const out: Record<string, number> = {};
    for (const i of refImages(null)) out[i.target] = (out[i.target] ?? 0) + 1;
    return out;
  },
  add_reference_image({ target, data, name, by }: { target: string; data: string; name: string; by: string }): RefImage[] {
    const [kind, id] = target.split(/:(.*)/s);
    if (!["shot", "element", "location"].includes(kind) || !id) throw new Error(`can't attach a picture to "${target}"`);
    const bytes = fromBase64(data);
    if (bytes.length > 12 * 1024 * 1024) throw new Error("that picture is too big (over 12 MB)");
    const mime = imageMime(bytes);
    if (!mime) throw new Error("that file isn't a picture the app can show (use JPEG, PNG, WebP, or GIF)");
    const blob = `mock-${data.length}-${data.slice(-24)}`;
    need().blobs[blob] = `data:${mime};base64,${data}`;
    const key = uuid();
    need().images[key] = { id: key, target, blob, mime, name: name.trim().slice(0, 120), caption: "", added_by: by.trim() || "Someone", at: new Date().toISOString() };
    return refImages(target);
  },
  set_reference_caption({ id, caption }: { id: string; caption: string }): RefImage[] {
    const i = need().images[id];
    if (!i) throw new Error("that picture is gone");
    i.caption = caption.trim().slice(0, 500);
    return refImages(i.target);
  },
  remove_reference_image({ id }: { id: string }): RefImage[] {
    const i = need().images[id];
    if (!i) throw new Error("that picture is gone");
    delete need().images[id];
    return refImages(i.target);
  },
  store_managed: (): boolean => false,
  tagging_model_status: (): TaggingModelStatus => ({ name: "IBM Granite 4.1 3B", license: "Apache License 2.0", bytes: 2_100_000_000, installed: false, busy: false }),
  download_tagging_model(): void {
    throw new Error("the tagging model needs the desktop app");
  },
  cancel_tagging_model(): void {},
  remove_tagging_model(): void {},
  run_tagging_model(): TaggingResult {
    throw new Error("the tagging model needs the desktop app");
  },
  storyboard_frames: (): Frame[] => frameList(null),
  review_stats(): ReviewStat[] {
    const out = new Map<string, ReviewStat>();
    for (const d of scriptDocs()) {
      d.getMap<number>("review_stats").forEach((n, key) => {
        const [source, category, outcome] = key.split("|");
        if ((source !== "words" && source !== "model") || !category || !outcome) return;
        const k = `${category}|${source}`;
        const s = out.get(k) ?? { category, source, accepted: 0, changed: 0, rejected: 0 };
        if (outcome === "accepted" || outcome === "changed" || outcome === "rejected") s[outcome] += Math.max(0, Math.floor(Number(n) || 0));
        out.set(k, s);
      });
    }
    return [...out.values()].sort((a, b) => a.category.localeCompare(b.category) || a.source.localeCompare(b.source));
  },
  add_frame({ shot, data, drawn }: { shot: string; data: string; drawn: boolean }): Frame[] {
    const p = need();
    if (!Object.keys(p.shots).includes(shot)) throw new Error("that shot is no longer on the shot list");
    const pic = mockPicture(data);
    p.frames[uuid()] = { shot, ...pic, drawn: drawn ? "yes" : "", caption: "", pos: String(frameList(shot).length) };
    return frameList(shot);
  },
  replace_frame({ id, data, drawn }: { id: string; data: string; drawn: boolean }): Frame[] {
    const f = frameRecord(id);
    Object.assign(f, mockPicture(data), { drawn: drawn ? "yes" : "", stage: "" });
    return frameList(f.shot);
  },
  set_frame_caption({ id, caption }: { id: string; caption: string }): Frame[] {
    const f = frameRecord(id);
    const c = caption.trim();
    if ([...c].length > 300) throw new Error("keep the caption short (300 characters at most)");
    f.caption = c;
    return frameList(f.shot);
  },
  set_frame_stage({ id, stage }: { id: string; stage: string }): Frame[] {
    const f = frameRecord(id);
    if (stage.length > 256 * 1024) throw new Error("that blocking setup is too big");
    if (stage) {
      let v: unknown;
      try {
        v = JSON.parse(stage);
      } catch {
        v = null;
      }
      if (!v || typeof v !== "object" || Array.isArray(v)) throw new Error("that blocking setup couldn't be read");
    }
    f.stage = stage;
    return frameList(f.shot);
  },
  move_frame({ id, index }: { id: string; index: number }): Frame[] {
    const f = frameRecord(id);
    const order = frameList(f.shot).map((x) => x.id).filter((x) => x !== id);
    order.splice(Math.min(index, order.length), 0, id);
    order.forEach((x, i) => (need().frames[x].pos = String(i)));
    return frameList(f.shot);
  },
  remove_frame({ id }: { id: string }): Frame[] {
    const f = frameRecord(id);
    delete need().frames[id];
    return frameList(f.shot);
  },
  overheads({ sid }: { sid?: string | null }): Overhead[] {
    const scriptOrder = allStrips().map((s) => s.sid);
    return Object.entries(need().overheads ?? {})
      .filter(([, f]) => f.sid && (!sid || f.sid === sid))
      .map(([id, f]) => ({ id, f }))
      .sort((a, b) => {
        const sa = scriptOrder.indexOf(a.f.sid), sb = scriptOrder.indexOf(b.f.sid);
        return (sa < 0 ? Infinity : sa) - (sb < 0 ? Infinity : sb) || Number(a.f.pos || 0) - Number(b.f.pos || 0) || a.id.localeCompare(b.id);
      })
      .map(({ id, f }) => ({
        id, sid: f.sid, shot: f.shot || null, frame: f.frame || null, title: f.title ?? "", plan: f.plan ?? "", picture: f.picture ?? "",
      }));
  },
  // Working alone in the browser: every department.
  my_gear_departments: (): string[] | null => null,
  add_overhead({ sid, patch }: { sid: string; patch: OverheadPatch }): Overhead {
    if (!allStrips().some((s) => s.sid === sid)) throw new Error("that scene isn't in the script any more");
    checkOverhead(sid, patch);
    const id = uuid();
    const p = need();
    p.overheads ??= {};
    p.overheads[id] = { sid, pos: String(mock.overheads({ sid }).length) };
    writeOverhead(id, patch);
    return mock.overheads({}).find((o) => o.id === id)!;
  },
  update_overhead({ id, patch }: { id: string; patch: OverheadPatch }): Overhead {
    const o = mock.overheads({}).find((x) => x.id === id);
    if (!o) throw new Error("that overhead is gone");
    checkOverhead(o.sid, patch);
    writeOverhead(id, patch);
    return mock.overheads({}).find((x) => x.id === id)!;
  },
  remove_overhead({ id }: { id: string }): void {
    const p = need();
    if (!p.overheads?.[id]) throw new Error("that overhead is gone");
    delete p.overheads[id];
  },
  export_overheads_pdf(): void {
    throw new Error("saving a PDF needs the desktop app");
  },
  export_storyboard_pdf(): void {
    throw new Error("saving a PDF needs the desktop app");
  },
  image_data({ blob }: { blob: string }): string {
    const url = need().blobs[blob];
    if (!url) throw new Error("that picture isn't on this computer yet");
    return url;
  },
  export_location_packets_pdf(): void {
    throw new Error("saving a PDF needs the desktop app");
  },
  export_call_sheet_pdf(): void {
    throw new Error("saving a PDF needs the desktop app");
  },
  set_pdf_watermark(): void {},
  export_dood_pdf(): void {
    throw new Error("saving a PDF needs the desktop app");
  },
  export_schedule_pdf(): void {
    throw new Error("saving a PDF needs the desktop app");
  },
  set_pro_tools({ pro }: { pro: ProTools }): ProjectSummary {
    const features: string[] = [];
    for (const f of pro.features.filter((f) => f !== "publish_call_sheets")) {
      if (!PRO_FEATURES.some((k) => k.key === f)) throw new Error(`there's no advanced production tool called "${f}"`);
      if (!features.includes(f)) features.push(f);
    }
    const hidden = [...new Set((pro.hidden ?? []).filter((h) => h && h !== "script"))];
    const kind = ["student_short", "indie_feature", "union_shoot", "custom"].includes(pro.kind ?? "") ? pro.kind : "";
    need().pro = { enabled: pro.enabled, features, hidden, kind };
    return summary();
  },
  set_palette({ palette }: { palette: CategoryStyle[] }): ProjectSummary {
    need().palette = palette;
    return summary();
  },
};

// Ctrl+Z, like the core's app_undo: every change to lists, tables, and the
// stripboard is a step. The mock keeps a copy of those parts before each
// change; scripts, comments, pictures, and saved versions are left out.
const UNDO_SKIP = new Set(["docs", "documents", "comments", "images", "blobs", "avatars", "opened", "published", "versions", "savedVersions", "pagesLocked", "me"]);
const UNDO_WRITES = /^(set|update|remove|add|move|reorder|resolve|rename|delete|cancel|replace|accept|reject|apply|fill|keep|toggle|mark|duplicate|restore|save)_/;
const UNDO_NOT = /^(set_undo_paused|save_.*pdf|save_.*version|set_pdf_watermark|set_profile|set_mail|add_comment|update_comment|remove_comment|resolve_comment|add_picture|remove_picture|set_avatar|set_person_color)/;
type UndoPart = Record<string, unknown>;
/** Each step keeps what it changed, before and after, so undoing it leaves
 *  later changes made while paused (or by others) alone, like Yjs does. */
const undoMock = { past: [] as Array<[UndoPart, UndoPart]>, future: [] as Array<[UndoPart, UndoPart]>, paused: false };
function undoSnap(): UndoPart {
  const p = need() as unknown as UndoPart;
  return JSON.parse(JSON.stringify(Object.fromEntries(Object.entries(p).filter(([k]) => !UNDO_SKIP.has(k)))));
}
const isRecord = (v: unknown): v is UndoPart => !!v && typeof v === "object" && !Array.isArray(v);
/** Puts back `from` wherever the step changed it (from → to), key by key in record maps. */
function undoPut(from: UndoPart, to: UndoPart) {
  const p = need() as unknown as UndoPart;
  for (const k of new Set([...Object.keys(from), ...Object.keys(to)])) {
    const a = from[k], b = to[k];
    if (JSON.stringify(a) === JSON.stringify(b)) continue;
    if (isRecord(a) && isRecord(b) && isRecord(p[k])) {
      const cur = p[k] as UndoPart;
      for (const sub of new Set([...Object.keys(a), ...Object.keys(b)])) {
        if (JSON.stringify(a[sub]) === JSON.stringify(b[sub])) continue;
        if (a[sub] === undefined) delete cur[sub];
        else cur[sub] = structuredClone(a[sub]);
      }
    } else p[k] = structuredClone(a);
  }
}
function undoAnswer(done: boolean): UndoState {
  return { done, can_undo: undoMock.past.length > 0, can_redo: undoMock.future.length > 0 };
}
const mockUndo = {
  undo(): UndoState {
    const step = undoMock.past.pop();
    if (!step || !project) return undoAnswer(false);
    undoMock.future.push(step);
    undoPut(step[0], step[1]);
    return undoAnswer(true);
  },
  redo(): UndoState {
    const step = undoMock.future.pop();
    if (!step || !project) return undoAnswer(false);
    undoMock.past.push(step);
    undoPut(step[1], step[0]);
    return undoAnswer(true);
  },
  set_undo_paused({ paused }: { paused: boolean }): UndoState {
    undoMock.paused = paused;
    return undoAnswer(false);
  },
};
for (const name of Object.keys(mock) as Array<keyof typeof mock>) {
  const run = mock[name] as unknown as (a: unknown) => unknown;
  if (/^(open|create)_/.test(name)) {
    (mock as Record<string, unknown>)[name] = (a: unknown) => {
      undoMock.past = [];
      undoMock.future = [];
      return run(a);
    };
    continue;
  }
  if (!UNDO_WRITES.test(name) || UNDO_NOT.test(name)) continue;
  (mock as Record<string, unknown>)[name] = (a: unknown) => {
    if (!project || undoMock.paused) return run(a);
    const before = undoSnap();
    const out = run(a);
    const after = project ? undoSnap() : null;
    if (after && JSON.stringify(after) !== JSON.stringify(before)) {
      undoMock.past.push([before, after]);
      undoMock.future = [];
    }
    return out;
  };
}
