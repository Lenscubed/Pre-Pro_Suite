import { beforeEach, describe, expect, it } from "vitest";
import { formalName, rememberFolder, setProductionName, suggestPath, titleCase } from "./fileNames";

// Vitest runs in Node, which has no localStorage: give it a small one.
const store = new Map<string, string>();
globalThis.localStorage ??= {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => void store.set(k, v),
} as Storage;

describe("file names", () => {
  beforeEach(() => setProductionName("Night Shift"));

  it("title-cases document names but keeps small words", () => {
    expect(titleCase("day out of days")).toBe("Day Out of Days");
    expect(titleCase("2nd unit day 3")).toBe("2nd Unit Day 3");
  });

  it("puts the production first and the date last", () => {
    expect(formalName("Call sheet - Day 3", "2027-03-01")).toBe("Night Shift – Call Sheet – Day 3 – 2027-03-01");
    expect(formalName("Shot list")).toMatch(/^Night Shift – Shot List – \d{4}-\d{2}-\d{2}$/);
    expect(formalName("Pilot", "", false)).toBe("Night Shift – Pilot");
  });

  it("doesn't repeat the production and drops characters files can't use", () => {
    expect(formalName("Night Shift", "", false)).toBe("Night Shift");
    setProductionName("A/B: Test");
    expect(formalName("Shot list", "2027-01-01")).toBe("A-B- Test – Shot List – 2027-01-01");
  });

  it("remembers the last folder", () => {
    rememberFolder("/home/me/Films/Night Shift – Shot List.pdf");
    expect(suggestPath("x.pdf")).toBe("/home/me/Films/x.pdf");
    rememberFolder("C:\\Users\\me\\Films\\a.pdf");
    expect(suggestPath("x.pdf")).toBe("C:\\Users\\me\\Films\\x.pdf");
  });
});
