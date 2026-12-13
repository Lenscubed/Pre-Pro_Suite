// "Same as" remembers, per script words, the tag you last put them into
// ("bag" → "Mara's gym bag"), so the next suggestion for those words starts
// there. Kept on this computer.

import { matchKey } from "./matchKey";

const KEY = "prepro.sameAs";

export function lastSameAs(): Record<string, string> {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "{}") as Record<string, string>;
  } catch {
    return {};
  }
}

/** Notes the pick for these words ("" = a new tag of its own). */
export function rememberSameAs(words: string, element: string) {
  const all = lastSameAs();
  const key = matchKey(words);
  if (!key) return;
  if (element) all[key] = element;
  else delete all[key];
  const keys = Object.keys(all);
  // A few hundred words is plenty.
  for (const k of keys.slice(0, Math.max(0, keys.length - 400))) delete all[k];
  try {
    localStorage.setItem(KEY, JSON.stringify(all));
  } catch {
    // Full storage: the guess just falls back to the script.
  }
}
