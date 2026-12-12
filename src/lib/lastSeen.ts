// What each page showed last time, kept in memory for this production, so
// reopening a page draws it at once from what it had, then refreshes from
// the documents a moment later. Never saved anywhere: the documents stay the
// source of truth.

const seen = new Map<string, unknown>();
let production: string | null = null;

/** Forget everything when another production opens (or none). */
export function forProduction(path: string | null | undefined): void {
  if ((path ?? null) === production) return;
  production = path ?? null;
  seen.clear();
}

export function recall<T>(key: string, fallback: T): T {
  return seen.has(key) ? (structuredClone(seen.get(key)) as T) : fallback;
}

export function remember<T>(key: string, value: T): void {
  seen.set(key, value);
}
