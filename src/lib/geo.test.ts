import { describe, expect, it } from "vitest";
import { mapLink, parsePosition, positionFromLink, sunTimes, sunUtc, utcOffset } from "./geo";
import type { Location } from "./types";

describe("geo", () => {
  it("reads positions and links like the core", () => {
    expect(parsePosition("45.5231, -122.6765")).toEqual({ lat: 45.5231, lon: -122.6765 });
    expect(parsePosition("12 Elm St, Portland")).toBeNull();
    const at = (l: string) => positionFromLink(l);
    expect(at("https://www.google.com/maps/place/Diner/@45.52,-122.68,17z/data=x")).toEqual({ lat: 45.52, lon: -122.68 });
    expect(at("https://maps.google.com/?q=45.52,-122.68")).toEqual({ lat: 45.52, lon: -122.68 });
    expect(at("https://www.openstreetmap.org/#map=15/51.5/-0.12")).toEqual({ lat: 51.5, lon: -0.12 });
    expect(at("https://maps.apple.com/?ll=45.52,-122.68&q=Diner")).toEqual({ lat: 45.52, lon: -122.68 });
    expect(at("geo:45.52,-122.68")).toEqual({ lat: 45.52, lon: -122.68 });
    expect(at("https://maps.app.goo.gl/abc123")).toBeNull();
    expect(at(mapLink({ lat: 45.52, lon: -122.68 }))).toEqual({ lat: 45.52, lon: -122.68 });
  });
  it("works out sunrise and sunset", () => {
    const ny = { lat: 40.7128, lon: -74.006 };
    const [rise, set] = sunUtc("2024-06-21", ny)!;
    const off = utcOffset("2024-06-21", "America/New_York", ny);
    expect(off).toBe(-240);
    expect(Math.abs(rise + off - 325)).toBeLessThanOrEqual(2);
    expect(Math.abs(set + off - 1231)).toBeLessThanOrEqual(2);
    expect(utcOffset("2027-01-04", "America/Los_Angeles", { lat: 45.5, lon: -122.7 })).toBe(-480);
    expect(sunUtc("2024-06-21", { lat: 78.2, lon: 15.6 })).toBeNull();
    const loc = { set: "KITCHEN", position: "", map_link: "https://maps.google.com/?q=45.5231,-122.6765" } as Location;
    const sun = sunTimes("2027-01-04", "America/Los_Angeles", [loc], "7:00 AM", "")!;
    expect(sun.set).toBe("KITCHEN");
    expect(sun.sunrise).toMatch(/^7:5\d AM$/);
    expect(sunTimes("2027-01-04", "", [loc], "07:00", "")!.sunrise).toMatch(/^07:5\d$/);
  });
});

describe("time zone choices", () => {
  it("lists zones by region with their offset", async () => {
    const { timeZoneOptions, offsetLabel } = await import("./geo");
    const winter = new Date("2026-01-15T12:00:00Z");
    expect(offsetLabel("America/Los_Angeles", winter)).toBe("UTC−8");
    expect(offsetLabel("Asia/Kolkata", winter)).toBe("UTC+5:30");
    expect(offsetLabel("UTC", winter)).toBe("UTC");
    const la = timeZoneOptions(winter).find((o) => o.value === "America/Los_Angeles");
    expect(la).toEqual({ value: "America/Los_Angeles", label: "Los Angeles (UTC−8)", group: "America" });
  });
});
