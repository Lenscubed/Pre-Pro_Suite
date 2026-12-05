// The paperwork Production Home shows, with plain-English explanations for
// first-time crews. `phase` is the roadmap phase that brings the editor.

export interface PaperworkCard {
  key: string;
  title: string;
  explains: string;
  accent: string;
  phase: number;
}

export const PAPERWORK: PaperworkCard[] = [
  { key: "script", title: "Script", explains: "Your screenplay. Import it and the app finds the props, cast and more for you to confirm.", accent: "#0090ff", phase: 1 },
  { key: "breakdown", title: "Breakdown sheets", explains: "One page per scene listing everything it needs, color-coded by department.", accent: "#e5484d", phase: 1 },
  { key: "departments", title: "Department lists", explains: "Props, wardrobe, makeup and more, each as its own list that updates from the script.", accent: "#8e4ec6", phase: 1 },
  { key: "stripboard", title: "Stripboard", explains: "Drag colored scene strips into shoot days to build the shooting schedule.", accent: "#f76b15", phase: 2 },
  { key: "shot_list", title: "Shot list", explains: "Every planned shot per scene: size, angle, movement and lens.", accent: "#12a594", phase: 2 },
  { key: "equipment", title: "Equipment", explains: "Gear each department needs, with quantities, vendors and rental dates.", accent: "#3e63dd", phase: 2 },
  { key: "call_sheets", title: "Call sheets", explains: "Tells everyone where to be and when, for one shoot day.", accent: "#46a758", phase: 2 },
  { key: "storyboards", title: "Storyboards", explains: "Drawings or photos for each shot, linked to the shot list.", accent: "#e93d82", phase: 4 },
];

export interface NextStep {
  title: string;
  detail: string;
  done: boolean;
}

export function nextSteps(elementTotal: number): NextStep[] {
  return [
    { title: "Create your project", detail: "Done. Everything lives in one folder you can back up or copy.", done: true },
    { title: "Add your script", detail: "Import a Fountain or Final Draft file. Coming in the next update.", done: false },
    { title: "Confirm the breakdown", detail: "Accept or reject the tags the app suggests in each scene.", done: false },
    {
      title: "Build your catalog",
      detail:
        elementTotal > 0
          ? `${elementTotal} element${elementTotal === 1 ? "" : "s"} so far. Add more by hand any time.`
          : "Add props, costumes and other elements by hand below.",
      done: elementTotal > 0,
    },
    { title: "Schedule and send call sheets", detail: "Arrives with the stripboard.", done: false },
  ];
}
