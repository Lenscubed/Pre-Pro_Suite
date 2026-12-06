// Fields that only take numbers refuse letters as you type, so a quantity
// can't become "two" and silently drop out of totals.

export type NumberKind = "whole" | "money";

const ALLOWED: Record<NumberKind, RegExp> = {
  whole: /^[0-9]*$/,
  // Amounts as people write them: "45", "$1,200.50", "€ 30".
  money: /^[0-9.,\s\p{Sc}]*$/u,
};

/** Whether `text` (typed or pasted) belongs in a field of this kind. */
export function allowed(kind: NumberKind, text: string): boolean {
  return ALLOWED[kind].test(text);
}

/** `text` with anything that doesn't belong removed (for pastes). */
export function clean(kind: NumberKind, text: string): string {
  return [...text].filter((c) => allowed(kind, c)).join("").trim();
}
