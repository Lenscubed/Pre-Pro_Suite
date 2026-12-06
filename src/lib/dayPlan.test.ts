import { describe, expect, it } from "vitest";
import { formatDuration, formatTime, parseDuration, parseTime, planDay } from "./dayPlan";
import type { CallTimes, SceneStrip } from "./types";

const strip = (minutes: number | null) => ({ sid: "s", number: "1", minutes }) as unknown as SceneStrip;
const times = (t: Partial<CallTimes>) => ({ crew_call: "", shoot_call: "", lunch: "", wrap: "", weather: "", sunrise: "", sunset: "", notes: "", ...t }) as CallTimes;

describe("day plan", () => {
  it("reads and writes times like the core", () => {
    expect(parseTime("7:30 AM")).toEqual([450, true]);
    expect(parseTime("7pm")).toEqual([1140, true]);
    expect(parseTime("12:15 a.m.")).toEqual([15, true]);
    expect(parseTime("19:05")).toEqual([1145, false]);
    expect(parseTime("lunch")).toBeNull();
    expect(formatTime(450, true)).toBe("7:30 AM");
    expect(formatTime(1145, false)).toBe("19:05");
  });
  it("plans like the core's test", () => {
    const p = planDay(times({ crew_call: "7:00 AM", shoot_call: "8:00 AM" }), [strip(120), strip(180), strip(90)])!;
    expect(p.starts).toEqual(["8:00 AM", "10:00 AM", "1:30 PM"]);
    expect(p.lunch).toBe("1:00 PM");
    expect(p.lunch_before).toBe(2);
    expect(p.wrap).toBe("3:00 PM");
    expect(planDay(times({}), [strip(60)])).toBeNull();
    expect(planDay(times({ crew_call: "7:00" }), [strip(60), strip(null)])).toBeNull();
  });
  it("reads durations people type", () => {
    expect(parseDuration("45")).toBe(45);
    expect(parseDuration("45m")).toBe(45);
    expect(parseDuration("1h")).toBe(60);
    expect(parseDuration("1h30")).toBe(90);
    expect(parseDuration("1:30")).toBe(90);
    expect(parseDuration("")).toBeNull();
    expect(parseDuration("soon")).toBeUndefined();
    expect(formatDuration(90)).toBe("1h 30m");
  });
});
