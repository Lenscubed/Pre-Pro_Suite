import { describe, expect, it } from "vitest";
import { mealPenalties } from "./mealPenalties";

const h = (h: number, m = 0) => h * 60 + m;

describe("meal penalties", () => {
  it("matches the core's rule", () => {
    expect(mealPenalties(h(7), [[h(12, 30), h(13)]], h(18))).toBe(0);
    expect(mealPenalties(h(7), [[h(13, 31), h(14, 1)]], null)).toBe(2);
    expect(mealPenalties(h(7), [], h(14))).toBe(2);
    expect(mealPenalties(h(7), [[h(12), h(12, 20)]], h(13, 30))).toBe(1);
    expect(mealPenalties(h(18), [[h(23, 30), h(0)]], h(6, 30))).toBe(1);
  });
});
