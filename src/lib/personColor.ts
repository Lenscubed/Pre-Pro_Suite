// Each person's one color, used everywhere they show up: their picture's
// background when they have none, their cursor, their pins, and their
// presence. It starts from their name and they can pick another (saved in
// the production, so everyone sees the same).

import { thread } from "./comments.svelte";

/** Colors that read well with white text, in light and dark mode. */
export const PERSON_COLORS = [
  "#e5484d", "#f76b15", "#d6a000", "#30a46c", "#12a594", "#0090ff",
  "#3e63dd", "#8e4ec6", "#d6409f", "#a35829", "#5b6b7a", "#7c8f3a",
];

/** The automatic color for a name, before anyone picks one. */
export function autoColor(name: string): string {
  let h = 0;
  for (const ch of name.trim().toLowerCase()) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  return PERSON_COLORS[h % PERSON_COLORS.length];
}

export function personColor(name: string): string {
  return thread.colors[name.trim().toLowerCase()] ?? autoColor(name);
}
