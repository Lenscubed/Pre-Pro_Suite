import type { ProTools } from "./types";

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
}

export const PAPERWORK: PaperworkCard[] = [
  { key: "script", title: "Script", explains: "Your screenplay. Import it and the app finds the props, cast, and more for you to review.", accent: "#0090ff", phase: 1, ready: true },
  { key: "breakdown", title: "Breakdown Sheets", explains: "One page per scene listing everything it needs, color-coded by department.", accent: "#e5484d", phase: 1, ready: true },
  { key: "departments", title: "Department Lists", explains: "Props, wardrobe, makeup, and more, each as its own list that updates from the script.", accent: "#8e4ec6", phase: 1, ready: true },
  { key: "people", title: "Cast, Crew, and Locations", explains: "Actors, crew contacts, and the real places you film, for call sheets.", accent: "#ffc53d", phase: 2, ready: true },
  { key: "shot_list", title: "Shot List", explains: "Every planned shot per scene: size, angle, movement, and lens.", accent: "#12a594", phase: 2, ready: true },
  { key: "storyboards", title: "Storyboards", explains: "Drawings or photos for each shot, linked to the shot list.", accent: "#e93d82", phase: 4, ready: true },
  { key: "overheads", title: "Overheads", explains: "Top-down plans of each setup: where the camera, lights, grip gear, and sound go.", accent: "#c2780a", phase: 6, ready: true },
  { key: "equipment", title: "Equipment", explains: "Gear each department needs, with quantities, vendors, and rental dates.", accent: "#3e63dd", phase: 2, ready: true },
  { key: "stripboard", title: "Stripboard", explains: "Drag colored scene strips into shoot days to build the shooting schedule.", accent: "#f76b15", phase: 2, ready: true },
  { key: "day_out_of_days", title: "Day Out of Days", explains: "Which shoot days each actor works, travels, or is on hold. Fills in from the stripboard.", accent: "#d6409f", phase: 4, ready: true, pro: "day_out_of_days" },
  { key: "call_sheets", title: "Call Sheets", explains: "Tells everyone where to be and when, one for each shoot day.", accent: "#46a758", phase: 2, ready: true },
  { key: "exhibit_g", title: "Actor Time Sheets", explains: "Each actor's real times on a shoot day, meal breaks, and meal penalties, for union shoots.", accent: "#8e4ec6", phase: 6, ready: true, pro: "union_paperwork" },
  { key: "daily_report", title: "Production Reports", explains: "The end-of-day record of each shoot day: what got shot, actual times, delays, and notes.", accent: "#12a594", phase: 5, ready: true, pro: "daily_report" },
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

export function nextSteps(elementTotal: number, scripts: number, shootDays = 0, sentDays = 0): NextStep[] {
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
    {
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
