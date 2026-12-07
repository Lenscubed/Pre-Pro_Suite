import { describe, expect, it } from "vitest";
import { autoSky, makeThing, newStage, readStage, shotAngle, shotSize, type Stage } from "./blocking";

function withPerson(dist: number, lens = 35): Stage {
  const s = newStage();
  s.camera = { ...s.camera, x: 0, z: dist, lens, height: 1.6, tilt: 0 };
  s.things.push(makeThing("person", s, { x: 0, z: 0 }, "MARA"));
  return s;
}

describe("blocking", () => {
  it("measures shot size from how much of the person fills the frame", () => {
    expect(shotSize(newStage())).toBe("");
    expect(shotSize(withPerson(20))).toBe("WS");
    expect(shotSize(withPerson(5))).toBe("FS");
    expect(shotSize(withPerson(2.2))).toBe("MS");
    expect(shotSize(withPerson(1.2, 50))).toBe("CU");
    expect(shotSize(withPerson(80))).toBe("EWS");
  });

  it("ignores people behind the camera or out of frame", () => {
    const s = withPerson(3);
    s.camera.pan = 180;
    expect(shotSize(s)).toBe("");
  });

  it("calls two people side by side a two shot", () => {
    const s = withPerson(4);
    s.things.push(makeThing("person", s, { x: 0.8, z: 0 }, "HALE"));
    expect(shotSize(s)).toBe("2S");
  });

  it("names the angle", () => {
    const s = withPerson(3);
    expect(shotAngle(s)).toBe("Eye level");
    s.camera.height = 0.4;
    expect(shotAngle(s)).toBe("Low angle");
    s.camera.height = 3;
    s.camera.tilt = -20;
    expect(shotAngle(s)).toBe("High angle");
    s.camera.tilt = -80;
    expect(shotAngle(s)).toBe("Overhead");
    s.camera.roll = 15;
    expect(shotAngle(s)).toBe("Dutch angle");
  });

  it("reads saved stages and survives damaged ones", () => {
    const s = withPerson(3);
    s.names = true;
    expect(readStage(JSON.stringify(s))).toEqual(s);
    expect(readStage("nope").things).toEqual([]);
    expect(readStage('{"things":[{"kind":"dragon"}]}').things).toEqual([]);
  });
});

describe("sky", () => {
  it("follows the time of day and the weather", () => {
    expect(autoSky("NIGHT")).toBe("night");
    expect(autoSky("DAY")).toBe("day");
    expect(autoSky("DAY", "Rain likely, 12°C")).toBe("overcast");
    expect(autoSky("CONTINUOUS")).toBe("");
    expect(readStage('{"things":[],"sky":"<b>"}').sky).toBe("");
    expect(readStage('{"things":[],"sky":"dusk"}').sky).toBe("dusk");
  });
});
