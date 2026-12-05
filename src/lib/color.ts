// Color helpers for the breakdown palette. Every category color must stay
// readable in light and dark themes, so text color is chosen by contrast.

function channel(c: number): number {
  const s = c / 255;
  return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
}

export function parseHex(hex: string): [number, number, number] {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) throw new Error(`not a #rrggbb color: ${hex}`);
  const n = parseInt(m[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

/** WCAG relative luminance, 0 (black) to 1 (white). */
export function luminance(hex: string): number {
  const [r, g, b] = parseHex(hex).map(channel);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG contrast ratio between two colors, 1 to 21. */
export function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

export const INK_DARK = "#1c2024";
export const INK_LIGHT = "#ffffff";

/** The text color (dark or light) that reads best on `background`. */
export function textOn(background: string): string {
  return contrast(background, INK_DARK) >= contrast(background, INK_LIGHT) ? INK_DARK : INK_LIGHT;
}

/** `hex` at `alpha` opacity, as an rgba() string for soft highlights. */
export function withAlpha(hex: string, alpha: number): string {
  const [r, g, b] = parseHex(hex);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

// Patterns let colorblind users tell categories apart without relying on hue.
const PATTERNS = [
  "none",
  "repeating-linear-gradient(45deg, rgba(0,0,0,.18) 0 2px, transparent 2px 7px)",
  "radial-gradient(rgba(0,0,0,.22) 1.2px, transparent 1.4px) 0 0 / 6px 6px",
  "repeating-linear-gradient(-45deg, rgba(0,0,0,.18) 0 2px, transparent 2px 7px)",
  "repeating-linear-gradient(0deg, rgba(0,0,0,.18) 0 2px, transparent 2px 6px)",
  "repeating-linear-gradient(90deg, rgba(0,0,0,.18) 0 2px, transparent 2px 6px)",
  "repeating-linear-gradient(45deg, rgba(0,0,0,.16) 0 1px, transparent 1px 5px), repeating-linear-gradient(-45deg, rgba(0,0,0,.16) 0 1px, transparent 1px 5px)",
  "repeating-linear-gradient(0deg, rgba(0,0,0,.16) 0 1px, transparent 1px 5px), repeating-linear-gradient(90deg, rgba(0,0,0,.16) 0 1px, transparent 1px 5px)",
];

/** A background pattern for the category at `position` in the palette. */
export function patternFor(position: number): string {
  return PATTERNS[position % PATTERNS.length];
}
