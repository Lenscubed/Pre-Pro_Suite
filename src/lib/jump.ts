// Ctrl+K quick jump: a search through the whole production. Pages,
// department lists, scenes, people, places, shots, gear, overheads,
// comments, and the words of the script, found by typing a few letters.

import type { Nav } from "./components/Home.svelte";
import { PAPERWORK, shown } from "./paperwork";
import { FILM_TERMS } from "./words";
import { proOn } from "./pro";
import { tidyName } from "./tidyName";
import type {
  CastMember, Comment, CrewMember, EquipmentItem, Location, Overhead, ProjectSummary, Scene, SceneShots, TextHit,
} from "./types";

export interface JumpItem {
  label: string;
  /** Small grey text after the label, e.g. "Scene" or "Department list". */
  kind: string;
  /** More words that find it but aren't the title, such as a synopsis. */
  detail?: string;
  /** Section key for the icon and color (see sections.ts). */
  section: string;
  /** null goes to Production Home. */
  to: Nav | null;
}

/** Everything the jump list can open, in the order Home shows it. */
export function jumpTargets(s: ProjectSummary, scenes: Record<string, Scene[]> = {}): JumpItem[] {
  const scripts = s.documents.filter((d) => d.kind === "script");
  const items: JumpItem[] = [{ label: "Production Home", kind: "Page", section: "", to: null }];
  for (const card of PAPERWORK) {
    if (!shown(card, s.pro)) continue;
    if (card.key === "script" || card.key === "breakdown") {
      if (!scripts[0]) continue;
      const kind = card.key === "script" ? "script" : "breakdown";
      items.push({ label: card.title, kind: "Page", detail: FILM_TERMS[card.key]?.term, section: card.key, to: { kind, doc: scripts[0] } });
    } else if (card.key === "departments") {
      items.push({ label: card.title, kind: "Page", section: "departments", to: { kind: "department" } });
    } else {
      items.push({ label: card.title, kind: "Page", detail: FILM_TERMS[card.key]?.term, section: card.key, to: { kind: card.key } as Nav });
    }
  }
  for (const tab of ["cast", "crew", "locations"] as const) {
    items.push({ label: tab[0].toUpperCase() + tab.slice(1), kind: "People", section: "people", to: { kind: "people", tab } });
  }
  for (const { category } of s.categories) {
    items.push({ label: category.label, kind: "Department list", section: "departments", to: { kind: "department", category: category.id } });
  }
  for (const doc of scripts) {
    if (scripts.length > 1) items.push({ label: doc.title, kind: "Script", section: "script", to: { kind: "script", doc } });
    (scenes[doc.id] ?? []).forEach((sc, i) => {
      items.push({
        label: `${sc.number} ${sc.heading}`.trim(),
        kind: scripts.length > 1 ? `Scene · ${doc.title}` : "Scene",
        detail: sc.synopsis,
        section: "script",
        to: { kind: "script", doc, scene: i },
      });
    });
  }
  return items;
}

/** What the jump list loads from the production to search through. */
export interface JumpRecords {
  cast?: CastMember[];
  crew?: CrewMember[];
  locations?: Location[];
  shots?: SceneShots[];
  equipment?: EquipmentItem[];
  overheads?: Overhead[];
  comments?: Comment[];
}

/** Kinds shown before anything is typed: places to go, not records. */
const PLACES = new Set(["Page", "People", "Department list", "Script"]);

/** People, places, shots, gear, and the rest, as things to jump to. */
export function recordTargets(s: ProjectSummary, r: JumpRecords, scenes: Record<string, Scene[]> = {}): JumpItem[] {
  const on = (key: string) => {
    const card = PAPERWORK.find((c) => c.key === key);
    return !card || shown(card, s.pro);
  };
  const items: JumpItem[] = [];
  const people = on("people");
  if (people) {
    for (const c of r.cast ?? []) {
      items.push({ label: c.element.name, kind: c.actor ? `Cast · ${c.actor}` : "Cast", detail: c.actor, section: "people", to: { kind: "people", tab: "cast" } });
    }
    for (const c of r.crew ?? []) {
      items.push({ label: c.name || c.role, kind: [c.role, c.department].filter(Boolean).join(" · ") || "Crew", section: "people", to: { kind: "people", tab: "crew" } });
    }
    for (const l of r.locations ?? []) {
      items.push({ label: l.set, kind: "Location", detail: [l.address, l.contact].join(" "), section: "people", to: { kind: "people", tab: "locations" } });
    }
  }
  // Every tagged element, once, opening its department list.
  const seen = new Set<string>();
  const label = new Map(s.categories.map((c) => [c.category.id, c.category.label]));
  for (const list of Object.values(scenes)) {
    for (const sc of list) {
      for (const t of sc.tags) {
        const key = `${t.category}|${t.name.toLowerCase()}`;
        // Cast members already show up as people.
        if (t.status !== "accepted" || t.category === "cast" || seen.has(key) || !label.has(t.category)) continue;
        seen.add(key);
        items.push({ label: tidyName(t.category, t.name), kind: label.get(t.category)!, section: "departments", to: { kind: "department", category: t.category } });
      }
    }
  }
  if (on("shot_list")) {
    for (const sc of r.shots ?? []) {
      for (const sh of sc.shots) {
        items.push({ label: `${sh.number} ${sh.description}`.trim(), kind: "Shot", detail: [sh.size, sh.angle, sh.movement, sh.notes].join(" "), section: "shot_list", to: { kind: "shot_list" } });
      }
    }
  }
  if (on("equipment")) {
    for (const e of r.equipment ?? []) {
      items.push({ label: e.name, kind: e.department ? `Equipment · ${e.department}` : "Equipment", detail: e.vendor, section: "equipment", to: { kind: "equipment" } });
    }
  }
  if (on("overheads")) {
    for (const o of r.overheads ?? []) {
      items.push({ label: o.title || "Overhead", kind: "Overhead", section: "overheads", to: { kind: "overheads" } });
    }
  }
  for (const c of r.comments ?? []) {
    let to: Nav | null = null;
    try {
      to = c.link ? (JSON.parse(c.link) as Nav) : null;
    } catch {
      to = null;
    }
    const text = c.text.length > 80 ? `${c.text.slice(0, 80)}…` : c.text;
    items.push({ label: text, kind: `Comment · ${c.author}`, detail: c.place, section: to?.kind ?? "", to });
  }
  return items;
}

/** Script lines from a text search, opening the script at their scene. */
export function lineTargets(s: ProjectSummary, docId: string, hits: TextHit[], scenes: Scene[] = []): JumpItem[] {
  const doc = s.documents.find((d) => d.id === docId);
  if (!doc) return [];
  return hits.map((h) => ({
    label: h.text,
    kind: scenes[h.scene] ? `Line · Scene ${scenes[h.scene].number}` : "Line",
    section: "script",
    to: { kind: "script", doc, scene: h.scene },
  }));
}

/**
 * Items whose words match every word typed. Labels that start with the
 * search come first, then pages before scenes.
 */
export function searchJump(items: JumpItem[], query: string, limit = 30): JumpItem[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return items.filter((i) => PLACES.has(i.kind)).slice(0, limit);
  const scored = items.flatMap((item, order) => {
    const hay = `${item.label} ${item.kind} ${item.detail ?? ""}`.toLowerCase();
    if (!words.every((w) => hay.includes(w))) return [];
    const label = item.label.toLowerCase();
    const starts = label.startsWith(words[0]) || label.split(/\s+/).some((w) => w.startsWith(words[0]));
    return [{ item, score: (label.startsWith(words.join(" ")) ? 0 : starts ? 1 : 2), order }];
  });
  scored.sort((a, b) => a.score - b.score || a.order - b.order);
  return scored.slice(0, limit).map((x) => x.item);
}
