// Each paperwork page takes the color and icon of its card on Production Home,
// so buttons, checkboxes, and highlights match the section you're in.

import {
  CalendarDays, ClipboardCheck, ClipboardList, Clapperboard, FileText, LayoutList, ListChecks, Megaphone,
  Map as MapIcon, PanelsTopLeft, Timer, Users, Wrench,
} from "@lucide/svelte";
import { PAPERWORK, type PaperworkCard } from "./paperwork";
import { contrast, INK_DARK, INK_LIGHT, parseHex, textOn } from "./color";

export const SECTION_ICONS = {
  script: FileText, breakdown: ClipboardList, departments: ListChecks, stripboard: LayoutList,
  shot_list: Clapperboard, equipment: Wrench, call_sheets: Megaphone, people: Users,
  day_out_of_days: CalendarDays, daily_report: ClipboardCheck, storyboards: PanelsTopLeft, exhibit_g: Timer, overheads: MapIcon,
} as Record<string, typeof FileText>;

/** The Home card for a page, by page name (`department` is a department list). */
export function sectionCard(page: string): PaperworkCard | undefined {
  const key = page === "department" ? "departments" : page;
  return PAPERWORK.find((c) => c.key === key);
}

function hex(rgb: number[]): string {
  return "#" + rgb.map((c) => Math.round(c).toString(16).padStart(2, "0")).join("");
}

/**
 * `color` nudged toward black (light theme) or white (dark theme) until it
 * reads on the page background, so a yellow section still has legible links.
 */
export function readableAccent(color: string, theme: "light" | "dark"): string {
  const bg = theme === "dark" ? "#1a1b1e" : "#ffffff";
  const toward = theme === "dark" ? 255 : 0;
  const start = parseHex(color);
  for (let t = 0; t <= 1; t += 0.05) {
    const c = hex(start.map((v) => v + (toward - v) * t));
    if (contrast(c, bg) >= 3) return c;
  }
  return theme === "dark" ? INK_LIGHT : INK_DARK;
}

/** CSS variables for a section's page, or none outside a section. */
export function sectionStyle(page: string | undefined, theme: "light" | "dark"): string {
  const card = page ? sectionCard(page) : undefined;
  if (!card) return "";
  const accent = readableAccent(card.accent, theme);
  const [r, g, b] = parseHex(accent);
  return `--accent: ${accent}; --accent-ink: ${textOn(accent)}; --focus: 0 0 0 3px rgba(${r}, ${g}, ${b}, 0.35);`;
}
