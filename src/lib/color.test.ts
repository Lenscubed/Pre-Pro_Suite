import { describe, expect, it } from "vitest";
import { contrast, luminance, parseHex, patternFor, textOn, withAlpha } from "./color";
import { DEFAULT_PALETTE } from "./mock";

describe("color helpers", () => {
  it("parses hex and computes luminance", () => {
    expect(parseHex("#ff8000")).toEqual([255, 128, 0]);
    expect(luminance("#000000")).toBe(0);
    expect(luminance("#ffffff")).toBeCloseTo(1);
    expect(() => parseHex("red")).toThrow();
  });

  it("computes WCAG contrast", () => {
    expect(contrast("#000000", "#ffffff")).toBeCloseTo(21);
    expect(contrast("#777777", "#777777")).toBe(1);
  });

  it("picks readable text on every default category color", () => {
    for (const c of DEFAULT_PALETTE) {
      const ink = textOn(c.color);
      // WCAG AA for large/bold UI text is 3:1; chips use bold text.
      expect(contrast(c.color, ink), `${c.label} on ${c.color}`).toBeGreaterThanOrEqual(3);
    }
    expect(textOn("#ffc53d")).toBe("#1c2024"); // yellow gets dark text
  });

  it("formats alpha and cycles patterns", () => {
    expect(withAlpha("#0090ff", 0.25)).toBe("rgba(0, 144, 255, 0.25)");
    expect(patternFor(0)).toBe("none");
    expect(patternFor(8)).toBe(patternFor(0));
  });
});
