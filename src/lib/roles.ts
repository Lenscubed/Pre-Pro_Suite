// Crew roles and the access each starts with. The list lives in
// crates/prepro-core/src/crew_roles.json, shared with the Rust side
// (Access::for_role), so both agree on what a role means.
import list from "../../crates/prepro-core/src/crew_roles.json";
import type { Access } from "./types";

export interface CrewRole {
  role: string;
  department: string;
  explains: string;
  access: Access;
}

const NONE: Access = { producer: false, script: false, breakdown: false, schedule: false };

export const CREW_ROLES: CrewRole[] = (list as Array<Omit<CrewRole, "access"> & { access: Partial<Access> }>).map((r) => ({
  ...r,
  access: { ...NONE, ...r.access },
}));

export function findRole(role: string): CrewRole | undefined {
  const key = role.trim().toLowerCase();
  return CREW_ROLES.find((r) => r.role.toLowerCase() === key);
}

/** What a role starts with; roles not on the list start as view only. */
export function accessForRole(role: string): Access {
  return { ...(findRole(role)?.access ?? NONE) };
}

export function sameAccess(a: Access, b: Access): boolean {
  return a.producer === b.producer && a.script === b.script && a.breakdown === b.breakdown && a.schedule === b.schedule;
}

/** Plain-English summary, like Access::describe in Rust. */
export function describeAccess(a: Access): string {
  if (a.producer) return "Producer (edits everything)";
  const parts: string[] = [];
  if (a.script) parts.push("the script");
  if (a.breakdown) parts.push("the breakdown and lists");
  if (a.schedule) parts.push("the schedule and call sheets");
  if (!parts.length) return "View only";
  if (parts.length === 1) return `Edits ${parts[0]}`;
  const last = parts.pop();
  return `Edits ${parts.join(", ")} and ${last}`;
}

/** Departments in list order, each with its roles, for grouped pickers. */
export const ROLE_GROUPS: Array<{ department: string; roles: CrewRole[] }> = CREW_ROLES.reduce(
  (groups, r) => {
    const g = groups.find((x) => x.department === r.department);
    if (g) g.roles.push(r);
    else groups.push({ department: r.department, roles: [r] });
    return groups;
  },
  [] as Array<{ department: string; roles: CrewRole[] }>,
);

/** Crew departments, in the order of the role list (cast aside), for pickers. */
export const DEPARTMENTS: string[] = [...new Set(CREW_ROLES.map((r) => r.department).filter((d) => d !== "Cast"))];
