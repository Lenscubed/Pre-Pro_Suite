// A rough in-browser stand-in for the Rust script code, so the editor can be
// developed and screenshotted without the desktop app. The real parser and
// suggester live in crates/prepro-core; this one only handles the basics.

import * as Y from "yjs";
import { matchKey } from "./matchKey";
import type { DraftChanges, DepartmentItem, Element, Revision, Scene, SceneTag, TextHit } from "./types";

const HEADING = /^(INT|EXT|EST|INT\.\/EXT|I\/E)[. ]/i;

export function parseFountain(src: string): Array<{ kind: string; text: string }> {
  const out: Array<{ kind: string; text: string }> = [];
  const lines = src.replace(/\r\n?/g, "\n").split("\n");
  let i = 0;
  // Skip a title page.
  if (/^\w[\w ]*:/.test(lines[0] ?? "")) while (i < lines.length && lines[i].trim()) i++;
  while (i < lines.length) {
    const line = lines[i].trim();
    const next = (lines[i + 1] ?? "").trim();
    if (!line) { i++; continue; }
    if (HEADING.test(line) || (line.startsWith(".") && !line.startsWith(".."))) {
      out.push({ kind: "scene_heading", text: line.replace(/^\./, "").replace(/\s*#.*#$/, "") });
      i++;
    } else if (line === line.toUpperCase() && /[A-Z]/.test(line) && line.endsWith("TO:")) {
      out.push({ kind: "transition", text: line });
      i++;
    } else if (line === line.toUpperCase() && /[A-Z]/.test(line) && next) {
      out.push({ kind: "character", text: line });
      i++;
      while (i < lines.length && lines[i].trim()) {
        const l = lines[i].trim();
        out.push({ kind: l.startsWith("(") ? "parenthetical" : "dialogue", text: l });
        i++;
      }
    } else {
      const para: string[] = [];
      while (i < lines.length && lines[i].trim()) para.push(lines[i++].trimEnd());
      out.push({ kind: "action", text: para.join("\n") });
    }
  }
  return out;
}

type XmlEl = globalThis.Element;

/** A few entries of crates/prepro-core/src/lexicon.tsv, for the browser mock. */
const MOCK_LEXICON: Record<string, string> = Object.fromEntries(
  [
    ["props", "revolver gun pistol knife mug cup bottle phone key laptop cigarette sandwich briefcase watch photograph letter suitcase bag wallet"],
    ["wardrobe", "coat raincoat jacket hat boot dress shirt suit scarf necklace"],
    ["vehicles_animals", "dog cat horse bird taxi sedan car truck van bicycle motorcycle"],
    ["special_effects", "rain snow fog smoke fire"],
    ["makeup_hair", "blood scar bruise wound wig"],
    ["extras_atmosphere", "crowd"],
  ].flatMap(([c, words]) => words.split(" ").map((w) => [w, c])),
);

const FDX_KINDS: Record<string, string> = {
  "scene heading": "scene_heading",
  character: "character",
  parenthetical: "parenthetical",
  dialogue: "dialogue",
  lyrics: "dialogue",
  transition: "transition",
  "new act": "centered",
  "end of act": "centered",
};

export function looksLikeFdx(src: string): boolean {
  const head = src.replace(/^\uFEFF/, "").slice(0, 512);
  return head.trimStart().startsWith("<?xml") || head.includes("<FinalDraft");
}

/** Final Draft (.fdx): one <Paragraph Type="…"> per paragraph, like crates/prepro-core/src/fdx.rs. */
export function parseFdx(src: string): { title: string | null; blocks: Array<{ kind: string; text: string }> } {
  const xml = new DOMParser().parseFromString(src.replace(/^\uFEFF/, ""), "application/xml");
  const root = xml.documentElement;
  if (root.nodeName !== "FinalDraft" || xml.querySelector("parsererror")) throw new Error("that file isn't a Final Draft (.fdx) script");
  const text = (p: XmlEl) => [...p.children].filter((c) => c.nodeName === "Text").map((t) => t.textContent ?? "").join("").trim();
  const out: Array<{ kind: string; text: string }> = [];
  const walk = (node: XmlEl) => {
    for (const p of [...node.children].filter((c) => c.nodeName === "Paragraph")) {
      const dual = [...p.children].find((c) => c.nodeName === "DualDialogue");
      if (dual) { walk(dual); continue; }
      const type = (p.getAttribute("Type") ?? "Action").toLowerCase();
      const t = text(p);
      if (!t || type === "cast list") continue;
      const kind = FDX_KINDS[type] ?? "action";
      out.push({ kind, text: ["scene_heading", "character", "transition"].includes(kind) ? t.toUpperCase() : t });
    }
  };
  const content = [...root.children].find((c) => c.nodeName === "Content");
  if (content) walk(content);
  const tp = [...root.children].find((c) => c.nodeName === "TitlePage")?.querySelector("Content");
  const title = tp ? [...tp.children].map(text).find((t) => t) ?? null : null;
  return { title, blocks: out };
}

export function writeScript(doc: Y.Doc, src: string) {
  const frag = doc.getXmlFragment("script");
  let n = 0;
  const parsed = looksLikeFdx(src) ? parseFdx(src).blocks : parseFountain(src);
  doc.transact(() => {
    for (const b of parsed) {
      const el = new Y.XmlElement(b.kind);
      if (b.kind === "scene_heading") {
        el.setAttribute("sid", crypto.randomUUID());
        el.setAttribute("number", String(++n));
      }
      el.insert(0, [new Y.XmlText(b.text)]);
      frag.push([el]);
    }
  });
}

/** A new draft over an old one, like script::replace_draft in the core. */
export function replaceDraft(doc: Y.Doc, src: string, rev: string | null): DraftChanges {
  const frag = doc.getXmlFragment("script");
  const old = blocks(doc).map((b) => ({
    kind: b.kind,
    text: b.text ? plain(b.text) : "",
    delta: (b.text?.toDelta() ?? []) as Array<{ insert: string; attributes?: Record<string, unknown> }>,
    sid: b.el.getAttribute("sid") as string | undefined,
    number: b.el.getAttribute("number") as string | undefined,
    rev: b.el.getAttribute("rev") as string | undefined,
  }));
  const parsed = looksLikeFdx(src) ? parseFdx(src).blocks : parseFountain(src);
  const squash = (t: string) => t.split(/\s+/).filter(Boolean).join(" ").toUpperCase();
  const taken = old.map(() => false);
  let cursor = 0;
  const matches = parsed.map((e) => {
    const fits = (b: (typeof old)[number]) =>
      b.kind === e.kind && (e.kind === "scene_heading" ? squash(b.text) === squash(e.text) : b.text === e.text);
    const order = [...old.keys()].slice(cursor).concat([...old.keys()].slice(0, cursor));
    const j = order.find((k) => !taken[k] && fits(old[k]));
    if (j === undefined) return null;
    taken[j] = true;
    cursor = j + 1;
    return j;
  });
  const out: DraftChanges = { changed: 0, kept_tags: 0, new_scenes: 0, removed_scenes: old.filter((b, j) => b.kind === "scene_heading" && !taken[j]).length };
  const used = new Set(old.map((b) => b.number).filter((n): n is string => !!n));
  let next = 1;
  let prev: string | null = null;
  doc.transact(() => {
    frag.delete(0, frag.length);
    parsed.forEach((e, i) => {
      const before = matches[i] === null ? null : old[matches[i]!];
      const el = new Y.XmlElement(e.kind);
      if (e.kind === "scene_heading") {
        let number = before?.number;
        if (!before) {
          out.new_scenes++;
          number = prev ? [..."ABCDEFGHIJKLMNOPQRSTUVWXYZ"].map((c) => prev + c).find((n) => !used.has(n)) : undefined;
          if (!number) {
            while (used.has(String(next))) next++;
            number = String(next);
          }
          used.add(number);
        }
        el.setAttribute("sid", before?.sid ?? crypto.randomUUID());
        el.setAttribute("number", number ?? "");
        prev = number ?? null;
      }
      const same = !!before && before.text === e.text;
      if (same && before?.rev) el.setAttribute("rev", before.rev);
      if (!same && e.text.trim()) {
        out.changed++;
        if (rev) el.setAttribute("rev", rev);
      }
      const t = new Y.XmlText();
      if (same) {
        for (const d of before!.delta) {
          t.insert(t.length, d.insert, d.attributes ?? {});
          if (d.attributes?.tag) out.kept_tags++;
        }
      } else t.insert(0, e.text);
      el.insert(0, [t]);
      frag.push([el]);
    });
  });
  return out;
}

function blocks(doc: Y.Doc) {
  return doc
    .getXmlFragment("script")
    .toArray()
    .filter((n): n is Y.XmlElement => n instanceof Y.XmlElement)
    .map((el) => {
      const text = el.toArray().find((c): c is Y.XmlText => c instanceof Y.XmlText);
      return { el, text, kind: el.nodeName };
    });
}

/** Mirrors Workspace::rename_tags: an element's tags take its new tag name; the words stay. */
export function renameTags(doc: Y.Doc, element: string, name: string) {
  doc.transact(() => {
    for (const b of blocks(doc)) {
      if (!b.text) continue;
      let at = 0;
      for (const d of b.text.toDelta() as Array<{ insert?: unknown; attributes?: { tag?: SceneTag } }>) {
        const len = typeof d.insert === "string" ? d.insert.length : 1;
        const t = d.attributes?.tag;
        if (t && t.element === element && t.name !== name) b.text.format(at, len, { tag: { ...t, name } });
        at += len;
      }
    }
  });
}

export function suggest(doc: Y.Doc, catalog: Element[]): number {
  let count = 0;
  const rejected = doc.getMap("rejected");
  const cast = new Set(blocks(doc).filter((b) => b.kind === "character").map((b) => plain(b.text).split("(")[0].trim()));
  doc.transact(() => {
    for (const b of blocks(doc)) {
      if (!b.text) continue;
      const delta = b.text.toDelta() as Array<{ insert: string; attributes?: Record<string, unknown> }>;
      const tagged: Array<[number, number]> = [];
      let pos = 0;
      for (const d of delta) {
        if (d.attributes?.tag) tagged.push([pos, pos + d.insert.length]);
        pos += d.insert.length;
      }
      const text = plain(b.text);
      const add = (start: number, len: number, category: string, name: string) => {
        if (tagged.some(([s, e]) => start < e && s < start + len)) return;
        if (rejected.has(`${category}|${name.toLowerCase()}`)) return;
        const element = catalog.find((e) => e.category === category && e.name.toLowerCase() === name.toLowerCase())?.id ?? null;
        b.text!.format(start, len, { tag: { category, name, element, status: "suggested" } });
        tagged.push([start, start + len]);
        count++;
      };
      if (b.kind === "character") {
        const name = text.split("(")[0].trim();
        add(text.indexOf(name), name.length, "cast", name);
      } else if (b.kind === "action") {
        // A whole line in capitals is a shot, skipped like the core does.
        const shot = !text.includes("\n") && /[A-Z]/.test(text) && text === text.toUpperCase();
        for (const m of shot ? [] : text.matchAll(/\b[A-Z][A-Z'’-]+(?: [A-Z][A-Z'’-]+)*\b/g)) {
          const word = m[0].replace(/['’]S$/, "");
          if (word.length < 2) continue;
          add(m.index!, word.length, cast.has(word) ? "cast" : "props", word);
        }
        // Lowercase mentions after a determiner ("the old revolver"). The core
        // uses a WordNet word list; this uses a handful of its entries.
        const words = [...text.matchAll(/[A-Za-z'’-]+/g)];
        words.forEach((d, i) => {
          if (!/^(a|an|the|his|her|their|my|your|its|two|some)$/i.test(d[0]) && !/['’]s$/i.test(d[0])) return;
          for (let j = i + 1; j <= i + 4 && j < words.length; j++) {
            const w = words[j][0];
            const gap = text.slice(words[j - 1].index! + words[j - 1][0].length, words[j].index!);
            if (gap !== " " || /[A-Z]/.test(w) || /^(of|with|and|in|on|at|to|into|from)$/.test(w)) break;
            const category = MOCK_LEXICON[w.toLowerCase().replace(/s$/, "")];
            if (!category) continue;
            const start = words[i + 1].index!;
            add(start, words[j].index! + w.length - start, category, text.slice(start, words[j].index! + w.length));
            break;
          }
        });
      }
    }
  });
  return count;
}

/** Marks every whole-word `word` in action and cue lines as an accepted tag. */
export function acceptWords(doc: Y.Doc, words: Array<[string, string]>, resolve: (category: string, name: string) => string) {
  doc.transact(() => {
    for (const b of blocks(doc)) {
      if (!b.text || (b.kind !== "action" && b.kind !== "character")) continue;
      const text = plain(b.text);
      // Earlier (longer) words win: "MACBETH" inside "LADY MACBETH" isn't tagged again.
      const taken: Array<[number, number]> = [];
      for (const [word, category] of words) {
        const esc = word.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
        for (const m of text.matchAll(new RegExp(`(?<![\\p{L}\\p{N}])${esc}(?![\\p{L}\\p{N}])`, "gu"))) {
          const at = m.index!;
          if (taken.some(([s, e]) => at < e && s < at + word.length)) continue;
          taken.push([at, at + word.length]);
          b.text!.format(m.index!, word.length, { tag: { category, name: word, element: resolve(category, word), status: "accepted" } });
        }
      }
    }
  });
}

/** The text without formatting (XmlText.toString() includes tag markup). */
function plain(t: Y.XmlText | null | undefined): string {
  if (!t) return "";
  return (t.toDelta() as Array<{ insert?: unknown }>).map((d) => (typeof d.insert === "string" ? d.insert : "")).join("");
}

/** Mirrors core script::search: lines holding every word, with a short snippet. */
export function search(doc: Y.Doc, query: string, limit = 20): TextHit[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  const out: TextHit[] = [];
  let scene = -1;
  let sid = "";
  for (const b of blocks(doc)) {
    const text = plain(b.text);
    if (b.kind === "scene_heading") {
      scene += 1;
      sid = String(b.el.getAttribute("sid") ?? "");
      continue;
    }
    if (b.kind === "character") continue;
    const low = text.toLowerCase();
    if (!words.every((w) => low.includes(w))) continue;
    const chars = [...text];
    const tidy = (c: string[]) => c.join("").split(/\s+/).filter(Boolean).join(" ");
    let snip = tidy(chars);
    if (chars.length > 90) {
      const at = Math.min(chars.length, [...low.slice(0, Math.max(0, low.indexOf(words[0])))].length);
      const start = Math.max(0, at - 30);
      const end = Math.min(chars.length, start + 90);
      snip = (start > 0 ? "…" : "") + tidy(chars.slice(start, end)) + (end < chars.length ? "…" : "");
    }
    out.push({ sid, scene: Math.max(0, scene), text: snip });
    if (out.length >= limit) break;
  }
  return out;
}

export { matchKey };

/** Printed lines a block takes on a standard page (mirrors core printed_lines). */
function printedLines(kind: string, text: string): number {
  const width = kind === "dialogue" ? 35 : kind === "parenthetical" ? 25 : 60;
  const body = text.split("\n").reduce((n, l) => n + Math.max(1, Math.ceil([...l].length / width)), 0);
  return body + (kind === "dialogue" || kind === "parenthetical" ? 0 : 1);
}

export function scenes(doc: Y.Doc): Scene[] {
  const out: Scene[] = [];
  let lines = 0;
  const finish = () => {
    const last = out.at(-1);
    if (last) last.eighths = Math.max(1, Math.round((lines * 8) / 54));
  };
  for (const b of blocks(doc)) {
    const text = plain(b.text);
    if (b.kind === "scene_heading") {
      finish();
      lines = 0;
      const m = /^(INT\.\/EXT\.|INT\.|EXT\.|EST\.|I\/E)?\s*(.*?)(?: - (.*))?$/i.exec(text)!;
      out.push({
        sid: String(b.el.getAttribute("sid") ?? ""),
        number: String(b.el.getAttribute("number") ?? ""),
        heading: text,
        int_ext: m[1] ?? null,
        set: m[2] ?? text,
        time: m[3] ?? null,
        eighths: 1,
        tags: [],
        speaking: [],
        revised: [],
        synopsis: "",
      });
    }
    const scene = out.at(-1);
    if (!scene) continue;
    lines += printedLines(b.kind, text);
    const rev = b.el.getAttribute("rev");
    if (rev && !scene.revised.includes(String(rev))) scene.revised.push(String(rev));
    if (b.kind === "scene_heading") continue;
    if (b.kind === "character") {
      const n = text.split("(")[0].trim();
      if (n && !scene.speaking.includes(n)) scene.speaking.push(n);
    }
    for (const d of (b.text?.toDelta() ?? []) as Array<{ insert?: unknown; attributes?: { tag?: SceneTag } }>) {
      const t = d.attributes?.tag;
      if (!t) continue;
      const word = typeof d.insert === "string" ? d.insert.trim() : "";
      const dup = scene.tags.find((x) => x.category === t.category && (x.element && t.element ? x.element === t.element : x.name.toLowerCase() === t.name.toLowerCase()));
      if (!dup) scene.tags.push({ category: t.category, name: t.name, element: t.element, status: t.status, words: word ? [word] : [] });
      else {
        const words = dup.words ?? [];
        if (word && !words.some((w) => w.toLowerCase() === word.toLowerCase())) words.push(word);
        if (t.status === "accepted" && dup.status !== "accepted") Object.assign(dup, { name: t.name, element: t.element, status: t.status });
        dup.words = words;
      }
    }
  }
  finish();
  nameSpeakers(out);
  return out;
}

/** Mirrors script::cast_names: accepted cast tag names by script words and name. */
export function castNames(scenes: Scene[]): Map<string, string> {
  const names = new Map<string, string>();
  for (const t of scenes.flatMap((s) => s.tags))
    if (t.category === "cast" && t.status === "accepted")
      for (const w of [...(t.words ?? []), t.name]) {
        const k = matchKey(w);
        if (k && !names.has(k)) names.set(k, t.name);
      }
  return names;
}

function nameSpeakers(scenes: Scene[]) {
  const names = castNames(scenes);
  for (const s of scenes) {
    const seen = new Set<string>();
    s.speaking = s.speaking.map((n) => names.get(matchKey(n)) ?? n).filter((n) => !seen.has(n.toLowerCase()) && !!seen.add(n.toLowerCase()));
  }
}

export function department(docs: Y.Doc[], elements: Element[], category: string): DepartmentItem[] {
  // Like Workspace::department: things done in post leave on-set lists and
  // gather on the visual effects list. Cast is never done in post.
  return elements
    .filter((e) => (category === "visual_effects" ? e.category === category || e.in_post : e.category === category && (category === "cast" || !e.in_post)))
    .map((element) => {
      const nums: string[] = [];
      let eighths = 0;
      for (const d of docs)
        for (const s of scenes(d))
          if (s.tags.some((t) => t.status === "accepted" && t.element === element.id) && !nums.includes(s.number)) {
            nums.push(s.number);
            eighths += s.eighths;
          }
      return { element, scenes: nums, eighths };
    });
}

/** Revision colors after the original white draft, like crates/prepro-core/src/revisions.rs. */
const REVISION_COLORS: Array<[string, string]> = [
  ["Blue", "#5b8def"], ["Pink", "#f08cba"], ["Yellow", "#e6c300"], ["Green", "#46a758"], ["Goldenrod", "#daa520"],
  ["Buff", "#d8b47a"], ["Salmon", "#fa8072"], ["Cherry", "#d2042d"], ["Double white", "#9a9a9a"],
];

export function revisions(doc: Y.Doc): Revision[] {
  return doc.getArray<Y.Map<string>>("revisions").toArray().map((m) => ({
    id: m.get("id") ?? "", name: m.get("name") ?? "", color: m.get("color") ?? "", started: m.get("started") ?? "",
    can_revert: !!m.get("before"),
  })).filter((r) => r.id);
}

export function startRevision(doc: Y.Doc, before = ""): Revision[] {
  const arr = doc.getArray<Y.Map<string>>("revisions");
  const n = arr.length;
  const [base, color] = REVISION_COLORS[n % REVISION_COLORS.length];
  const round = Math.floor(n / REVISION_COLORS.length);
  const name = round === 0 ? base : round === 1 && base !== "Double white" ? `Double ${base.toLowerCase()}` : `${round === 1 ? "Triple" : `Revision ${round + 1},`} ${base.toLowerCase()}`;
  const m = new Y.Map<string>();
  m.set("id", crypto.randomUUID());
  m.set("name", name);
  m.set("color", color);
  m.set("started", new Date().toISOString().slice(0, 10));
  m.set("before", before);
  arr.push([m]);
  return revisions(doc);
}

export function revisionBefore(doc: Y.Doc): string | null {
  const arr = doc.getArray<Y.Map<string>>("revisions");
  return arr.length ? arr.get(arr.length - 1).get("before") || null : null;
}

export function cancelRevision(doc: Y.Doc): Revision[] {
  const arr = doc.getArray<Y.Map<string>>("revisions");
  if (arr.length) arr.delete(arr.length - 1, 1);
  return revisions(doc);
}
