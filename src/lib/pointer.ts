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

/** The open hand: palm and four fingers. */
const HAND = [
  { shape: "M7 11 h11 v5 a4.5 4.5 0 0 1 -4.5 4.5 h-2 a4.5 4.5 0 0 1 -4.5 -4.5 Z" },
  { line: "M8.2 11 V7.8", w: 2.4 },
  { line: "M11 11 V5.4", w: 2.4 },
  { line: "M13.8 11 V5.9", w: 2.4 },
  { line: "M16.6 11 V7.4", w: 2.4 },
  { line: "M7.2 14.5 L5.2 12.2", w: 2.4 },
];

const ROUNDED: Record<CursorKind, Drawing> = {
  default: { parts: [{ shape: ARROW }], x: 4.5, y: 3.2 },
  progress: {
    parts: [{ shape: ARROW }, { line: "M18 14 a3 3 0 1 1 -3 3", w: 1.8 }],
    x: 4.5, y: 3.2,
  },
  pointer: {
    parts: [
      { shape: "M7.2 12 h10.6 v4.2 a4.6 4.6 0 0 1 -4.6 4.6 h-1.6 a4.6 4.6 0 0 1 -4.4 -3.4 Z" },
      { line: "M9.6 12.4 V4.4", w: 2.6 },
      { line: "M12.4 12 V9.6", w: 2.4 },
      { line: "M15.1 12 V10.1", w: 2.4 },
      { line: "M7.4 16 L5.6 13.6", w: 2.4 },
    ],
    x: 9.6, y: 3.2,
  },
  text: {
    parts: [
      { line: "M12 4.6 V19.4", w: 1.7 },
      { line: "M9.8 4.6 H14.2", w: 1.5 },
      { line: "M9.8 19.4 H14.2", w: 1.5 },
    ],
    x: 12, y: 12,
  },
  grab: { parts: HAND, x: 12, y: 12 },
  grabbing: {
    parts: [
      { shape: "M7 10.6 h11 v5.4 a4.5 4.5 0 0 1 -4.5 4.5 h-2 a4.5 4.5 0 0 1 -4.5 -4.5 Z" },
      { line: "M8.4 10.6 V9.4", w: 2.4 },
      { line: "M11.1 10.6 V8.8", w: 2.4 },
      { line: "M13.8 10.6 V8.8", w: 2.4 },
      { line: "M16.5 10.6 V9.4", w: 2.4 },
    ],
    x: 12, y: 12,
  },
  move: {
    parts: [
      { line: "M12 4.6 V19.4 M4.6 12 H19.4", w: 1.8 },
      { shape: "M12 2.6 L14.6 5.6 H9.4 Z" },
      { shape: "M12 21.4 L14.6 18.4 H9.4 Z" },
      { shape: "M2.6 12 L5.6 9.4 V14.6 Z" },
      { shape: "M21.4 12 L18.4 9.4 V14.6 Z" },
    ],
    x: 12, y: 12,
  },
  "not-allowed": {
    parts: [{ line: "M12 5.5 a6.5 6.5 0 1 1 -0.01 0 Z", w: 2.4 }, { line: "M7.4 7.4 L16.6 16.6", w: 2.4 }],
    x: 12, y: 12,
  },
  help: {
    parts: [{ shape: ARROW }, { shape: "M18 12.4 a3.6 3.6 0 1 1 -0.01 0 Z" }],
    x: 4.5, y: 3.2,
    marks: `<path d="M16.9 15 q0-1.2 1.1-1.2 q1.1 0 1.1 1 q0 .7-.8 1 q-.3.2-.3.6" fill="none" stroke-width="0.9" stroke-linecap="round"/><circle cx="18" cy="18.1" r="0.5"/>`,
  },
  crosshair: {
    parts: [{ line: "M12 3.5 V9.5 M12 14.5 V20.5 M3.5 12 H9.5 M14.5 12 H20.5", w: 1.6 }, { shape: "M12 10.8 a1.2 1.2 0 1 1 -0.01 0 Z" }],
    x: 12, y: 12,
  },
  "zoom-in": {
    parts: [{ line: "M10 4.4 a5.6 5.6 0 1 1 -0.01 0 Z", w: 2 }, { line: "M14.2 14.2 L19.4 19.4", w: 2.6 }],
    x: 10, y: 10,
    marks: `<path d="M10 7.6 V12.4 M7.6 10 H12.4" stroke-width="1.4" stroke-linecap="round"/>`,
  },
  "ew-resize": {
    parts: [{ line: "M6 12 H18", w: 1.8 }, { shape: "M3 12 L7 8.6 V15.4 Z" }, { shape: "M21 12 L17 8.6 V15.4 Z" }],
    x: 12, y: 12,
  },
  "ns-resize": {
    parts: [{ line: "M12 6 V18", w: 1.8 }, { shape: "M12 3 L8.6 7 H15.4 Z" }, { shape: "M12 21 L8.6 17 H15.4 Z" }],
    x: 12, y: 12,
  },
};

/** How round the corners are, and how thin the rim is, in 24ths of the pointer. */
const ROUND = 1.5;
const RIM = 0.9;

function draw(d: Drawing, fill: string, rim: string): string {
  const pass = (color: string, extra: number) =>
    d.parts
      .map((p) =>
        "shape" in p
          ? `<path d="${p.shape}" fill="${color}" stroke="${color}" stroke-width="${2 * ROUND + extra}" stroke-linejoin="round"/>`
          : `<path d="${p.line}" fill="none" stroke="${color}" stroke-width="${p.w + extra}" stroke-linecap="round" stroke-linejoin="round"/>`,
      )
      .join("");
  // A soft shadow, then the rim, then the color: the rim is just RIM wide.
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" width="${SIZE}" height="${SIZE}" viewBox="0 0 ${SIZE} ${SIZE}">` +
    `<g opacity="0.22" transform="translate(0 0.6)">${pass("#000", 2 * RIM + 1)}</g>` +
    pass(rim, 2 * RIM) +
    pass(fill, 0) +
    (d.marks ? `<g fill="${rim}" stroke="${rim}">${d.marks}</g>` : "") +
    `</svg>`
  );
}

const safe = (color: string) => (/^#[0-9a-f]{3,8}$/i.test(color) ? color : "#6e56cf");
/** The rim: dark on light pages, white on dark ones. */
const rimFor = (dark: boolean) => (dark ? "#ffffff" : "#1c2024");

const OLD_ARROW = "M5 3 L5 24.5 L10.4 19.4 L14 27.6 L17.6 26 L14 18 L21.5 18 Z";

/** One pointer as an SVG picture, with its hot spot, or null for the system's. */
export function pointerSvg(style: PointerStyle, color: string, kind: CursorKind = "default", dark = false): { svg: string; x: number; y: number; size: number } | null {
  const c = safe(color);
  const rim = rimFor(dark);
  if (style === "rounded") {
    const d = ROUNDED[kind];
    return { svg: draw(d, c, rim), x: d.x, y: d.y, size: SIZE };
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

async function toCss(pic: { svg: string; x: number; y: number; size: number }, fallback: string): Promise<string> {
  const img = new Image();
  img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(pic.svg)}`;
  await img.decode();
  const scale = Math.min(2, Math.max(1, Math.round(window.devicePixelRatio || 1)));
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
    const pic = pointerSvg(style, color, kind, dark);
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
