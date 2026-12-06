// Calendar helpers for the date picker. Dates are local days, stored as
// YYYY-MM-DD with no time zone, so a shoot day never shifts by one.

/** "2027-03-01" as a local date, or null when empty or not a date. */
export function fromIso(iso: string): Date | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso.trim());
  if (!m) return null;
  const d = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
  return d.getMonth() === Number(m[2]) - 1 ? d : null;
}

export function toIso(d: Date): string {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

export function addDays(d: Date, n: number): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
}

/** The weeks shown for a month, Sunday first, padded with days of the months around it. */
export function monthGrid(year: number, month: number): Date[][] {
  const first = new Date(year, month, 1);
  let day = addDays(first, -first.getDay());
  const weeks: Date[][] = [];
  do {
    weeks.push(Array.from({ length: 7 }, (_, i) => addDays(day, i)));
    day = addDays(day, 7);
  } while (day.getMonth() === month);
  return weeks;
}
