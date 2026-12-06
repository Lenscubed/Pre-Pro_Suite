// Ctrl+K quick jump: every page, department list, script, and scene in the
// production, found by typing a few letters.

import type { Nav } from "./components/Home.svelte";
import { PAPERWORK } from "./paperwork";
import { proOn } from "./pro";
import type { ProjectSummary, Scene } from "./types";

export interface JumpItem {
  label: string;
  /** Small grey text after the label, e.g. "Scene" or "Department list". */
  kind: string;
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
    if (!card.ready || (card.pro && !proOn(s.pro, card.pro))) continue;
    if (card.key === "script" || card.key === "breakdown") {
      if (!scripts[0]) continue;
      const kind = card.key === "script" ? "script" : "breakdown";
      items.push({ label: card.title, kind: "Page", section: card.key, to: { kind, doc: scripts[0] } });
    } else if (card.key === "departments") {
      items.push({ label: card.title, kind: "Page", section: "departments", to: { kind: "department" } });
    } else {
      items.push({ label: card.title, kind: "Page", section: card.key, to: { kind: card.key } as Nav });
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
        section: "script",
        to: { kind: "script", doc, scene: i },
      });
    });
  }
  return items;
}

/**
 * Items whose words match every word typed. Labels that start with the
 * search come first, then pages before scenes.
 */
export function searchJump(items: JumpItem[], query: string, limit = 12): JumpItem[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return items.filter((i) => i.kind !== "Scene" && !i.kind.startsWith("Scene ·")).slice(0, limit);
  const scored = items.flatMap((item, order) => {
    const hay = `${item.label} ${item.kind}`.toLowerCase();
    if (!words.every((w) => hay.includes(w))) return [];
    const label = item.label.toLowerCase();
    const starts = label.startsWith(words[0]) || label.split(/\s+/).some((w) => w.startsWith(words[0]));
    return [{ item, score: (label.startsWith(words.join(" ")) ? 0 : starts ? 1 : 2), order }];
  });
  scored.sort((a, b) => a.score - b.score || a.order - b.order);
  return scored.slice(0, limit).map((x) => x.item);
}
