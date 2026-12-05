import { beforeEach, describe, expect, it } from "vitest";
import { mock } from "./mock";

describe("browser mock mirrors the core's rules", () => {
  beforeEach(() => {
    mock.close_project();
    mock.create_project({ path: "/tmp/Short", title: " Short " });
  });

  it("creates a project with the full palette", () => {
    const s = mock.project_summary();
    expect(s.title).toBe("Short");
    expect(s.categories).toHaveLength(12);
    expect(s.documents[0].kind).toBe("catalog");
  });

  it("adds, counts, searches and removes elements", () => {
    const gun = mock.add_element({ category: "props", name: "Revolver", notes: "" });
    mock.add_element({ category: "props", name: "lantern", notes: "" });
    expect(mock.project_summary().categories.find((c) => c.category.id === "props")?.count).toBe(2);
    expect(mock.list_elements().map((e) => e.name)).toEqual(["lantern", "Revolver"]);
    expect(mock.search_elements({ text: "REV" })).toHaveLength(1);
    mock.remove_element({ id: gun.id });
    expect(mock.project_summary().element_total).toBe(1);
  });

  it("rejects blank names and unknown categories", () => {
    expect(() => mock.add_element({ category: "props", name: "  ", notes: "" })).toThrow();
    expect(() => mock.add_element({ category: "dialogue", name: "x", notes: "" })).toThrow();
  });
});
