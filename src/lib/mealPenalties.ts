// Meal penalties, the same rule as crates/prepro-core/src/exhibit_g.rs:
// a meal of at least 30 minutes is due within 6 hours of the first call and
// within 6 hours of the end of the last meal; each half hour late, or part
// of one, is one penalty. Times are minutes after midnight, in order; one
// earlier than the time before it is taken as after midnight.
import { parseTime } from "./rest";

export function mealPenalties(start: number, meals: Array<[number, number]>, end: number | null): number {
  let last = start;
  const later = (t: number) => {
    while (t < last) t += 24 * 60;
    last = t;
    return t;
  };
  const late = (at: number, due: number) => (at > due ? Math.ceil((at - due) / 30) : 0);
  let due = start + 360;
  let n = 0;
  for (const [o, i] of meals) {
    const out = later(o);
    const back = later(i);
    n += late(out, due);
    if (back >= out + 30) due = back + 360;
  }
  if (end !== null) n += late(later(end), due);
  return n;
}

/** Penalties from typed times, or null until there's a start time. */
export function penaltiesOf(r: {
  makeup_in: string; on_set: string; meal1_out: string; meal1_in: string; meal2_out: string; meal2_in: string; dismissed: string; makeup_out: string;
}): number | null {
  const times = (xs: string[]) => xs.map(parseTime).filter((t): t is number => t !== null);
  const starts = times([r.makeup_in, r.on_set]);
  if (!starts.length) return null;
  const meals: Array<[number, number]> = [];
  for (const [o, i] of [[r.meal1_out, r.meal1_in], [r.meal2_out, r.meal2_in]]) {
    const a = parseTime(o);
    const b = parseTime(i);
    if (a !== null && b !== null) meals.push([a, b]);
  }
  const ends = times([r.dismissed, r.makeup_out]);
  return mealPenalties(Math.min(...starts), meals, ends.length ? Math.max(...ends) : null);
}
