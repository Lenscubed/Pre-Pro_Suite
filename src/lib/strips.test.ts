import { describe, expect, it } from "vitest";
import { formatPages, STRIP_KINDS, stripKind } from "./strips";

describe("strips", () => {
  it("colors strips like the PDF does", () => {
    expect(stripKind("INT.", "DAY")).toBe("int_day");
    expect(stripKind("EXT.", "NIGHT")).toBe("ext_night");
    expect(stripKind("EXT./INT.", "DUSK")).toBe("ext_night");
    expect(stripKind(null, null)).toBe("int_day");
    expect(STRIP_KINDS.ext_night.color).toBe("#bfe8c4");
  });
  it("formats page lengths", () => {
    expect(formatPages(1)).toBe("1/8");
    expect(formatPages(8)).toBe("1");
    expect(formatPages(11)).toBe("1 3/8");
  });
});
