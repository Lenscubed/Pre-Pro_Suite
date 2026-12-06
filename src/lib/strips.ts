// Stripboard helpers shared by the UI and the browser mock. Colors follow the
// industry convention and match prepro_pdf::strip_color.

export type StripKind = "int_day" | "ext_day" | "int_night" | "ext_night";

export const STRIP_KINDS: Record<StripKind, { color: string; label: string }> = {
  int_day: { color: "#ffffff", label: "Interior, day" },
  ext_day: { color: "#fff3a3", label: "Exterior, day" },
  int_night: { color: "#b9d4ff", label: "Interior, night" },
  ext_night: { color: "#bfe8c4", label: "Exterior, night" },
};

export function stripKind(intExt: string | null, time: string | null): StripKind {
  const ext = (intExt ?? "").trim().toUpperCase().startsWith("EXT");
  const t = (time ?? "").toUpperCase();
  const night = ["NIGHT", "EVENING", "DUSK"].some((w) => t.includes(w));
  return `${ext ? "ext" : "int"}_${night ? "night" : "day"}` as StripKind;
}

/** Page length the way crews write it: "1 3/8", "4/8", "2". */
export function formatPages(eighths: number): string {
  const whole = Math.floor(eighths / 8);
  const rest = eighths % 8;
  if (!whole) return `${rest}/8`;
  return rest ? `${whole} ${rest}/8` : `${whole}`;
}

/** "Mon, Jan 4" for a YYYY-MM-DD date, or null when not set. */
/** "Day 3", or "2nd unit day 1", like the core. */
export function dayLabel(d: { second_unit: boolean; number: number }): string {
  return d.second_unit ? `2nd unit day ${d.number}` : `Day ${d.number}`;
}

export function shortDate(date: string): string | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(date);
  if (!m) return null;
  const d = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
  return d.toLocaleDateString(undefined, { weekday: "short", month: "short", day: "numeric" });
}

/** A scene number as people should see it: "101/12" for scene 12 of episode 101, like SceneStrip::shown_number. */
export function sceneNum(s: { number: string; episode?: string | null }): string {
  return s.episode ? `${s.episode}/${s.number}` : s.number;
}

/** Orders episode numbers the way people read them ("2" before "10", unnumbered last), like episodes::compare_numbers. */
export function compareEpisodes(a: string, b: string): number {
  if (!a || !b) return (a ? 0 : 1) - (b ? 0 : 1);
  const lead = (s: string): [number | null, string] => {
    const d = /^\d*/.exec(s)![0];
    return [d ? Number(d) : null, s.slice(d.length).toLowerCase()];
  };
  const [na, ra] = lead(a);
  const [nb, rb] = lead(b);
  const cmp = (x: string, y: string) => (x < y ? -1 : x > y ? 1 : 0);
  if (na !== null && nb !== null) return na - nb || cmp(ra, rb);
  if (na !== null) return -1;
  if (nb !== null) return 1;
  return cmp(a.toLowerCase(), b.toLowerCase());
}
