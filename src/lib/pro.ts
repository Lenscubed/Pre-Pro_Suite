// Pro tools: features most student crews won't need, hidden until a
// production turns them on. The list lives in
// crates/prepro-core/src/pro_features.json, shared with the Rust side.
import list from "../../crates/prepro-core/src/pro_features.json";
import type { ProTools } from "./types";

export interface ProFeature {
  key: string;
  title: string;
  explains: string;
}

export const PRO_FEATURES: ProFeature[] = list;

/** Whether a feature is usable: the master switch and its own toggle. */
export function proOn(pro: ProTools | null | undefined, key: string): boolean {
  return !!pro?.enabled && pro.features.includes(key);
}
