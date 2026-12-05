// An in-memory stand-in for the Rust core, used when the UI runs in a plain
// browser (`pnpm dev`, UI tests, screenshots). The desktop app never uses it.

import palette from "../../crates/prepro-core/src/default_palette.json";
import * as Y from "yjs";
import { fromBase64, toBase64 } from "./base64";
import * as script from "./mockScript";
import type {
  Board,
  BoardDay,
  BoardStrip,
  CategoryStyle,
  DayPatch,
  SceneStrip,
  DepartmentItem,
  DocumentKind,
  DocumentMeta,
  Element,
  ElementPatch,
  ImportResult,
  ProjectSummary,
  Scene,
} from "./types";

export const DEFAULT_PALETTE = palette as CategoryStyle[];

interface MockProject {
  title: string;
  path: string;
  palette: CategoryStyle[];
  documents: DocumentMeta[];
  elements: Element[];
  docs: Map<string, Y.Doc>;
  /** Shoot days; strips are "s:<sid>" or "b:<text>" like the core's stripboard. */
  days: Array<{ id: string; date: string; notes: string; strips: string[] }>;
}

let project: MockProject | null = null;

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
  };
}

function allStrips(): SceneStrip[] {
  const p = need();
  return p.documents
    .filter((d) => d.kind === "script")
    .flatMap((d) =>
      script.scenes(doc(d.id)).map((s) => {
        const seen = new Set<string>();
        const cast = [
          ...s.tags.filter((t) => t.category === "cast" && t.status === "accepted").map((t) => t.name),
          ...s.speaking,
        ].filter((n) => !seen.has(n.toUpperCase()) && seen.add(n.toUpperCase()));
        return { sid: s.sid, script: d.id, number: s.number, heading: s.heading, int_ext: s.int_ext, set: s.set, time: s.time, eighths: s.eighths, cast };
      }),
    );
}

function board(): Board {
  const all = allStrips();
  const scheduled = new Set<string>();
  const days: BoardDay[] = need().days.map((d) => {
    const strips: BoardStrip[] = d.strips.map((raw) => {
      if (raw.startsWith("b:")) return { kind: "banner", text: raw.slice(2) };
      const sid = raw.slice(2);
      scheduled.add(sid);
      const scene = all.find((s) => s.sid === sid);
      return scene ? { kind: "scene", scene } : { kind: "missing", sid };
    });
    const eighths = strips.reduce((n, s) => n + (s.kind === "scene" ? s.scene.eighths : 0), 0);
    return { id: d.id, date: d.date, notes: d.notes, strips, eighths };
  });
  return { days, unscheduled: all.filter((s) => !scheduled.has(s.sid)) };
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

export const mock = {
  default_palette: () => DEFAULT_PALETTE,
  create_project({ path, title }: { path: string; title: string }): ProjectSummary {
    const t = title.trim();
    if (!t) throw new Error("the project needs a title");
    project = {
      title: t,
      path,
      palette: structuredClone(DEFAULT_PALETTE),
      documents: [{ id: uuid(), kind: "catalog", title: "Catalog", created_at: new Date().toISOString() }],
      elements: [],
      docs: new Map(),
      days: [],
    };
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
    const e = { id: uuid(), category, name: cleanName(name), notes: notes.trim() };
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
    return found ?? mock.add_element({ category, name, notes: "" });
  },
  import_script({ source, fileName }: { source: string; fileName: string }): ImportResult {
    const p = need();
    const fromFile = script.looksLikeFdx(source) ? script.parseFdx(source).title : /^Title:\s*(.+)$/im.exec(source)?.[1]?.trim();
    const title = fromFile || fileName.replace(/\.[^.]+$/, "") || "Script";
    const document = mock.add_document({ kind: "script", title });
    const doc = new Y.Doc();
    script.writeScript(doc, source);
    const suggestions = script.suggest(doc, p.elements);
    p.docs.set(document.id, doc);
    return { document, scenes: script.scenes(doc).length, suggestions };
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
  list_scenes({ id }: { id: string }): Scene[] {
    return script.scenes(doc(id));
  },
  department({ category }: { category: string }): DepartmentItem[] {
    const p = need();
    return script.department([...p.docs.values()], p.elements, category);
  },
  // Saving files needs the desktop app; the browser prints instead (see savePdf).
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
    if (patch.notes != null) d.notes = patch.notes.trim();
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
  remove_banner({ day: dayId, index }: { day: string; index: number }): Board {
    const d = day(dayId);
    if (!d.strips[index]?.startsWith("b:")) throw new Error("there is no banner there");
    d.strips.splice(index, 1);
    return board();
  },
  export_schedule_pdf(): void {
    throw new Error("saving a PDF needs the desktop app");
  },
  set_palette({ palette }: { palette: CategoryStyle[] }): ProjectSummary {
    need().palette = palette;
    return summary();
  },
};
