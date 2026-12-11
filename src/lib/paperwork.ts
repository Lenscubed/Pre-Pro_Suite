import type { ProTools } from "./types";
import { PAGE_NAMES } from "./words";

// The paperwork Production Home shows, with plain-English explanations for
// first-time crews. `phase` is the roadmap phase that brings the editor.

export interface PaperworkCard {
  key: string;
  title: string;
  explains: string;
  accent: string;
  phase: number;
  /** Opens a working editor (otherwise shows when it arrives). */
  ready?: boolean;
  /** Only shown when this pro tool is turned on (see pro.ts). */
  pro?: string;
  /** Which step of the work it belongs to, on Production Home. */
  stage: StageKey;
}

export type StageKey = "script" | "plan" | "shoot";

/** Production Home in the order the work happens. */
export const STAGES: { key: StageKey; title: string; explains: string }[] = [
  { key: "script", title: "Prepare the Script", explains: "Bring in the script and find what each scene needs." },
  { key: "plan", title: "Plan the Shoot", explains: "Who and where, which shots, and which days." },
  { key: "shoot", title: "Shoot Days", explains: "What everyone gets for the day, and the record after." },
];

export const PAPERWORK: PaperworkCard[] = [
  { key: "script", title: "Script", explains: "Your screenplay. The app spots what each scene needs.", accent: "#0090ff", phase: 1, ready: true, stage: "script" },
  { key: "breakdown", title: PAGE_NAMES.breakdown, explains: "Everything each scene needs, one page per scene.", accent: "#e5484d", phase: 1, ready: true, stage: "script" },
  { key: "departments", title: "Department Lists", explains: "Props, wardrobe, makeup, and more, one list each.", accent: "#8e4ec6", phase: 1, ready: true, stage: "script" },
  { key: "people", title: "Cast, Crew, and Locations", explains: "Actors, crew contacts, and the places you film.", accent: "#ffc53d", phase: 2, ready: true, stage: "plan" },
  { key: "shot_list", title: "Shot List", explains: "Every planned shot: size, angle, movement, and lens.", accent: "#12a594", phase: 2, ready: true, stage: "plan" },
  { key: "storyboards", title: "Storyboards", explains: "Drawings or photos for each shot.", accent: "#e93d82", phase: 4, ready: true, stage: "plan" },
  { key: "overheads", title: PAGE_NAMES.overheads, explains: "Top-down maps of where the camera, lights, and gear go.", accent: "#c2780a", phase: 6, ready: true, stage: "plan" },
  { key: "equipment", title: "Equipment", explains: "Gear each department needs, and where it comes from.", accent: "#3e63dd", phase: 2, ready: true, stage: "plan" },
  { key: "stripboard", title: PAGE_NAMES.stripboard, explains: "Drag scenes into shoot days.", accent: "#f76b15", phase: 2, ready: true, stage: "plan" },
  { key: "day_out_of_days", title: PAGE_NAMES.day_out_of_days, explains: "Which days each actor works.", accent: "#d6409f", phase: 4, ready: true, pro: "day_out_of_days", stage: "plan" },
  { key: "call_sheets", title: "Call Sheets", explains: "Where everyone needs to be, and when, each day.", accent: "#46a758", phase: 2, ready: true, stage: "shoot" },
  { key: "exhibit_g", title: "Actor Time Sheets", explains: "Actors' real times, meals, and meal penalties.", accent: "#8e4ec6", phase: 6, ready: true, pro: "union_paperwork", stage: "shoot" },
  { key: "daily_report", title: "Production Reports", explains: "What got shot each day, with real times and notes.", accent: "#12a594", phase: 5, ready: true, pro: "daily_report", stage: "shoot" },
];

/** Whether Production Home and the jump list show this card. */
export function shown(card: PaperworkCard, pro: ProTools): boolean {
  if (!card.ready) return false;
  if (card.pro && !(pro.enabled && pro.features.includes(card.pro))) return false;
  return !(pro.hidden ?? []).includes(card.key);
}

export interface NextStep {
  title: string;
  detail: string;
  done: boolean;
}

export function nextSteps(elementTotal: number, scripts: number, shootDays = 0, sentDays = 0, shared = false): NextStep[] {
  return [
    { title: "Create your project", detail: "Done. Everything lives in one folder you can back up or copy.", done: true },
    {
      title: "Add your script",
      detail: scripts ? "Imported. Open it from the Script card to keep writing." : "Import a script (Final Draft, Fountain, PDF, or Word) from the Script card.",
      done: scripts > 0,
    },
    {
      title: "Confirm the breakdown",
      detail: "Open the script and press Review: accept or reject each suggested tag with the keyboard.",
      done: scripts > 0 && elementTotal > 0,
    },
    {
      title: "Build your catalog",
      detail:
        elementTotal > 0
          ? `${elementTotal} element${elementTotal === 1 ? "" : "s"} so far. Add more by hand any time.`
          : "Add props, costumes, and other elements by hand below.",
      done: elementTotal > 0,
    },
    {
      title: "Schedule your shoot",
      detail: shootDays
        ? `${shootDays} shoot day${shootDays === 1 ? "" : "s"} planned. Keep dragging scenes onto days on the Stripboard.`
        : "Open the Stripboard, add shoot days, and drag scenes onto them.",
      done: shootDays > 0,
    },
    !shared ? {
      // Working alone: call sheets are saved as PDFs to share, not sent through the app.
      title: "Make call sheets",
      detail: shootDays
        ? "Each shoot day has a call sheet. Add call times, then save it as a PDF to share."
        : "Each shoot day gets a call sheet once it's on the Stripboard.",
      done: shootDays > 0,
    } : {
      title: "Send call sheets",
      detail: !shootDays
        ? "Each shoot day gets a call sheet once it's on the Stripboard."
        : sentDays >= shootDays
          ? "Every shoot day's call sheet is sent. Send again after changes."
          : `${sentDays} of ${shootDays} sent. Add call times on Call Sheets, then press Send out.`,
      done: shootDays > 0 && sentDays >= shootDays,
    },
  ];
}
