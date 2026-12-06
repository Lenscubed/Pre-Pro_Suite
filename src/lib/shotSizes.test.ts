import { describe, expect, it } from "vitest";
import { fullSize, shortSize } from "./shotSizes";

describe("shot sizes", () => {
  it("shortens like the core", () => {
    expect(shortSize("Close-up")).toBe("CU");
    expect(shortSize("wide")).toBe("WS");
    expect(shortSize("Wide shot")).toBe("WS");
    expect(shortSize("mcu")).toBe("MCU");
    expect(shortSize("Cowboy")).toBe("Cowboy");
    expect(fullSize("CU")).toBe("Close-up");
  });
});
