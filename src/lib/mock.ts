// An in-memory stand-in for the Rust core, used when the UI runs in a plain
// browser (`pnpm dev`, UI tests, screenshots). The desktop app never uses it.

import palette from "../../crates/prepro-core/src/default_palette.json";
import type { CategoryStyle, DocumentKind, DocumentMeta, Element, ElementPatch, ProjectSummary } from "./types";

export const DEFAULT_PALETTE = palette as CategoryStyle[];

interface MockProject {
  title: string;
  path: string;
  palette: CategoryStyle[];
  documents: DocumentMeta[];
  elements: Element[];
}

let project: MockProject | null = null;

function need(): MockProject {
  if (!project) throw new Error("no project is open");
  return project;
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
  set_palette({ palette }: { palette: CategoryStyle[] }): ProjectSummary {
    need().palette = palette;
    return summary();
  },
};
