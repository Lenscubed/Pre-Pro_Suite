// The app's words for things, in one place. Every screen that names these
// pages reads them from here. Pages use the names crews use on set; each
// page's info button explains its name in plain English.
/** Page names, by paperwork key. */
export const PAGE_NAMES: Record<string, string> = {
  script: "Script",
  breakdown: "Breakdown Sheets",
  departments: "Department Lists",
  department: "Department Lists",
  people: "Cast, Crew, and Locations",
  shot_list: "Shot List",
  storyboards: "Storyboards",
  overheads: "Overheads",
  equipment: "Equipment",
  stripboard: "Stripboard",
  day_out_of_days: "Day Out of Days",
  call_sheets: "Call Sheets",
  exhibit_g: "Actor Time Sheets",
  daily_report: "Production Reports",
};

/** A page's name, by paperwork key. */
export function pageName(key: string): string {
  return PAGE_NAMES[key] ?? key;
}

/** Hover text for page lengths like "1 3/8". */
export const PAGES_HELP = "Page length in eighths of a page, the way crews count it: 4/8 is half a page, 1 2/8 is a page and a quarter.";
