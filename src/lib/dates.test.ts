import { describe, expect, it } from "vitest";
import { addDays, fromIso, monthGrid, toIso } from "./dates";

describe("dates", () => {
  it("round-trips local days", () => {
    expect(toIso(fromIso("2027-03-01")!)).toBe("2027-03-01");
    expect(fromIso("")).toBeNull();
    expect(fromIso("2027-02-30")).toBeNull();
    expect(toIso(addDays(fromIso("2027-02-28")!, 1))).toBe("2027-03-01");
  });
  it("lays a month out in whole weeks, Sunday first", () => {
    const weeks = monthGrid(2027, 2); // March 2027 starts on a Monday
    expect(toIso(weeks[0][0])).toBe("2027-02-28");
    expect(weeks.every((w) => w.length === 7)).toBe(true);
    expect(toIso(weeks.at(-1)!.at(-1)!)).toBe("2027-04-03");
  });
});
