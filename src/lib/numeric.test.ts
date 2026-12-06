import { describe, expect, it } from "vitest";
import { allowed, clean } from "./numeric";

describe("number fields", () => {
  it("whole numbers take digits only", () => {
    expect(allowed("whole", "12")).toBe(true);
    expect(allowed("whole", "two")).toBe(false);
    expect(allowed("whole", "1.5")).toBe(false);
  });
  it("amounts take currency signs and separators", () => {
    expect(allowed("money", "$1,200.50")).toBe(true);
    expect(allowed("money", "€ 30")).toBe(true);
    expect(allowed("money", "free")).toBe(false);
  });
  it("cleans pasted text", () => {
    expect(clean("whole", "3 lights")).toBe("3");
    expect(clean("money", "about $45")).toBe("$45");
  });
});
