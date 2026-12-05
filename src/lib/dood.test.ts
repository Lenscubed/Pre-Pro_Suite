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
