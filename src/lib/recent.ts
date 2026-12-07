// Productions opened on this computer, newest first, for the start screen.
// Kept in this computer's storage only; nothing about them is synced.

export interface RecentProduction {
  path: string;
  title: string;
  /** When it was last open, as an ISO time. */
  opened: string;
  /** Its icon and color (see productionLook.ts), once known. */
  icon?: string;
  color?: string;
  /** A photo used as its icon, as a small data URL, or "" for none. */
  photo?: string;
  /** Its banner picture, as a small data URL, or "" for none. */
  banner?: string;
  /** The next shoot day's date (YYYY-MM-DD), if one is set. */
  next?: string;
  /** Getting-started steps done, out of how many. */
  steps?: [number, number];
}

const KEY = "prepro.recent";
const MAX = 8;

export function recentProductions(): RecentProduction[] {
  try {
    const list = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(list) ? list.filter((r) => r && typeof r.path === "string" && typeof r.title === "string") : [];
  } catch {
    return [];
  }
}

function store(list: RecentProduction[]) {
  try {
    localStorage.setItem(KEY, JSON.stringify(list.slice(0, MAX)));
  } catch {
    // No storage: the list just stays empty.
  }
}

/** Puts a production at the top of the list. */
export function rememberProduction(
  path: string,
  title: string,
  more?: Partial<Pick<RecentProduction, "icon" | "color" | "photo" | "banner" | "next" | "steps">>,
  now = new Date(),
) {
  if (!path) return;
  const old = recentProductions().find((r) => r.path === path);
  store([{ ...old, ...more, path, title, opened: now.toISOString() }, ...recentProductions().filter((r) => r.path !== path)]);
}

/** Takes one off the list (it doesn't touch the files). */
export function forgetProduction(path: string) {
  store(recentProductions().filter((r) => r.path !== path));
}

/** "Today", "Yesterday", "3 days ago", or a date. */
export function openedAgo(iso: string, now = new Date()): string {
  const then = new Date(iso);
  const day = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((day(now) - day(then)) / 86_400_000);
  if (days <= 0) return "Today";
  if (days === 1) return "Yesterday";
  if (days < 7) return `${days} days ago`;
  return then.toLocaleDateString([], { month: "short", day: "numeric", year: then.getFullYear() === now.getFullYear() ? undefined : "numeric" });
}
