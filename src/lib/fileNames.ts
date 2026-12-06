// Names for saved files: "Night Shift – Call Sheet – Day 3 – 2027-03-01.pdf".
// The production's name first, so files from several productions sort apart,
// and a date last, so versions sort in order.

let production = "";

/** Called when a production opens, so saved files carry its name. */
export function setProductionName(name: string) {
  production = name.trim();
}

const SMALL = new Set(["a", "an", "and", "as", "at", "for", "in", "of", "on", "or", "the", "to"]);

/** "day out of days" → "Day Out of Days". Words already capitalized stay. */
export function titleCase(s: string): string {
  return s
    .split(" ")
    .map((w, i) => (i > 0 && SMALL.has(w) ? w : w.charAt(0).toUpperCase() + w.slice(1)))
    .join(" ");
}

function today(): string {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

/**
 * The suggested file name, without extension. `date` is the day the
 * paperwork is for (a call sheet's shoot day); otherwise today's date.
 */
export function formalName(name: string, date = "", dated = true): string {
  const parts = name.split(/\s+-\s+/).map((p) => titleCase(p.trim())).filter(Boolean);
  if (production && parts[0]?.toLowerCase() !== production.toLowerCase()) parts.unshift(production);
  if (dated) parts.push(date || today());
  return parts.join(" – ").replace(/[\\/:*?"<>|]+/g, "-");
}

const DIR_KEY = "prepro.saveFolder";

/** Where to suggest saving: the folder used last time, plus the file name. */
export function suggestPath(file: string): string {
  let dir = "";
  try {
    dir = localStorage.getItem(DIR_KEY) ?? "";
  } catch {
    // No storage: the dialog picks its own folder.
  }
  if (!dir) return file;
  const sep = dir.includes("\\") && !dir.includes("/") ? "\\" : "/";
  return dir.replace(/[\\/]+$/, "") + sep + file;
}

/** Remembers the folder of a file the person just saved. */
export function rememberFolder(path: string) {
  const cut = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  if (cut <= 0) return;
  try {
    localStorage.setItem(DIR_KEY, path.slice(0, cut));
  } catch {
    // Nothing to remember with.
  }
}
