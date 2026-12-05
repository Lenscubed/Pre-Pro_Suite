import { describe, expect, it } from "vitest";
import { accessForRole, CREW_ROLES, describeAccess } from "./roles";

describe("crew roles", () => {
  it("match Access::for_role in the core", () => {
    expect(accessForRole("producer").producer).toBe(true);
    expect(accessForRole(" 2nd Assistant Director ")).toEqual({ producer: false, script: false, breakdown: false, schedule: true });
    expect(describeAccess(accessForRole("Gaffer"))).toBe("View only");
    expect(describeAccess(accessForRole("Dolly wrangler"))).toBe("View only");
    expect(CREW_ROLES.filter((r) => r.access.producer)).toHaveLength(1);
  });
});
