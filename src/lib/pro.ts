// Pro tools: features most student crews won't need, hidden until a
// production turns them on. The list lives in
// crates/prepro-core/src/pro_features.json, shared with the Rust side.
import list from "../../crates/prepro-core/src/pro_features.json";
import type { ProTools } from "./types";

export interface ProFeature {
  key: string;
  title: string;
  explains: string;
  /** Which heading it sits under in the list: "Scheduling" and so on. */
  group: string;
  /** The section it changes (a Production Home card key), for its color. */
  section: string;
  /** Where it shows up, in plain words. */
  where: string;
}

/** The features under their headings, in list order. */
export function proGroups(): { group: string; features: ProFeature[] }[] {
  const out: { group: string; features: ProFeature[] }[] = [];
  for (const f of PRO_FEATURES) {
    const last = out.at(-1);
    if (last?.group === f.group) last.features.push(f);
    else out.push({ group: f.group, features: [f] });
  }
  return out;
}

export const PRO_FEATURES: ProFeature[] = list;

/** Whether a feature is usable: the master switch and its own toggle. */
export function proOn(pro: ProTools | null | undefined, key: string): boolean {
  return !!pro?.enabled && pro.features.includes(key);
}
