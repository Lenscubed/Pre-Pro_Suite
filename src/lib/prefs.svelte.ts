// Display preferences, kept in the browser's local storage.

import type { Paper } from "./types";
import type { PointerStyle } from "./pointer";

type Theme = "light" | "dark";
/** 0.8 draft looks (looks.css). "classic" is the 0.7 look. */
export type Look = "classic" | "studio" | "studio-graphite" | "studio-fog" | "studio-ink";

function load<T>(key: string, fallback: T): T {
  try {
    const v = localStorage.getItem(key);
    return v === null ? fallback : (JSON.parse(v) as T);
  } catch {
    return fallback;
  }
}

function systemTheme(): Theme {
  return typeof matchMedia !== "undefined" && matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

function defaultPaper(): Paper {
  const region = typeof navigator !== "undefined" ? (navigator.language.split("-")[1] ?? "").toUpperCase() : "";
  return ["US", "CA", "MX", "PH", "CL", "CO", "VE"].includes(region) ? "us-letter" : "a4";
}

/** Sizes offered, from 70% to 250%. */
export const ZOOM_STEPS = [0.7, 0.8, 0.9, 1, 1.1, 1.25, 1.4, 1.6, 1.8, 2, 2.25, 2.5];

class Prefs {
  theme = $state<Theme>(load("prepro.theme", systemTheme()));
  /** Pattern overlays on category colors, for colorblind users. */
  patterns = $state<boolean>(load("prepro.patterns", false));
  /** Paper size for PDFs: US letter in North America, A4 almost everywhere else. */
  paper = $state<Paper>(load("prepro.paper", defaultPaper()));
  /** The name comments are signed with, when no sync server says who you are. */
  myName = $state<string>(load("prepro.myName", ""));
  /** Look for app updates at launch and once a day. */
  autoUpdate = $state<boolean>(load("prepro.autoUpdate", true));
  /** The "smarter suggestions" card was shown and closed. */
  modelOffered = $state<boolean>(load("prepro.modelOffered", false));
  /** Tint the script page in the color of the revision in progress. */
  revisionTint = $state<boolean>(load("prepro.revisionTint", true));
  /** Address, hospital, and weather lookups online (OpenStreetMap, US weather). Off until turned on. */
  onlineLookups = $state<boolean>(load("prepro.onlineLookups", false));
  /** What sits beside the script: suggestions, or the scene's shots or storyboards (split view). */
  scriptSide = $state<"suggestions" | "shots" | "storyboards">(load("prepro.scriptSide", "suggestions"));
  /** How big everything is drawn: 1 is 100%. */
  zoom = $state<number>(load("prepro.zoom", 1));
  /** The mouse pointer: drawn in the page's color, or the system's own. */
  pointer = $state<PointerStyle>(load("prepro.pointer", "rounded"));
  /** Page names as film crews say them (Stripboard), with the plain name beside. */
  filmTerms = $state<boolean>(load("prepro.filmTerms", false));
  /** The Production Home tour was seen (or skipped). */
  tourSeen = $state<boolean>(load("prepro.tourSeen", false));
  /** The app's look: colors, font, and corners (0.8 draft). */
  look = $state<Look>(load("prepro.look", "studio-fog"));

  apply() {
    document.documentElement.dataset.theme = this.theme;
    if (this.look === "classic") delete document.documentElement.dataset.look;
    else document.documentElement.dataset.look = this.look;
    localStorage.setItem("prepro.look", JSON.stringify(this.look));
    localStorage.setItem("prepro.theme", JSON.stringify(this.theme));
    localStorage.setItem("prepro.patterns", JSON.stringify(this.patterns));
    localStorage.setItem("prepro.paper", JSON.stringify(this.paper));
    localStorage.setItem("prepro.myName", JSON.stringify(this.myName));
    localStorage.setItem("prepro.autoUpdate", JSON.stringify(this.autoUpdate));
    localStorage.setItem("prepro.modelOffered", JSON.stringify(this.modelOffered));
    localStorage.setItem("prepro.revisionTint", JSON.stringify(this.revisionTint));
    localStorage.setItem("prepro.onlineLookups", JSON.stringify(this.onlineLookups));
    localStorage.setItem("prepro.zoom", JSON.stringify(this.zoom));
    localStorage.setItem("prepro.scriptSide", JSON.stringify(this.scriptSide));
    localStorage.setItem("prepro.pointer", JSON.stringify(this.pointer));
    localStorage.setItem("prepro.filmTerms", JSON.stringify(this.filmTerms));
    localStorage.setItem("prepro.tourSeen", JSON.stringify(this.tourSeen));
  }

  /** Steps the size up (1) or down (-1), or back to 100% (0). */
  stepZoom(dir: -1 | 0 | 1) {
    const i = ZOOM_STEPS.findIndex((z) => z >= this.zoom - 0.001);
    const at = i < 0 ? ZOOM_STEPS.length - 1 : i;
    this.zoom = dir === 0 ? 1 : ZOOM_STEPS[Math.min(ZOOM_STEPS.length - 1, Math.max(0, at + dir))];
  }

  toggleTheme() {
    this.theme = this.theme === "dark" ? "light" : "dark";
  }
}

export const prefs = new Prefs();
