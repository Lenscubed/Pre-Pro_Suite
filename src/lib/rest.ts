// Rest and hours warnings, the same rules as crates/prepro-core/src/rest.rs.
import type { CallSheet, CastCall, RestRules, ScheduleWarning } from "./types";

export const DEFAULT_RULES: RestRules = { crew_rest: 10, cast_rest: 12, minor_hours: 8 };

/** Minutes after midnight for "7", "7am", "7:30 PM", "19:30", "noon". */
export function parseTime(s: string): number | null {
  const t = s.trim().toLowerCase().replaceAll(".", "");
  if (!t) return null;
  if (t === "noon") return 720;
  if (t === "midnight") return 0;
  const i = t.search(/[a-z]/);
  const digits = (i >= 0 ? t.slice(0, i) : t).trim();
  const suffix = i >= 0 ? t.slice(i).trim() : "";
  const [hs, ms = "0"] = digits.split(":");
  if (!/^\d+$/.test(hs.trim()) || !/^\d+$/.test(ms.trim())) return null;
  let h = Number(hs);
  const m = Number(ms);
  if (m > 59) return null;
  if (suffix === "am" || suffix === "a") {
    if (h < 1 || h > 12) return null;
    h = h === 12 ? 0 : h;
  } else if (suffix === "pm" || suffix === "p") {
    if (h < 1 || h > 12) return null;
    h = h === 12 ? 12 : h + 12;
  } else if (suffix) return null;
  return h < 24 ? h * 60 + m : null;
}

function hours(minutes: number): string {
  const h = minutes / 60;
  return Math.abs(h - Math.round(h)) < 0.01 ? `${Math.round(h)} h` : `${h.toFixed(1)} h`;
}

const wrapAfter = (call: number, wrap: number) => (wrap < call ? wrap + 1440 : wrap);

function castCall(c: CastCall, crew: number | null): number | null {
  const times = [c.pickup, c.makeup, c.on_set].map(parseTime).filter((t): t is number => t !== null);
  return times.length ? Math.min(...times) : crew;
}

export function castText(s: CallSheet, c: CastCall): string {
  const typed = [c.pickup, c.makeup, c.on_set].filter((t) => parseTime(t) !== null);
  typed.sort((a, b) => parseTime(a)! - parseTime(b)!);
  return (typed[0] ?? s.times.crew_call).trim();
}

const who = (c: CastCall) => (c.actor.trim() ? `${c.character} (${c.actor.trim()})` : c.character);

export function scheduleWarnings(sheets: CallSheet[], rules: RestRules, minors: Set<string>): ScheduleWarning[] {
  const out: ScheduleWarning[] = [];
  const label = (s: CallSheet) => (s.second_unit ? `2nd unit day ${s.day_number}` : `Day ${s.day_number}`);
  const warn = (s: CallSheet, w: string, text: string) => out.push({ day: s.day, day_number: s.day_number, day_label: label(s), who: w, text });
  for (const s of sheets) {
    const crew = parseTime(s.times.crew_call);
    const wrap = parseTime(s.times.wrap);
    if (wrap === null) continue;
    for (const c of s.cast) {
      if (!c.element || !minors.has(c.element)) continue;
      const call = castCall(c, crew);
      if (call === null) continue;
      const worked = wrapAfter(call, wrap) - call;
      if (worked > rules.minor_hours * 60)
        warn(s, who(c), `is a minor scheduled for ${hours(worked)} (${castText(s, c)} to ${s.times.wrap.trim()} wrap); your limit is ${hours(rules.minor_hours * 60)}.`);
    }
  }
  // Rest is counted within each unit's own run of days.
  const pairs = [false, true].flatMap((u) => {
    const list = sheets.filter((s) => s.second_unit === u);
    return list.slice(1).map((b, i) => [list[i], b] as const);
  });
  for (const [a, b] of pairs) {
    const da = Date.parse(a.date);
    const db = Date.parse(b.date);
    const aCall = parseTime(a.times.crew_call);
    const aWrap = parseTime(a.times.wrap);
    if (aCall === null || aWrap === null) continue;
    if (!(Number.isFinite(da) && Number.isFinite(db) && Math.round((db - da) / 86400000) === 1)) continue;
    const wrapAt = wrapAfter(aCall, aWrap);
    const rest = (next: number) => next + 1440 - wrapAt;
    const bCrew = parseTime(b.times.crew_call);
    if (bCrew !== null && rest(bCrew) < rules.crew_rest * 60)
      warn(b, "Crew", `gets ${hours(rest(bCrew))} rest between ${label(a)} wrap (${a.times.wrap.trim()}) and this call (${b.times.crew_call.trim()}); your limit is ${hours(rules.crew_rest * 60)}.`);
    for (const cc of b.crew) {
      const own = parseTime(cc.call);
      if (own === null || own === bCrew) continue;
      if (rest(own) < rules.crew_rest * 60)
        warn(b, cc.member.name, `gets ${hours(rest(own))} rest after ${label(a)} wrap (${a.times.wrap.trim()}) before their ${cc.call.trim()} call; your limit is ${hours(rules.crew_rest * 60)}.`);
    }
    for (const c of b.cast) {
      if (!a.cast.some((x) => x.character.toLowerCase() === c.character.toLowerCase())) continue;
      const next = castCall(c, bCrew);
      if (next === null) continue;
      if (rest(next) < rules.cast_rest * 60)
        warn(b, who(c), `gets ${hours(rest(next))} rest between ${label(a)} wrap (${a.times.wrap.trim()}) and their call (${castText(b, c)}); your limit is ${hours(rules.cast_rest * 60)}.`);
    }
  }
  const order = (w: ScheduleWarning) => sheets.findIndex((s) => s.day === w.day);
  return out.sort((x, y) => order(x) - order(y));
}
