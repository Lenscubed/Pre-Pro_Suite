import { describe, expect, it } from "vitest";
import { tidyName } from "./tidyName";

describe("tidyName", () => {
  it("matches the core", () => {
    expect(tidyName("cast", "MARA")).toBe("Mara");
    expect(tidyName("cast", "OLD  MAN")).toBe("Old Man");
    expect(tidyName("cast", "O'BRIEN")).toBe("O'Brien");
    expect(tidyName("cast", "MARY-KATE")).toBe("Mary-Kate");
    expect(tidyName("cast", "McCOY")).toBe("McCOY");
    expect(tidyName("props", "REVOLVER")).toBe("Revolver");
    expect(tidyName("props", "red COAT")).toBe("Red coat");
    expect(tidyName("props", "Mara's iPhone")).toBe("Mara's iPhone");
    expect(tidyName("wardrobe", "MARA'S coat")).toBe("Mara's coat");
  });
});
