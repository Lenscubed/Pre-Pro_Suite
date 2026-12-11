import { describe, expect, it } from "vitest";
import { matchKey } from "./matchKey";

describe("matchKey", () => {
  it("matches names however the script writes them", () => {
    for (const w of ["JOHN", "John's", "JOHN (V.O.)", "john  ", "JOHN’S"]) expect(matchKey(w)).toBe("john");
    expect(matchKey("Old  Man")).toBe("old man");
  });
});
