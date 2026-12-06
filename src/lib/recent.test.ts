import { describe, expect, it } from "vitest";
import { forgetProduction, openedAgo, recentProductions, rememberProduction } from "./recent";

const store = new Map<string, string>();
globalThis.localStorage ??= {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => void store.set(k, v),
} as Storage;

describe("recent productions", () => {
  it("keeps the newest first, once each", () => {
    rememberProduction("/a", "A");
    rememberProduction("/b", "B");
    rememberProduction("/a", "A again");
    expect(recentProductions().map((r) => r.title)).toEqual(["A again", "B"]);
    forgetProduction("/a");
    expect(recentProductions().map((r) => r.path)).toEqual(["/b"]);
  });

  it("keeps a production's icon and color when reopened", () => {
    rememberProduction("/c", "C", { icon: "moon", color: "#e5484d" });
    rememberProduction("/c", "C");
    expect(recentProductions()[0]).toMatchObject({ icon: "moon", color: "#e5484d" });
  });

  it("says when in plain words", () => {
    const now = new Date(2026, 11, 6, 12);
    expect(openedAgo(new Date(2026, 11, 6, 9).toISOString(), now)).toBe("Today");
    expect(openedAgo(new Date(2026, 11, 5, 23).toISOString(), now)).toBe("Yesterday");
    expect(openedAgo(new Date(2026, 11, 2).toISOString(), now)).toBe("4 days ago");
  });
});
