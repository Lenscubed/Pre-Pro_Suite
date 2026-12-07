// Shot sizes: the full name in the menu, the short form on the shot list
// and its PDF (what camera crews write). Mirrors prepro_core::shots::SHOT_SIZES.

export const SHOT_SIZES: Array<[short: string, full: string]> = [
  ["EWS", "Extreme wide shot"],
  ["WS", "Wide shot"],
  ["FS", "Full shot"],
  ["MWS", "Medium wide shot"],
  ["MS", "Medium shot"],
  ["MCU", "Medium close-up"],
  ["CU", "Close-up"],
  ["ECU", "Extreme close-up"],
  ["INS", "Insert"],
  ["OTS", "Over the shoulder"],
  ["2S", "Two shot"],
];

/** The short form for a stored size, which may be a short form, a full name, or anything typed. */
export function shortSize(v: string): string {
  const t = v.trim().toLowerCase().replace(/\s+shot$/, "");
  const hit = SHOT_SIZES.find(([s, f]) => s.toLowerCase() === t || f.toLowerCase().replace(/\s+shot$/, "") === t);
  return hit ? hit[0] : v.trim();
}

export function fullSize(v: string): string {
  const s = shortSize(v);
  return SHOT_SIZES.find(([x]) => x === s)?.[1] ?? v;
}

/** Full names in the menu, short forms in the box; a size typed in an older version stays as a choice. */
export function sizeOptions(current: string) {
  const opts = SHOT_SIZES.map(([s, f]) => ({ value: s, label: `${f} (${s})`, short: s }));
  const v = shortSize(current);
  const extra = v && !SHOT_SIZES.some(([s]) => s === v) ? [{ value: v, label: v }] : [];
  return [{ value: "", label: "No size", short: "—" }, ...opts, ...extra];
}
