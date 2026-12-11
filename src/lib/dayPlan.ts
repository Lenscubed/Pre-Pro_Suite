// Scene times, lunch, and wrap from the stripboard's time estimates, like
// prepro_core::callsheet::plan_day. The mock uses it; tests keep both alike.
import type { AutoCalls, CallTimes, DayPlan, SceneStrip } from "./types";

/** Lunch within six hours of crew call, half an hour long. */
const MEAL_DUE = 6 * 60;
const LUNCH = 30;
/** Setup between scenes, crew prep before shooting, and wrapping out, when not typed. */
export const SETUP = 20;
export const PREP = 60;
export const WRAP_OUT = 30;

const minutesOr = (v: string | undefined, d: number) => (/^\s*\d+\s*$/.test(v ?? "") ? Number(v) : d);

/** Crew and shooting call worked out from each other, like prepro_core::auto_calls. */
export function autoCalls(times: CallTimes): AutoCalls {
  const prep = minutesOr(times.prep, PREP);
  const crew = parseTime(times.crew_call);
  const shoot = parseTime(times.shoot_call);
  return {
    crew_call: !crew && shoot ? formatTime((shoot[0] + 24 * 60 - prep) % (24 * 60), shoot[1]) : "",
    shoot_call: crew && !shoot ? formatTime(crew[0] + prep, crew[1]) : "",
  };
}

/**
 * A time as people type it ("7", "7a", "730p", "0700", "19:30", "7:30 pm")
 * written the same way every time: "7:00 AM". "" stays empty; null means
 * it isn't a time. A bare hour from 1 to 6 is read as PM (nobody calls 3 AM).
 */
export function normalizeTime(s: string): string | null {
  let t = s.trim().toLowerCase().replaceAll(".", "").replaceAll(" ", "");
  if (!t) return "";
  let pm: boolean | null = null;
  const suffix = /(am|pm|a|p)$/.exec(t);
  if (suffix) {
    pm = suffix[1].startsWith("p");
    t = t.slice(0, -suffix[1].length);
  }
  let h: number;
  let m = 0;
  let x: RegExpExecArray | null;
  if ((x = /^(\d{1,2}):(\d{2})$/.exec(t))) [h, m] = [Number(x[1]), Number(x[2])];
  else if ((x = /^(\d{1,2})$/.exec(t))) h = Number(x[1]);
  else if ((x = /^(\d{1,2})(\d{2})$/.exec(t))) [h, m] = [Number(x[1]), Number(x[2])];
  else return null;
  if (m > 59) return null;
  if (pm !== null) {
    if (h < 1 || h > 12) return null;
    h = (h % 12) + (pm ? 12 : 0);
  } else if (h > 23) return null;
  else if (h >= 1 && h <= 6 && !/^0/.test(t) && !t.includes(":") && t.length <= 2) h += 12;
  return formatTime(h * 60 + m, true);
}

/** Minutes after midnight, and whether it was written with AM/PM. */
export function parseTime(s: string): [number, boolean] | null {
  let t = s.trim().toLowerCase().replaceAll(".", "");
  let pm: boolean | null = null;
  if (t.endsWith("am")) { pm = false; t = t.slice(0, -2).trim(); }
  else if (t.endsWith("pm")) { pm = true; t = t.slice(0, -2).trim(); }
  const m = /^(\d{1,2})(?::(\d{1,2}))?$/.exec(t);
  if (!m) return null;
  let h = Number(m[1]);
  const min = Number(m[2] ?? 0);
  if (min > 59) return null;
  if (pm !== null) {
    if (h < 1 || h > 12) return null;
    h = (h % 12) + (pm ? 12 : 0);
  } else if (h > 23) return null;
  return [h * 60 + min, pm !== null];
}

export function formatTime(min: number, twelve: boolean): string {
  const h = Math.floor(min / 60) % 24;
  const m = String(min % 60).padStart(2, "0");
  if (!twelve) return `${String(h).padStart(2, "0")}:${m}`;
  return `${h % 12 === 0 ? 12 : h % 12}:${m} ${h < 12 ? "AM" : "PM"}`;
}

/** The banners the stripboard offers and their minutes, like prepro_core::BANNERS. */
export const BANNERS: Array<[string, number]> = [
  ["Lunch", LUNCH],
  ["Company move", 30],
  ["Second meal", 30],
  ["Safety meeting", 15],
  ["Rehearsal", 30],
  ["Break", 15],
];

export const bannerMinutes = (text: string) => BANNERS.find(([n]) => n.toLowerCase() === text.trim().toLowerCase())?.[1] ?? 0;
const isLunch = (text: string) => text.trim().toLowerCase() === "lunch";

/** Like prepro_core::plan_day; `banners` are each banner's text and how many scenes come before it. */
export function planDay(times: CallTimes, scenes: SceneStrip[], banners: Array<[string, number]> = []): DayPlan | null {
  if (!scenes.length || scenes.some((s) => s.minutes == null)) return null;
  const lunchBanner = banners.find(([t, at]) => isLunch(t) && at > 0 && at < scenes.length)?.[1] ?? null;
  const setup = minutesOr(times.setup, SETUP);
  const prep = minutesOr(times.prep, PREP);
  const wrapOut = minutesOr(times.wrap_out, WRAP_OUT);
  const crewTyped = parseTime(times.crew_call);
  const first = parseTime(times.shoot_call) ?? (crewTyped ? ([crewTyped[0] + prep, crewTyped[1]] as [number, boolean]) : null);
  if (!first) return null;
  const [start, twelve] = first;
  const crew = crewTyped?.[0] ?? Math.max(0, start - prep);
  const typed = parseTime(times.lunch)?.[0] ?? null;
  let t = start;
  let lunch: number | null = null;
  let lunchBefore: number | null = null;
  const starts: string[] = [];
  const bannerTimes: string[] = banners.map(() => "");
  const runBanners = (i: number) => {
    banners.forEach(([text, at], k) => {
      if (at !== i || (isLunch(text) && at === lunchBanner)) return;
      bannerTimes[k] = formatTime(t, twelve);
      t += bannerMinutes(text);
    });
  };
  let end = start;
  for (const [i, s] of scenes.entries()) {
    runBanners(i);
    const m = s.minutes ?? 0;
    const gap = i > 0 ? setup : 0;
    const due = typed !== null ? t >= typed : lunchBanner !== null ? i === lunchBanner : t + gap + Math.floor(m / 2) > crew + MEAL_DUE;
    if (lunch === null && due && t > start) {
      lunch = t;
      lunchBefore = i;
      t += LUNCH;
    }
    t += gap;
    starts.push(formatTime(t, twelve));
    t += m;
    end = t;
  }
  runBanners(scenes.length);
  const lunchText = lunch === null ? null : formatTime(lunch, twelve);
  banners.forEach(([text, at], k) => isLunch(text) && at === lunchBanner && (bannerTimes[k] = lunchText ?? ""));
  return {
    starts,
    lunch: lunchText,
    lunch_before: lunchBefore,
    end: formatTime(end, twelve),
    wrap: formatTime(t + wrapOut, twelve),
    banner_times: bannerTimes,
  };
}

/** "45m", "1h", "1h30", "1:30", "90" (minutes) → minutes; "" → null. */
export function parseDuration(s: string): number | null | undefined {
  const t = s.trim().toLowerCase().replaceAll(" ", "");
  if (!t) return null;
  let m = /^(\d+)(?:m|min|mins)?$/.exec(t);
  if (m) return Number(m[1]);
  m = /^(\d+)(?:h|hr|hrs|:)(\d{1,2})?(?:m|min)?$/.exec(t);
  if (m) return Number(m[1]) * 60 + Number(m[2] ?? 0);
  return undefined; // not understood
}

export function formatDuration(min: number): string {
  const h = Math.floor(min / 60);
  const m = min % 60;
  return h ? (m ? `${h}h ${m}m` : `${h}h`) : `${m}m`;
}
