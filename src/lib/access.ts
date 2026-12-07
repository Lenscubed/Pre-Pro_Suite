// Per-paperwork access, mirroring prepro_core::Access::area: the finer
// settings fall back to the broad areas they used to be part of.

import type { Access, Area } from "./types";

export const AREAS: Array<{ area: Area; label: string }> = [
  { area: "script", label: "Script" },
  { area: "breakdown", label: "Breakdown" },
  { area: "people", label: "Cast, crew, and locations" },
  { area: "shot_list", label: "Shot list" },
  { area: "storyboards", label: "Storyboards" },
  { area: "equipment", label: "Equipment" },
  { area: "schedule", label: "Stripboard and schedule" },
  { area: "call_sheets", label: "Call sheets and reports" },
];

export function canEdit(a: Access, area: Area): boolean {
  if (a.producer) return true;
  switch (area) {
    case "script": return a.script;
    case "breakdown": return a.breakdown;
    case "people": return a.people ?? a.breakdown;
    case "shot_list": return a.shot_list ?? a.breakdown;
    case "storyboards": return a.storyboards ?? a.breakdown;
    case "equipment": return a.equipment ?? a.breakdown;
    case "schedule": return a.schedule;
    case "call_sheets": return a.call_sheets ?? a.schedule;
  }
}

export function withArea(a: Access, area: Area, on: boolean): Access {
  const next = { ...a };
  if (area === "script" || area === "breakdown" || area === "schedule") next[area] = on;
  else next[area] = on;
  return next;
}
