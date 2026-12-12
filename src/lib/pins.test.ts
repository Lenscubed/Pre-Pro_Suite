import { describe, expect, it } from "vitest";
import { legacyPinKey, numberPins, pageSurface, parseSpot, spotIn, spotTarget } from "./pins";

describe("position pins", () => {
  it("round-trips a spot through its target", () => {
    const t = spotTarget({ surface: "frame:abc", x: 0.62, y: 0.4 });
    expect(t).toBe("pin:frame:abc@0.6200,0.4000");
    expect(parseSpot(t)).toEqual({ surface: "frame:abc", x: 0.62, y: 0.4 });
  });

  it("keeps spots on the surface", () => {
    expect(parseSpot(spotTarget({ surface: "page:stripboard", x: -2, y: 7 }))).toEqual({ surface: "page:stripboard", x: 0, y: 1 });
    expect(spotIn({ left: 100, top: 50, width: 200, height: 100 }, 150, 100)).toEqual({ x: 0.25, y: 0.5 });
    expect(spotIn({ left: 0, top: 0, width: 0, height: 0 }, 5, 5)).toEqual({ x: 0, y: 0 });
  });

  it("tells older pins apart", () => {
    expect(parseSpot("pin:strip:abc")).toBeNull();
    expect(legacyPinKey("pin:strip:abc")).toBe("strip:abc");
    expect(legacyPinKey("pin:page:x@0.1,0.2")).toBeNull();
    expect(legacyPinKey("scene:abc")).toBeNull();
    expect(parseSpot("pin:@0.1,0.2")).toBeNull();
    expect(parseSpot("pin:page:x@a,b")).toBeNull();
  });

  it("names page surfaces without the scene", () => {
    expect(pageSurface(null)).toBe("page:home");
    expect(pageSurface({ kind: "stripboard" })).toBe("page:stripboard");
    expect(pageSurface({ kind: "script", doc: { id: "d1" } })).toBe("page:script:d1");
    expect(pageSurface({ kind: "people", tab: "crew" })).toBe("page:people:crew");
  });

  it("numbers open pins on screen, oldest first", () => {
    const n = numberPins(
      [
        { target: "pin:p@0.5,0.5", at: "2026-01-02", resolved: false },
        { target: "pin:p@0.1,0.1", at: "2026-01-01", resolved: false },
        { target: "pin:p@0.1,0.1", at: "2026-01-03", resolved: false, parent: "x" },
        { target: "pin:p@0.9,0.9", at: "2026-01-01", resolved: true },
        { target: "pin:q@0.2,0.2", at: "2026-01-01", resolved: false },
        { target: "general:stripboard", at: "2026-01-01", resolved: false },
      ],
      (t) => t.startsWith("pin:p@"),
    );
    expect(n).toEqual({ "pin:p@0.1,0.1": 1, "pin:p@0.5,0.5": 2 });
  });

  it("keeps a page pin's anchor", () => {
    const t = spotTarget({ surface: "page:stripboard", x: 0.5, y: 0.3, anchor: { path: [2, 0, 5], x: 0.25, y: 0.6 } });
    expect(t).toBe("pin:page:stripboard@0.5000,0.3000;2.0.5:0.2500:0.6000");
    expect(parseSpot(t)).toEqual({ surface: "page:stripboard", x: 0.5, y: 0.3, anchor: { path: [2, 0, 5], x: 0.25, y: 0.6 } });
    expect(parseSpot("pin:page:x@0.1,0.2;bad")).toEqual({ surface: "page:x", x: 0.1, y: 0.2 });
  });
});
