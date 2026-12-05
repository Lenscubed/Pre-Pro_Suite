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

  it("keeps comments like the core: mentions, resolving, counts", () => {
    mock.add_crew({ patch: { name: "Ana Ruiz" } });
    const list = mock.add_comment({ target: "scene:abc", author: "Jo", text: "  @ana ruiz warmer light?  " });
    expect(list[0].text).toBe("@ana ruiz warmer light?");
    expect(list[0].mentions).toEqual(["Ana Ruiz"]);
    mock.add_comment({ target: "day:1", author: " ", text: "Rain plan?" });
    expect(mock.comments({}).find((c) => c.target === "day:1")?.author).toBe("Someone");
    expect(mock.comment_counts()["scene:abc"]).toBe(1);
    mock.resolve_comment({ id: list[0].id, resolved: true });
    expect(mock.comment_counts()["scene:abc"]).toBeUndefined();
    expect(() => mock.add_comment({ target: "nonsense", author: "Jo", text: "x" })).toThrow();
    expect(() => mock.add_comment({ target: "scene:abc", author: "Jo", text: "  " })).toThrow();
    mock.remove_comment({ id: list[0].id });
    expect(mock.comments({ target: "scene:abc" })).toHaveLength(0);
  });
});
