import { describe, expect, it } from "vitest";
import { jumpTargets, searchJump } from "./jump";
import type { ProjectSummary, Scene } from "./types";

const doc = { id: "s1", kind: "script", title: "Night Shift" } as ProjectSummary["documents"][number];
const summary = {
  title: "Night Shift",
  path: "/tmp/x",
  documents: [doc],
  categories: [{ category: { id: "props", label: "Props", color: "#fff", marking: "none" }, count: 3 }],
  element_total: 3,
  read_only: [],
  access: null,
  pro: { enabled: false, features: [] },
} as unknown as ProjectSummary;
const scenes = {
  s1: [
    { number: "1", heading: "INT. DINER - NIGHT" },
    { number: "2", heading: "EXT. ALLEY - NIGHT" },
  ] as Scene[],
};

describe("quick jump", () => {
  const items = jumpTargets(summary, scenes);

  it("hides advanced pages that are off", () => {
    expect(items.some((i) => i.label === "Day out of days")).toBe(false);
    expect(items.some((i) => i.label === "Stripboard")).toBe(true);
  });

  it("finds scenes by heading and opens them at that scene", () => {
    const [hit] = searchJump(items, "alley");
    expect(hit.label).toBe("2 EXT. ALLEY - NIGHT");
    expect(hit.to).toEqual({ kind: "script", doc, scene: 1 });
  });

  it("puts labels that start with the search first", () => {
    expect(searchJump(items, "props")[0]).toMatchObject({ label: "Props", kind: "Department list" });
    expect(searchJump(items, "call")[0].label).toBe("Call sheets");
  });

  it("lists pages, not scenes, before anything is typed", () => {
    expect(searchJump(items, "").every((i) => i.kind !== "Scene")).toBe(true);
  });
});
