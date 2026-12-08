// The app's words for things, in one place. Plain names come first; the
// film-set term follows in small type, with a hover that explains it once.
// Every screen that names these pages reads them from here. With the
// "Use film terms" setting, the film term leads and the plain name follows.
import { prefs } from "./prefs.svelte";

export interface FilmTerm {
  /** What crews call it. */
  term: string;
  /** One plain sentence. */
  explains: string;
}

/** Page names, by paperwork key. */
export const PAGE_NAMES: Record<string, string> = {
  script: "Script",
  breakdown: "Scene Needs",
  departments: "Department Lists",
  department: "Department Lists",
  people: "Cast, Crew, and Locations",
  shot_list: "Shot List",
  storyboards: "Storyboards",
  overheads: "Floor Plans",
  equipment: "Equipment",
  stripboard: "Shooting Schedule",
  day_out_of_days: "Actor Schedule",
  call_sheets: "Call Sheets",
  exhibit_g: "Actor Time Sheets",
  daily_report: "Production Reports",
};

/** The film term behind a plain page name, where they differ. */
export const FILM_TERMS: Record<string, FilmTerm> = {
  breakdown: { term: "Breakdown Sheets", explains: "Film crews call this the breakdown: one sheet per scene listing everything it needs." },
  overheads: { term: "Overheads", explains: "Film crews call these overheads: a top-down map of one setup." },
  stripboard: { term: "Stripboard", explains: "Film crews call this the stripboard: one colored strip per scene, dragged into shoot days." },
  day_out_of_days: { term: "Day Out of Days", explains: "Film crews call this the Day Out of Days: a grid of which days each actor works." },
  exhibit_g: { term: "Exhibit G", explains: "Union shoots call this sign-in sheet Exhibit G." },
};

/** Hover text for page lengths like "1 3/8". */
export const PAGES_HELP = "Page length in eighths of a page, the way crews count it: 4/8 is half a page, 1 2/8 is a page and a quarter.";

/** The name a page goes by, following the "Use film terms" setting. */
export function pageName(key: string): string {
  const term = FILM_TERMS[key];
  return prefs.filmTerms && term ? term.term : (PAGE_NAMES[key] ?? key);
}

/** The other name, shown small beside it: the film term, or with the setting on, the plain one. */
export function otherName(key: string): string {
  const term = FILM_TERMS[key];
  if (!term) return "";
  return prefs.filmTerms ? PAGE_NAMES[key] : term.term;
}
