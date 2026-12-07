// The screenplay editor's document schema. Node and mark names must match
// the Rust side (crates/prepro-core/src/script.rs): both read and write the
// same Yjs document through y-prosemirror.

import { Schema, type NodeSpec } from "prosemirror-model";

export const BLOCKS = [
  "scene_heading",
  "action",
  "character",
  "parenthetical",
  "dialogue",
  "transition",
  "centered",
] as const;
export type BlockType = (typeof BLOCKS)[number];

/** Plain-English names, shown in the editor's element picker. */
export const BLOCK_LABELS: Record<BlockType, string> = {
  scene_heading: "Scene heading",
  action: "Action",
  character: "Character",
  parenthetical: "Parenthetical",
  dialogue: "Dialogue",
  transition: "Transition",
  centered: "Centered",
};

/** What Enter starts after each kind of paragraph, like screenwriting apps. */
export const NEXT_BLOCK: Record<BlockType, BlockType> = {
  scene_heading: "action",
  action: "action",
  character: "dialogue",
  parenthetical: "dialogue",
  dialogue: "character",
  transition: "scene_heading",
  centered: "action",
};

/** What Tab turns a paragraph into. */
export const TAB_CYCLE: Record<BlockType, BlockType> = {
  action: "character",
  character: "parenthetical",
  parenthetical: "dialogue",
  dialogue: "transition",
  transition: "scene_heading",
  scene_heading: "centered",
  centered: "action",
};

function block(name: BlockType, extra: Partial<NodeSpec> = {}): NodeSpec {
  return {
    // rev: the script revision that last changed this paragraph's words.
    attrs: { rev: { default: null } },
    group: "block",
    content: "text*",
    marks: "tag",
    whitespace: "pre",
    parseDOM: [{ tag: `p.sp-${name}` }],
    toDOM: () => ["p", { class: `sp sp-${name}` }, 0],
    ...extra,
  };
}

export const schema = new Schema({
  nodes: {
    doc: { content: "block+" },
    text: { group: "inline" },
    scene_heading: block("scene_heading", {
      attrs: { sid: { default: null }, number: { default: null }, rev: { default: null } },
      toDOM: (node) => ["p", { class: "sp sp-scene_heading", "data-number": node.attrs.number ?? "" }, 0],
    }),
    action: block("action"),
    character: block("character"),
    parenthetical: block("parenthetical"),
    dialogue: block("dialogue"),
    transition: block("transition"),
    centered: block("centered"),
  },
  marks: {
    tag: {
      attrs: {
        category: {},
        name: { default: "" },
        element: { default: null },
        status: { default: "suggested" },
        /** What the tagging model said when it double-checked a word-list suggestion. */
        check: { default: null },
      },
      inclusive: false,
      parseDOM: [
        {
          tag: "span.tag",
          getAttrs: (dom) => {
            const el = dom as HTMLElement;
            return {
              category: el.dataset.category,
              name: el.dataset.name ?? "",
              element: el.dataset.element || null,
              status: el.dataset.status ?? "suggested",
              check: el.dataset.check || null,
            };
          },
        },
      ],
      toDOM: (mark) => [
        "span",
        {
          class: `tag tag-${mark.attrs.status}${mark.attrs.status === "suggested" && mark.attrs.check === "dropped" ? " tag-dropped" : ""}`,
          "data-category": mark.attrs.category,
          "data-name": mark.attrs.name,
          "data-element": mark.attrs.element ?? "",
          "data-status": mark.attrs.status,
          "data-check": mark.attrs.check ?? "",
        },
        0,
      ],
    },
  },
});

/**
 * The next free scene number after `prev` for a new scene inserted before
 * `next`, keeping existing numbers locked: between 12 and 13 comes 12A.
 */
export function insertSceneNumber(prev: string | null, next: string | null, used: Set<string>): string {
  if (prev === null) {
    if (next === null) return "1";
    // Before the first scene: A1, B1, ...
    for (const letter of "ABCDEFGHIJKLMNOPQRSTUVWXYZ") {
      const n = `${letter}${next}`;
      if (!used.has(n)) return n;
    }
    return `${next}-0`;
  }
  const asInt = Number(prev);
  if (next === null && Number.isInteger(asInt)) {
    let n = asInt + 1;
    while (used.has(String(n))) n++;
    return String(n);
  }
  for (const letter of "ABCDEFGHIJKLMNOPQRSTUVWXYZ") {
    const n = `${prev}${letter}`;
    if (!used.has(n)) return n;
  }
  return `${prev}-${used.size}`;
}
