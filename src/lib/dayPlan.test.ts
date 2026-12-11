import { describe, expect, it } from "vitest";
import { autoCalls, formatDuration, formatTime, normalizeTime, parseDuration, parseTime, planDay } from "./dayPlan";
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
    const t = times({ crew_call: "7:00 AM", shoot_call: "8:00 AM" });
    let p = planDay(t, [strip(120), strip(180), strip(90)])!;
    expect(p.starts).toEqual(["8:00 AM", "10:20 AM", "2:10 PM"]);
    expect(p.lunch).toBe("1:20 PM");
    expect(p.lunch_before).toBe(2);
    expect(p.end).toBe("3:40 PM");
    expect(p.wrap).toBe("4:10 PM");
    p = planDay(t, [strip(60), strip(60), strip(60)], [["Lunch", 1], ["Company move", 2]])!;
    expect([p.lunch_before, p.lunch]).toEqual([1, "9:00 AM"]);
    expect(p.banner_times).toEqual(["9:00 AM", "10:50 AM"]);
    expect(p.starts[2]).toBe("11:40 AM");
    const onlyCrew = times({ crew_call: "7:00 AM", setup: "0" });
    expect(planDay(onlyCrew, [strip(60), strip(60)])!.starts).toEqual(["8:00 AM", "9:00 AM"]);
    expect(autoCalls(onlyCrew).shoot_call).toBe("8:00 AM");
    expect(autoCalls(times({ shoot_call: "8:30 AM", prep: "45" })).crew_call).toBe("7:45 AM");
    expect(autoCalls(t)).toEqual({ crew_call: "", shoot_call: "" });
    expect(planDay(times({}), [strip(60)])).toBeNull();
    expect(planDay(times({ crew_call: "7:00" }), [strip(60), strip(null)])).toBeNull();
  });
  it("writes typed times one way", () => {
    expect(normalizeTime("7")).toBe("7:00 AM");
    expect(normalizeTime("7a")).toBe("7:00 AM");
    expect(normalizeTime("7p")).toBe("7:00 PM");
    expect(normalizeTime("0700")).toBe("7:00 AM");
    expect(normalizeTime("730")).toBe("7:30 AM");
    expect(normalizeTime("19:30")).toBe("7:30 PM");
    expect(normalizeTime("7:30 pm")).toBe("7:30 PM");
    expect(normalizeTime("1")).toBe("1:00 PM");
    expect(normalizeTime("12")).toBe("12:00 PM");
    expect(normalizeTime("")).toBe("");
    expect(normalizeTime("soon")).toBeNull();
    expect(normalizeTime("25:00")).toBeNull();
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
