// Day out of days codes, the same rules as crates/prepro-core/src/dood.rs:
// SW start work, W work, WF work finish, SWF one day, H hold, T travel,
// D drop (days after are empty) and PW / PWF pick up work.
import type { DoodMark } from "./types";

export const MARK_CODE: Record<DoodMark, string> = { travel: "T", hold: "H", drop: "D" };
export const WORK_CODES = ["SW", "W", "WF", "SWF", "PW", "PWF"];

export const CODE_NAMES: Record<string, string> = {
  SW: "Start work", W: "Work", WF: "Work finish", SWF: "Works one day", PW: "Pick up work",
  PWF: "Pick up work, finish", H: "Hold (paid, not shooting)", T: "Travel", D: "Drop (released until needed again)",
};

export function doodCodes(work: boolean[], marks: Array<DoodMark | null>): string[] {
  const n = work.length;
  const first = work.indexOf(true);
  const last = work.lastIndexOf(true);
  if (first < 0) return marks.map((m) => (m === "travel" ? "T" : ""));
  let dropped = false;
  const out: string[] = [];
  for (let i = 0; i < n; i++) {
    const mark = marks[i];
    if (work[i]) {
      const picked = dropped;
      dropped = false;
      if (i === first) out.push(i === last ? "SWF" : "SW");
      else if (i === last) out.push(picked ? "PWF" : "WF");
      else out.push(picked ? "PW" : "W");
    } else if (mark === "travel") out.push("T");
    else if (i > first && i < last) {
      if (mark === "drop") {
        dropped = true;
        out.push("D");
      } else out.push(dropped ? "" : "H");
    } else out.push(mark === "hold" ? "H" : "");
  }
  return out;
}
