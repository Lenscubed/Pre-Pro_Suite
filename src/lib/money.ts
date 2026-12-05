// Money as people type it, like parse_money in crates/prepro-core/src/equipment.rs.

/** "45", "$45.50", "1,200", "€ 30" as cents; null when there's no number. */
export function parseMoney(s: string): number | null {
  const cleaned = [...s].filter((c) => (c >= "0" && c <= "9") || c === ".").join("");
  if (!cleaned) return null;
  const [whole, frac = ""] = cleaned.split(".", 2);
  const w = whole ? Number(whole) : 0;
  const f = Number(frac.slice(0, 2).padEnd(2, "0"));
  return Number.isFinite(w) && Number.isFinite(f) ? w * 100 + f : null;
}

/** Cents as "1,234.56", like money() in the PDF crate. */
export function formatMoney(cents: number): string {
  const sign = cents < 0 ? "-" : "";
  const c = Math.abs(cents);
  const whole = Math.floor(c / 100).toString().replace(/\B(?=(\d{3})+(?!\d))/g, ",");
  return `${sign}${whole}.${String(c % 100).padStart(2, "0")}`;
}

export function rowTotal(rate: string, per: string, quantity: string, cost: string, days: number | null): number | null {
  const r = parseMoney(rate);
  if (r === null) return parseMoney(cost);
  const q = Number.parseInt(quantity.trim(), 10);
  const qty = q > 0 ? q : 1;
  if (per === "flat") return r * qty;
  if (days === null) return null;
  return r * qty * (per === "week" ? Math.ceil(days / 7) : days);
}
