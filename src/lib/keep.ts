// Reloads after a change from another computer often bring back exactly
// what's on screen. Keeping the old value then means nothing redraws (no
// flicker, hover states and scroll stay put).

/** `old` when `next` holds the same data, else `next`. */
export function keep<T>(old: T, next: T): T {
  try {
    return JSON.stringify(old) === JSON.stringify(next) ? old : next;
  } catch {
    return next;
  }
}
