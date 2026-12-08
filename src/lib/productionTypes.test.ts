import { describe, expect, it } from "vitest";
import { PRODUCTION_TYPES, presetFor } from "./productionTypes";
import { PRO_FEATURES } from "./pro";
import { PAPERWORK } from "./paperwork";

describe("production types", () => {
  it("only name real tools and papers, never the script", () => {
    for (const t of PRODUCTION_TYPES) {
      for (const f of t.features) expect(PRO_FEATURES.some((p) => p.key === f)).toBe(true);
      for (const h of t.hidden) expect(PAPERWORK.some((p) => p.key === h) && h !== "script").toBe(true);
    }
  });
  it("starts a student short with six papers on Home", () => {
    const pro = presetFor("student_short");
    expect(pro.enabled).toBe(false);
    expect(PAPERWORK.filter((c) => !c.pro && !pro.hidden!.includes(c.key)).length).toBe(6);
  });
});
