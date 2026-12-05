import { describe, expect, it } from "vitest";
import { insertSceneNumber, schema, BLOCKS, NEXT_BLOCK, TAB_CYCLE } from "./screenplay";

describe("screenplay schema", () => {
  it("has every block type and the tag mark", () => {
    for (const b of BLOCKS) expect(schema.nodes[b]).toBeDefined();
    expect(schema.marks.tag.spec.attrs).toHaveProperty("element");
  });

  it("tab cycles through every block type", () => {
    const seen = new Set<string>();
    let b: (typeof BLOCKS)[number] = "action";
    for (let i = 0; i < BLOCKS.length; i++) {
      seen.add(b);
      b = TAB_CYCLE[b];
    }
    expect(seen.size).toBe(BLOCKS.length);
    expect(NEXT_BLOCK.character).toBe("dialogue");
  });

  it("numbers inserted scenes without renumbering", () => {
    expect(insertSceneNumber("12", "13", new Set(["12", "13"]))).toBe("12A");
    expect(insertSceneNumber("12", "13", new Set(["12", "12A", "13"]))).toBe("12B");
    expect(insertSceneNumber("7", null, new Set(["7"]))).toBe("8");
    expect(insertSceneNumber(null, "1", new Set(["1"]))).toBe("A1");
    expect(insertSceneNumber(null, null, new Set())).toBe("1");
  });
});
