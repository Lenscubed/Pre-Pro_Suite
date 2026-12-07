// ProseMirror plugins and commands for the screenplay editor.

import { baseKeymap, setBlockType, splitBlockAs } from "prosemirror-commands";
import { keymap } from "prosemirror-keymap";
import type { Node as PMNode } from "prosemirror-model";
import { Plugin, PluginKey, type Command, type EditorState, type Transaction } from "prosemirror-state";
import { Decoration, DecorationSet } from "prosemirror-view";
import { redo, undo, ySyncPluginKey } from "y-prosemirror";
import { NEXT_BLOCK, TAB_CYCLE, insertSceneNumber, schema, type BlockType } from "./screenplay";

/** A tag in the editor with its document range. */
export interface TagHit {
  from: number;
  to: number;
  category: string;
  name: string;
  element: string | null;
  status: "suggested" | "accepted";
  /** Set once the tagging model double-checked a word-list suggestion. */
  check: "kept" | "moved" | "dropped" | null;
  text: string;
}

/** Every tag in document order, joining adjacent pieces of the same tag. */
export function tagsIn(doc: PMNode): TagHit[] {
  const out: TagHit[] = [];
  doc.descendants((node, pos) => {
    if (!node.isText) return;
    const mark = node.marks.find((m) => m.type === schema.marks.tag);
    if (!mark) return;
    const last = out.at(-1);
    const a = mark.attrs;
    if (last && last.to === pos && last.category === a.category && last.name === a.name && last.status === a.status && last.check === a.check) {
      last.to = pos + node.nodeSize;
      last.text += node.text ?? "";
    } else {
      out.push({ from: pos, to: pos + node.nodeSize, category: a.category, name: a.name, element: a.element, status: a.status, check: a.check ?? null, text: node.text ?? "" });
    }
  });
  return out;
}

export function currentBlockType(state: EditorState): BlockType {
  return state.selection.$from.parent.type.name as BlockType;
}

const enter: Command = splitBlockAs((node, atEnd) =>
  atEnd ? { type: schema.nodes[NEXT_BLOCK[node.type.name as BlockType] ?? "action"] } : null,
);

/** An empty non-action paragraph turns into action on Enter, like screenwriting apps. */
const emptyToAction: Command = (state, dispatch) => {
  const { $from, empty } = state.selection;
  const node = $from.parent;
  if (!empty || node.content.size > 0 || node.type === schema.nodes.action) return false;
  return setBlockType(schema.nodes.action)(state, dispatch);
};

function cycle(reverse: boolean): Command {
  return (state, dispatch) => {
    const type = currentBlockType(state);
    let next: BlockType = TAB_CYCLE[type];
    if (reverse) {
      next = (Object.keys(TAB_CYCLE) as BlockType[]).find((k) => TAB_CYCLE[k] === type) ?? "action";
    }
    return setBlockType(schema.nodes[next])(state, dispatch);
  };
}

const lineBreak: Command = (state, dispatch) => {
  dispatch?.(state.tr.insertText("\n").scrollIntoView());
  return true;
};

export function screenplayKeymap(): Plugin[] {
  return [
    keymap({
      Enter: (s, d) => emptyToAction(s, d) || enter(s, d),
      "Shift-Enter": lineBreak,
      Tab: cycle(false),
      "Shift-Tab": cycle(true),
      "Mod-z": undo,
      "Mod-y": redo,
      "Mod-Shift-z": redo,
    }),
    keymap(baseKeymap),
  ];
}

/**
 * Gives new scene headings a stable id and a scene number that doesn't
 * renumber existing scenes (a scene added between 12 and 13 is 12A).
 */
export function sceneNumbers(): Plugin {
  return new Plugin({
    appendTransaction(trs, _old, state) {
      if (!trs.some((t) => t.docChanged)) return null;
      const heads: Array<{ pos: number; node: PMNode }> = [];
      state.doc.forEach((node, pos) => {
        if (node.type === schema.nodes.scene_heading) heads.push({ pos, node });
      });
      const sids = new Set<string>();
      const used = new Set(heads.map((h) => h.node.attrs.number).filter(Boolean) as string[]);
      let tr = null;
      for (let i = 0; i < heads.length; i++) {
        const { pos, node } = heads[i];
        const dupSid = node.attrs.sid && sids.has(node.attrs.sid);
        if (node.attrs.sid && !dupSid && node.attrs.number) {
          sids.add(node.attrs.sid);
          continue;
        }
        const prev = i > 0 ? (tr?.doc.nodeAt(heads[i - 1].pos)?.attrs.number ?? heads[i - 1].node.attrs.number) : null;
        const next = heads.slice(i + 1).find((h) => h.node.attrs.sid && !sids.has(h.node.attrs.sid))?.node.attrs.number ?? null;
        const number = dupSid || !node.attrs.number ? insertSceneNumber(prev, next, used) : node.attrs.number;
        used.add(number);
        const sid = crypto.randomUUID();
        sids.add(sid);
        tr = (tr ?? state.tr).setNodeMarkup(pos, undefined, { ...node.attrs, sid, number });
      }
      return tr;
    },
  });
}

export const focusKey = new PluginKey<{ from: number; to: number } | null>("tag-focus");


/** Outlines the tag being reviewed. */
type Range = { from: number; to: number } | null;

export function tagFocus(): Plugin {
  return new Plugin<Range>({
    key: focusKey,
    state: {
      init: (): Range => null,
      apply(tr, value: Range): Range {
        const meta = tr.getMeta(focusKey);
        if (meta !== undefined) return meta;
        if (!value) return null;
        return { from: tr.mapping.map(value.from), to: tr.mapping.map(value.to) };
      },
    },
    props: {
      decorations(state) {
        const f = focusKey.getState(state);
        if (!f || f.from >= f.to) return null;
        return DecorationSet.create(state.doc, [Decoration.inline(f.from, f.to, { class: "tag-focus" })]);
      },
    },
  });
}

export const popKey = new PluginKey<Range[]>("tag-pop");

/**
 * A short "pop" on words just accepted, so the reviewer sees each yes land.
 * Dispatch `tr.setMeta(popKey, ranges)` to start it and `[]` to clear it.
 */
export function tagPop(): Plugin {
  return new Plugin<Range[]>({
    key: popKey,
    state: {
      init: (): Range[] => [],
      apply(tr, value: Range[]): Range[] {
        const meta = tr.getMeta(popKey);
        if (meta !== undefined) return meta;
        return value.flatMap((r) => (r ? [{ from: tr.mapping.map(r.from), to: tr.mapping.map(r.to) }] : []));
      },
    },
    props: {
      decorations(state) {
        const rs = (popKey.getState(state) ?? []).filter((r): r is NonNullable<Range> => !!r && r.from < r.to);
        if (!rs.length) return null;
        return DecorationSet.create(state.doc, rs.map((r) => Decoration.inline(r.from, r.to, { class: "tag-pop" })));
      },
    },
  });
}

export const revisionKey = new PluginKey("revisions");

/**
 * Script revisions: while a revision is in progress, a paragraph whose
 * words someone changes gets that revision's id (its `rev` attribute), and
 * every revised paragraph shows a star in the margin in its revision color.
 * Changes merged in from other computers keep the marks they came with.
 */
export function revisionMarks(opts: {
  current: () => string | null;
  colors: () => Map<string, { name: string; color: string }>;
}): Plugin {
  return new Plugin({
    key: revisionKey,
    appendTransaction(trs, _old, state) {
      const rev = opts.current();
      if (!rev) return null;
      // Changed ranges in the final document, from typing and pasting only:
      // tag marks, scene numbers and remote changes don't count.
      const ranges: Array<[number, number]> = [];
      trs.forEach((tr, ti) => {
        if (!tr.docChanged || tr.getMeta(revisionKey) || tr.getMeta(ySyncPluginKey)?.isChangeOrigin) return;
        tr.steps.forEach((step, si) => {
          if (step.toJSON().stepType !== "replace") return;
          step.getMap().forEach((_a, _b, from, to) => {
            let f = from;
            let t = to;
            for (let j = si + 1; j < tr.steps.length; j++) {
              const m = tr.steps[j].getMap();
              f = m.map(f, -1);
              t = m.map(t, 1);
            }
            for (let k = ti + 1; k < trs.length; k++) {
              f = trs[k].mapping.map(f, -1);
              t = trs[k].mapping.map(t, 1);
            }
            ranges.push([f, t]);
          });
        });
      });
      if (!ranges.length) return null;
      let tr: Transaction | null = null;
      state.doc.forEach((node, pos) => {
        const end = pos + node.nodeSize;
        if (node.attrs.rev === rev || !node.textContent.trim()) return;
        if (ranges.some(([f, t]) => f <= end && t >= pos)) {
          tr = (tr ?? state.tr).setNodeMarkup(pos, undefined, { ...node.attrs, rev });
        }
      });
      return tr ? (tr as Transaction).setMeta(revisionKey, true) : null;
    },
    props: {
      decorations(state) {
        const colors = opts.colors();
        if (!colors.size) return null;
        const decos: Decoration[] = [];
        state.doc.forEach((node, pos) => {
          const r = node.attrs.rev ? colors.get(node.attrs.rev) : undefined;
          if (r) decos.push(Decoration.node(pos, pos + node.nodeSize, { class: "revised", style: `--rev: ${r.color}`, title: `Changed in the ${r.name} revision` }));
        });
        return DecorationSet.create(state.doc, decos);
      },
    },
  });
}
