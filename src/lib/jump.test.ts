import { describe, expect, it } from "vitest";
import { jumpTargets, lineTargets, recordTargets, searchJump } from "./jump";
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
    expect(items.some((i) => i.label === "Shooting Schedule")).toBe(true);
  });

  it("finds scenes by heading and opens them at that scene", () => {
    const [hit] = searchJump(items, "alley");
    expect(hit.label).toBe("2 EXT. ALLEY - NIGHT");
    expect(hit.to).toEqual({ kind: "script", doc, scene: 1 });
  });

  it("puts labels that start with the search first", () => {
    expect(searchJump(items, "props")[0]).toMatchObject({ label: "Props", kind: "Department list" });
    expect(searchJump(items, "call")[0].label).toBe("Call Sheets");
  });

  it("lists pages, not scenes, before anything is typed", () => {
    expect(searchJump(items, "").every((i) => i.kind !== "Scene")).toBe(true);
  });

  it("searches people, gear, comments, and script lines too", () => {
    const records = recordTargets(summary, {
      crew: [{ id: "c", name: "Ana Ruiz", role: "Gaffer", department: "Lighting and grip", phone: "", email: "" }],
      equipment: [{ id: "e", department: "Lighting and grip", name: "Aputure 300d", quantity: "1", vendor: "Rental House" } as never],
      comments: [{ id: "m", target: "pin:x", author: "Sam", text: "Move the lamp left", at: "", resolved: false, mentions: [], parent: null, place: "Shot List", link: '{"kind":"shot_list"}' }],
    });
    const all = [...items, ...records, ...lineTargets(summary, "s1", [{ sid: "a", scene: 1, text: "Rain on the old truck." }], scenes.s1)];
    expect(searchJump(all, "gaffer")[0]).toMatchObject({ label: "Ana Ruiz", to: { kind: "people", tab: "crew" } });
    expect(searchJump(all, "rental")[0].label).toBe("Aputure 300d");
    expect(searchJump(all, "lamp")[0].to).toEqual({ kind: "shot_list" });
    expect(searchJump(all, "truck")[0]).toMatchObject({ kind: "Line · Scene 2", to: { kind: "script", doc, scene: 1 } });
    expect(searchJump(all, "").some((i) => i.kind === "Shot" || i.kind.startsWith("Comment"))).toBe(false);
  });
});
