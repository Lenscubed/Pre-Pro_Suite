// Shapes returned by the Rust core (see crates/prepro-core). Keep in sync.

export type Marking = "highlight" | "circle" | "asterisk" | "box" | "underline";

export interface CategoryStyle {
  id: string;
  label: string;
  color: string;
  marking: Marking;
}

export type DocumentKind =
  | "catalog"
  | "script"
  | "stripboard"
  | "shot_list"
  | "storyboard"
  | "equipment_list"
  | "call_sheet";

export interface DocumentMeta {
  id: string;
  kind: DocumentKind;
  title: string;
  created_at: string;
}

export interface CategoryCount {
  category: CategoryStyle;
  count: number;
}

export interface ProjectSummary {
  title: string;
  path: string;
  documents: DocumentMeta[];
  categories: CategoryCount[];
  element_total: number;
}

export interface Element {
  id: string;
  category: string;
  name: string;
  notes: string;
}

export interface ElementPatch {
  category?: string;
  name?: string;
  notes?: string;
}

export type TagStatus = "suggested" | "accepted";

export interface SceneTag {
  category: string;
  name: string;
  element: string | null;
  status: TagStatus;
}

export interface Scene {
  sid: string;
  number: string;
  heading: string;
  int_ext: string | null;
  set: string;
  time: string | null;
  eighths: number;
  tags: SceneTag[];
  speaking: string[];
}

export interface ImportResult {
  document: DocumentMeta;
  scenes: number;
  suggestions: number;
}

export interface DepartmentItem {
  element: Element;
  scenes: string[];
  eighths: number;
}

/** Paper size for PDFs (prepro_pdf::Paper). */
export type Paper = "us-letter" | "a4";
