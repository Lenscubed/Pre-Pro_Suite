// The kind of production, picked once at setup. Each is only a starting
// point: it sets which paperwork Production Home shows and which advanced
// tools are on. Everything stays one click away in Settings.

import type { ProTools } from "./types";

export type ProductionKind = "student_short" | "indie_feature" | "union_shoot";
/** Picked by hand at setup: which paperwork shows and which tools are on. */
export const CUSTOM_KIND = "custom";

export interface ProductionType {
  kind: ProductionKind;
  title: string;
  explains: string;
  /** Paperwork card keys hidden from Home. */
  hidden: string[];
  /** Advanced tools turned on. */
  features: string[];
}

export const PRODUCTION_TYPES: ProductionType[] = [
  {
    kind: "student_short",
    title: "Student Short",
    explains: "A few days, a small crew. Just the script, shots, schedule, and call sheets.",
    hidden: ["breakdown", "departments", "overheads", "equipment"],
    features: [],
  },
  {
    kind: "indie_feature",
    title: "Indie Feature",
    explains: "Longer shoots and full departments. Every standard paper, plus actor schedules and rain plans.",
    hidden: [],
    features: ["day_out_of_days", "schedule_versions", "rest_warnings", "reference_images", "location_packets", "costs", "visual_effects"],
  },
  {
    kind: "union_shoot",
    title: "Union Shoot",
    explains: "Everything above, plus revisions, watermarks, production reports, and actor time sheets.",
    hidden: [],
    features: [
      "revisions", "watermarks", "day_out_of_days", "rest_warnings", "schedule_versions", "second_unit",
      "daily_report", "union_paperwork", "costs", "reference_images", "location_packets", "visual_effects",
    ],
  },
];

/** The advanced-tools settings a type starts from. */
export function presetFor(kind: ProductionKind): ProTools {
  const t = PRODUCTION_TYPES.find((x) => x.kind === kind)!;
  return { enabled: t.features.length > 0, features: [...t.features], hidden: [...t.hidden], kind };
}
