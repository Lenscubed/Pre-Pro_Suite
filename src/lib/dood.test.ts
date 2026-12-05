import { describe, expect, it } from "vitest";
import { doodCodes } from "./dood";

const w = (s: string) => [...s].map((c) => c === "w");

describe("day out of days codes", () => {
  it("match the core's rules", () => {
    const none = Array(6).fill(null);
    expect(doodCodes(w("-w--w-"), none)).toEqual(["", "SW", "H", "H", "WF", ""]);
    expect(doodCodes(w("--w---"), none)).toEqual(["", "", "SWF", "", "", ""]);
    expect(doodCodes(w("ww-w-w"), none)).toEqual(["SW", "W", "H", "W", "H", "WF"]);
    expect(doodCodes(w("-w--ww"), ["travel", null, "drop", null, null, "hold"])).toEqual(["T", "SW", "D", "", "PW", "WF"]);
    expect(doodCodes(w("-w-w--"), [null, null, null, null, null, "hold"])).toEqual(["", "SW", "H", "WF", "", "H"]);
  });
});

import { formatMoney, parseMoney, rowTotal } from "./money";

describe("equipment money", () => {
  it("matches the core", () => {
    expect(parseMoney("$1,200.5")).toBe(120050);
    expect(parseMoney("free")).toBeNull();
    expect(formatMoney(123456789)).toBe("1,234,567.89");
    expect(rowTotal("45", "day", "2", "", 3)).toBe(27000);
    expect(rowTotal("100", "week", "", "", 8)).toBe(20000);
    expect(rowTotal("100", "flat", "3", "", null)).toBe(30000);
    expect(rowTotal("", "day", "1", "$80", null)).toBe(8000);
  });
});

import { parseTime } from "./rest";

describe("typed times", () => {
  it("match the core", () => {
    expect(parseTime("7")).toBe(420);
    expect(parseTime("7am")).toBe(420);
    expect(parseTime("7:30 PM")).toBe(19 * 60 + 30);
    expect(parseTime("12:15 a.m.")).toBe(15);
    expect(parseTime("19:30")).toBe(19 * 60 + 30);
    expect(parseTime("noon")).toBe(720);
    expect(parseTime("13pm")).toBeNull();
    expect(parseTime("after lunch")).toBeNull();
  });
});
