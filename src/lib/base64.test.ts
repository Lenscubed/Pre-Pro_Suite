import { describe, expect, it } from "vitest";
import { pickedBytes } from "./base64";

describe("picked file bytes", () => {
  it("reads every shape the app hands over", () => {
    const want = [37, 80, 68, 70];
    expect([...pickedBytes(new Uint8Array(want).buffer)]).toEqual(want);
    expect([...pickedBytes(new Uint8Array([9, ...want]).subarray(1))]).toEqual(want);
    // Linux: a plain list of numbers, which used to become the text "37,80,68,70".
    expect([...pickedBytes(want)]).toEqual(want);
    expect(new TextDecoder().decode(pickedBytes(want))).toBe("%PDF");
  });
});
