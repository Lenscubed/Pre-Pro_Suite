// Scene times, lunch, and wrap from the stripboard's time estimates, like
// prepro_core::callsheet::plan_day. The mock uses it; tests keep both alike.
import type { CallTimes, DayPlan, SceneStrip } from "./types";

/** Lunch within six hours of crew call, half an hour long. */
const MEAL_DUE = 6 * 60;
const LUNCH = 30;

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

export function planDay(times: CallTimes, scenes: SceneStrip[]): DayPlan | null {
  if (!scenes.length || scenes.some((s) => s.minutes == null)) return null;
  const first = parseTime(times.shoot_call) ?? parseTime(times.crew_call);
  if (!first) return null;
  const [start, twelve] = first;
  const crew = parseTime(times.crew_call)?.[0] ?? start;
  const typed = parseTime(times.lunch)?.[0] ?? null;
  let t = start;
  let lunch: number | null = null;
  let lunchBefore: number | null = null;
  const starts: string[] = [];
  for (const [i, s] of scenes.entries()) {
    const m = s.minutes ?? 0;
    const due = typed !== null ? t >= typed : t + m > crew + MEAL_DUE;
    if (lunch === null && due && t > start) {
      lunch = t;
      lunchBefore = i;
      t += LUNCH;
    }
    starts.push(formatTime(t, twelve));
    t += m;
  }
  return { starts, lunch: lunch === null ? null : formatTime(lunch, twelve), lunch_before: lunchBefore, wrap: formatTime(t, twelve) };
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
