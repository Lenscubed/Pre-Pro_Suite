import { describe, expect, it } from "vitest";
import { compareEpisodes, formatPages, sceneNum, STRIP_KINDS, stripKind } from "./strips";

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

describe("episodes", () => {
  it("sorts episode numbers like the core and labels scenes", () => {
    const v = ["10", "", "2", "101", "1b", "1a", "Pilot"].sort(compareEpisodes);
    expect(v).toEqual(["1a", "1b", "2", "10", "101", "Pilot", ""]);
    expect(sceneNum({ number: "12", episode: "101" })).toBe("101/12");
    expect(sceneNum({ number: "12", episode: null })).toBe("12");
  });
});
