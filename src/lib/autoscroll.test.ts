import { describe, expect, it } from "vitest";
import { needsAutoscroll, speed } from "./autoscroll";

describe("middle-click scrolling", () => {
  it("stays still near the mark and speeds up further away", () => {
    expect(speed(5)).toBe(0);
    expect(speed(-5)).toBe(0);
    expect(speed(60)).toBeGreaterThan(speed(30));
    expect(speed(-60)).toBeLessThan(0);
    expect(speed(5000)).toBe(60);
  });
  it("only runs on Linux's web view", () => {
    expect(needsAutoscroll("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko)")).toBe(true);
    expect(needsAutoscroll("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120 Safari/537.36 Edg/120")).toBe(false);
    expect(needsAutoscroll("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15")).toBe(false);
  });
});
