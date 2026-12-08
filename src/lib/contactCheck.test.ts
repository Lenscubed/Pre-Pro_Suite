import { describe, expect, it } from "vitest";
import { contactWarning } from "./contactCheck";

describe("contactWarning", () => {
  it("accepts usual phone numbers", () => {
    for (const p of ["555-0101", "(503) 555-0199", "+44 20 7946 0958", "503.555.0199 ext. 12", "555 0101 x3"]) expect(contactWarning("phone", p)).toBe("");
  });
  it("flags things that aren't phone numbers", () => {
    expect(contactWarning("phone", "ask at desk")).not.toBe("");
    expect(contactWarning("phone", "555")).toMatch(/short/);
    expect(contactWarning("phone", "1234567890123456789")).toMatch(/long/);
  });
  it("checks emails loosely", () => {
    expect(contactWarning("email", "sam@example.com")).toBe("");
    expect(contactWarning("email", "sam@example")).not.toBe("");
    expect(contactWarning("email", "sam example.com")).not.toBe("");
  });
  it("is fine with empty fields", () => {
    expect(contactWarning("phone", " ")).toBe("");
    expect(contactWarning("email", "")).toBe("");
  });
});
