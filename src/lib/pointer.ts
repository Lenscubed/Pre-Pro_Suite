// The app's mouse pointers, drawn in the color of the page you're on. The
// Rounded style has a pointer for every state (arrow, hand, text, grab,
// move, and so on); the other styles draw the arrow and leave the rest to
// the system. People who prefer their system pointer pick "System".

export type PointerStyle = "system" | "classic" | "outline" | "rounded" | "dot";

export const POINTER_STYLES: Array<{ value: PointerStyle; label: string }> = [
  { value: "rounded", label: "Rounded" },
  { value: "classic", label: "Classic" },
  { value: "outline", label: "Outline" },
  { value: "dot", label: "Dot" },
  { value: "system", label: "System" },
];

/** Every pointer state the app draws, by its CSS cursor name. */
export const CURSOR_KINDS = [
  "default", "pointer", "text", "grab", "grabbing", "move", "not-allowed", "help", "crosshair", "zoom-in", "ew-resize", "ns-resize", "progress",
] as const;
export type CursorKind = (typeof CURSOR_KINDS)[number];

/** Drawn at 24×24: about the size of a system pointer. */
const SIZE = 24;

type Part =
  /** A filled shape whose corners get rounded by the stroke. */
  | { shape: string }
  /** A line of the given width. */
  | { line: string; w: number };

/** A pointer: its parts, its hot spot, and any marks drawn in the rim color on top. */
interface Drawing {
  parts: Part[];
  x: number;
  y: number;
  marks?: string;
}

const ARROW = "M4.5 3.2 L4.5 17.6 L8.1 14.5 L10.6 19.9 L13 18.8 L10.6 13.6 L15.4 13.4 Z";

const PALM = "M6.4 11 h12.2 v5 a4.6 4.6 0 0 1 -4.6 4.6 h-3 a4.6 4.6 0 0 1 -4.6 -4.6 Z";
/** Grooves between fingers, drawn in the rim color. */
const grooves = (xs: number[], top: number, bottom: number) =>
  xs.map((x) => `<path d="M${x} ${top} V${bottom}" fill="none" stroke-width="0.9" stroke-linecap="round"/>`).join("");

/** An open hand: four fingers of the same length. */
const finger = (x: number, top: number, bottom = 12.4): Part => ({ shape: `M${x - 1.45} ${top} h2.9 V${bottom} h-2.9 Z` });
const HAND: Part[] = [
  { shape: PALM },
  finger(8.05, 6.8),
  finger(10.95, 6.0),
  finger(13.85, 6.2),
  finger(16.75, 7.2),
  { line: "M5.6 15.4 L4.4 13.4", w: 3.6 },
];

const ROUNDED: Record<CursorKind, Drawing> = {
  default: { parts: [{ shape: ARROW }], x: 4.5, y: 3.2 },
  progress: {
    parts: [{ shape: ARROW }, { shape: "M11.2 14.2 L15.8 14.2 L15.8 18.6 L12.6 18.6 Z" }, { shape: "M18 12.6 a3.9 3.9 0 1 1 -0.01 0 Z" }],
    x: 4.5, y: 3.2,
    marks: `<circle cx="18" cy="16.5" r="4.8" fill="none" stroke-width="1"/><path d="M18 14.4 a2.1 2.1 0 1 1 -2.1 2.1" fill="none" stroke-width="1" stroke-linecap="round"/>`,
  },
  pointer: {
    // The index finger stands up; the other three sit in an even row.
    parts: [
      { shape: PALM },
      finger(11.85, 9.2, 13.4),
      finger(14.7, 9.5, 13.4),
      finger(17.15, 10.1, 13.4),
      { line: "M8.6 12 V4.4", w: 3.6 },
      { line: "M5.6 15.4 L4.4 13.4", w: 3.6 },
    ],
    x: 8.6, y: 2.6,
    marks: grooves([13.3, 16.0], 9.2, 11.6),
  },
  text: {
    parts: [
      { line: "M12 4.8 V19.2", w: 4 },
      { line: "M9.6 4.2 H14.4", w: 3.4 },
      { line: "M9.6 19.8 H14.4", w: 3.4 },
    ],
    x: 12, y: 12,
  },
  grab: { parts: HAND, x: 12, y: 12, marks: grooves([9.5, 12.4, 15.3], 6.4, 10.4) },
  grabbing: {
    parts: [{ shape: PALM }, finger(8.05, 9.4), finger(10.95, 8.8), finger(13.85, 8.9), finger(16.75, 9.6)],
    x: 12, y: 12,
    marks: grooves([9.6, 12.5, 15.4], 8.2, 10.8),
  },
  move: {
    parts: [
      { line: "M12 5 V19 M5 12 H19", w: 3.6 },
      { shape: "M12 2.4 L15.2 6 H8.8 Z" },
      { shape: "M12 21.6 L15.2 18 H8.8 Z" },
      { shape: "M2.4 12 L6 8.8 V15.2 Z" },
      { shape: "M21.6 12 L18 8.8 V15.2 Z" },
    ],
    x: 12, y: 12,
  },
  "not-allowed": {
    parts: [{ shape: "M12 3.8 a8.2 8.2 0 1 1 -0.01 0 Z" }],
    x: 12, y: 12,
    marks: `<circle cx="12" cy="12" r="4.4" fill="none" stroke-width="1.6"/><path d="M8.9 8.9 L15.1 15.1" stroke-width="1.6" stroke-linecap="round"/>`,
  },
  help: {
    parts: [{ shape: ARROW }, { shape: "M11.2 14.2 L15.8 14.2 L15.8 18.6 L12.6 18.6 Z" }, { shape: "M18 12.6 a3.9 3.9 0 1 1 -0.01 0 Z" }],
    x: 4.5, y: 3.2,
    marks: `<circle cx="18" cy="16.5" r="4.8" fill="none" stroke-width="1"/><path d="M16.9 15.4 q0-1.2 1.1-1.2 q1.1 0 1.1 1 q0 .7-.8 1 q-.3.2-.3.6" fill="none" stroke-width="1" stroke-linecap="round"/><circle cx="18" cy="18.5" r="0.55"/>`,
  },
  crosshair: {
    parts: [{ line: "M12 3.6 V20.4 M3.6 12 H20.4", w: 3.4 }],
    x: 12, y: 12,
    marks: `<circle cx="12" cy="12" r="0.9"/>`,
  },
  "zoom-in": {
    parts: [{ shape: "M10 3.4 a6.6 6.6 0 1 1 -0.01 0 Z" }, { line: "M14.6 14.6 L19.6 19.6", w: 4 }],
    x: 10, y: 10,
    marks: `<path d="M10 7.6 V12.4 M7.6 10 H12.4" stroke-width="1.4" stroke-linecap="round"/>`,
  },
  "ew-resize": {
    parts: [{ line: "M6 12 H18", w: 3.6 }, { shape: "M2.6 12 L7 8.4 V15.6 Z" }, { shape: "M21.4 12 L17 8.4 V15.6 Z" }],
    x: 12, y: 12,
  },
  "ns-resize": {
    parts: [{ line: "M12 6 V18", w: 3.6 }, { shape: "M12 2.6 L8.4 7 H15.6 Z" }, { shape: "M12 21.4 L8.4 17 H15.6 Z" }],
    x: 12, y: 12,
  },
};

/** How round the corners are, in 24ths of the pointer. */
const ROUND = 1.4;
/** The rim, inside the edge, in screen pixels. */
const RIM_PX = 2;

function draw(d: Drawing, fill: string, rim: string, scale: number): string {
  const RIM = RIM_PX / scale;
  const pass = (color: string) =>
    d.parts
      .map((p) =>
        "shape" in p
          ? `<path d="${p.shape}" fill="${color}" stroke="${color}" stroke-width="${2 * ROUND}" stroke-linejoin="round"/>`
          : `<path d="${p.line}" fill="none" stroke="${color}" stroke-width="${p.w}" stroke-linecap="round" stroke-linejoin="round"/>`,
      )
      .join("");
  // The outline sits inside the edge: the whole shape in the rim color, then
  // the color on top, shrunk by the rim's width, so nothing gets fatter.
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" width="${SIZE}" height="${SIZE}" viewBox="0 0 ${SIZE} ${SIZE}">` +
    `<defs><filter id="in" x="-10%" y="-10%" width="120%" height="120%"><feMorphology operator="erode" radius="${RIM}"/></filter></defs>` +
    `<g opacity="0.2" transform="translate(0 0.7)">${pass("#000")}</g>` +
    pass(rim) +
    `<g filter="url(#in)">${pass(fill)}</g>` +
    (d.marks ? `<g fill="${rim}" stroke="${rim}">${d.marks}</g>` : "") +
    `</svg>`
  );
}

const safe = (color: string) => (/^#[0-9a-f]{3,8}$/i.test(color) ? color : "#6e56cf");
/** The rim: dark on light pages, white on dark ones. */
const rimFor = (dark: boolean) => (dark ? "#ffffff" : "#1c2024");

const OLD_ARROW = "M5 3 L5 24.5 L10.4 19.4 L14 27.6 L17.6 26 L14 18 L21.5 18 Z";

/** One pointer as an SVG picture, with its hot spot, or null for the system's. */
export function pointerSvg(style: PointerStyle, color: string, kind: CursorKind = "default", dark = false, scale = 2): { svg: string; x: number; y: number; size: number } | null {
  const c = safe(color);
  const rim = rimFor(dark);
  if (style === "rounded") {
    const d = ROUNDED[kind];
    return { svg: draw(d, c, rim, scale), x: d.x, y: d.y, size: SIZE };
  }
  if (kind !== "default") return null;
  const open = `<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 32 32">`;
  switch (style) {
    case "classic":
      return {
        svg: `${open}<path d="${OLD_ARROW}" fill="none" stroke="rgba(0,0,0,0.35)" stroke-width="4" stroke-linejoin="miter"/>` +
          `<path d="${OLD_ARROW}" fill="${c}" stroke="#fff" stroke-width="1.8" stroke-linejoin="miter"/></svg>`,
        x: 5, y: 3, size: 32,
      };
    case "outline":
      return {
        svg: `${open}<path d="${OLD_ARROW}" fill="none" stroke="rgba(0,0,0,0.25)" stroke-width="4.4" stroke-linejoin="round"/>` +
          `<path d="${OLD_ARROW}" fill="#fff" stroke="${c}" stroke-width="2.4" stroke-linejoin="round"/></svg>`,
        x: 5, y: 3, size: 32,
      };
    case "dot":
      return {
        svg: `${open}<circle cx="16" cy="16" r="7.5" fill="rgba(0,0,0,0.28)"/><circle cx="16" cy="16" r="6.6" fill="#fff"/>` +
          `<circle cx="16" cy="16" r="4.6" fill="${c}"/></svg>`,
        x: 16, y: 16, size: 32,
      };
    default:
      return null;
  }
}

const cache = new Map<string, string>();

const pixelScale = () => Math.min(2, Math.max(1, Math.round(window.devicePixelRatio || 1)));

async function toCss(pic: { svg: string; x: number; y: number; size: number }, fallback: string): Promise<string> {
  const img = new Image();
  img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(pic.svg)}`;
  await img.decode();
  const scale = pixelScale();
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = pic.size * scale;
  canvas.getContext("2d")!.drawImage(img, 0, 0, pic.size * scale, pic.size * scale);
  const png = canvas.toDataURL("image/png");
  const x = Math.round(pic.x);
  const y = Math.round(pic.y);
  return scale > 1 ? `-webkit-image-set(url("${png}") ${scale}x) ${x} ${y}, ${fallback}` : `url("${png}") ${x} ${y}, ${fallback}`;
}

/**
 * CSS cursor values for every state, drawn to PNG first because not every
 * system's web view takes SVG pointers. A state left out uses the system's.
 */
export async function pointerCss(style: PointerStyle, color: string, dark: boolean): Promise<Partial<Record<CursorKind, string>>> {
  const out: Partial<Record<CursorKind, string>> = {};
  for (const kind of CURSOR_KINDS) {
    const pic = pointerSvg(style, color, kind, dark, pixelScale());
    if (!pic) continue;
    const key = `${style}|${color}|${kind}|${dark}`;
    let css = cache.get(key);
    if (!css) {
      css = await toCss(pic, kind === "default" ? "auto" : kind);
      cache.set(key, css);
    }
    out[kind] = css;
  }
  return out;
}
