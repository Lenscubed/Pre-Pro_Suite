// The one place the UI talks to the Rust core. In a plain browser it falls
// back to the in-memory mock so the UI can be developed and tested anywhere.

import { invoke, isTauri } from "@tauri-apps/api/core";
import { mock } from "./mock";
import type {
  CategoryStyle,
  DepartmentItem,
  DocumentKind,
  DocumentMeta,
  Element,
  ElementPatch,
  ImportResult,
  ProjectSummary,
  Scene,
} from "./types";

export const inDesktopApp = isTauri();

async function call<T>(cmd: keyof typeof mock, args: Record<string, unknown> = {}): Promise<T> {
  if (inDesktopApp) return invoke<T>(cmd, args);
  // Mirror the desktop app: errors arrive as rejected promises with a message.
  try {
    return (mock[cmd] as (a: unknown) => T)(args);
  } catch (e) {
    throw e instanceof Error ? e.message : String(e);
  }
}

export const api = {
  defaultPalette: () => call<CategoryStyle[]>("default_palette"),
  createProject: (path: string, title: string) => call<ProjectSummary>("create_project", { path, title }),
  openProject: (path: string) => call<ProjectSummary>("open_project", { path }),
  closeProject: () => call<void>("close_project"),
  summary: () => call<ProjectSummary>("project_summary"),
  listElements: () => call<Element[]>("list_elements"),
  searchElements: (text: string) => call<Element[]>("search_elements", { text }),
  addElement: (category: string, name: string, notes = "") =>
    call<Element>("add_element", { category, name, notes }),
  updateElement: (id: string, patch: ElementPatch) => call<Element>("update_element", { id, patch }),
  removeElement: (id: string) => call<void>("remove_element", { id }),
  addDocument: (kind: DocumentKind, title: string) => call<DocumentMeta>("add_document", { kind, title }),
  setPalette: (palette: CategoryStyle[]) => call<ProjectSummary>("set_palette", { palette }),
  resolveElement: (category: string, name: string) => call<Element>("resolve_element", { category, name }),
  importFountain: (source: string, fileName: string) => call<ImportResult>("import_fountain", { source, fileName }),
  docState: (id: string) => call<string>("doc_state", { id }),
  applyUpdate: (id: string, update: string) => call<void>("apply_update", { id, update }),
  suggestTags: (id: string) => call<{ update: string; count: number }>("suggest_tags", { id }),
  scenes: (id: string) => call<Scene[]>("list_scenes", { id }),
  department: (category: string) => call<DepartmentItem[]>("department", { category }),
};

/** Turns any thrown value into a sentence for the UI. */
export function errorText(e: unknown): string {
  const s = e instanceof Error ? e.message : String(e);
  return s.charAt(0).toUpperCase() + s.slice(1);
}
