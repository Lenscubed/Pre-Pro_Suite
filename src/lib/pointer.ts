// The app's mouse pointers ("Rounded"), drawn in the color of the page
// you're on, with a pointer for every state (arrow, hand, text, grab, move,
// and so on). They are painted straight onto a canvas, shape by shape, with
// no SVG filters: filters drew differently on each system's web view, which
// left rims off-center or the colored middle missing.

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

type Mark = { d: string; w?: number };

/** A pointer: its parts, its hot spot, and any marks drawn in the rim color on top. */
interface Drawing {
  parts: Part[];
  x: number;
  y: number;
  /** Marks in the rim color: strokes of width w, or filled when w is left out. */
  marks?: Mark[];
}

// Soft and round, in the spirit of Bibata, with a short sturdy tail.
const ARROW = "M5 4 L5 17 L8.6 14 L10.8 18.6 L13.1 17.5 L10.9 13 L15.6 12.8 Z";

const PALM = "M6.4 11 h12.2 v5 a4.6 4.6 0 0 1 -4.6 4.6 h-3 a4.6 4.6 0 0 1 -4.6 -4.6 Z";
/** Grooves between fingers, drawn in the rim color. */
const grooves = (xs: number[], top: number, bottom: number): Mark[] => xs.map((x) => ({ d: `M${x} ${top} V${bottom}`, w: 0.9 }));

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
  default: { parts: [{ shape: ARROW }], x: 4, y: 3 },
  progress: {
    parts: [{ shape: ARROW }, { shape: "M11.2 14.2 L15.8 14.2 L15.8 18.6 L12.6 18.6 Z" }, { shape: "M18 12.6 a3.9 3.9 0 1 1 -0.01 0 Z" }],
    x: 4, y: 3,
    marks: [{ d: "M13.2 16.5 a4.8 4.8 0 1 0 9.6 0 a4.8 4.8 0 1 0 -9.6 0 Z", w: 1 }, { d: "M18 14.4 a2.1 2.1 0 1 1 -2.1 2.1", w: 1 }],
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
    marks: [{ d: "M7.6 12 a4.4 4.4 0 1 0 8.8 0 a4.4 4.4 0 1 0 -8.8 0 Z", w: 1.6 }, { d: "M8.9 8.9 L15.1 15.1", w: 1.6 }],
  },
  help: {
    parts: [{ shape: ARROW }, { shape: "M11.2 14.2 L15.8 14.2 L15.8 18.6 L12.6 18.6 Z" }, { shape: "M18 12.6 a3.9 3.9 0 1 1 -0.01 0 Z" }],
    x: 4, y: 3,
    marks: [{ d: "M13.2 16.5 a4.8 4.8 0 1 0 9.6 0 a4.8 4.8 0 1 0 -9.6 0 Z", w: 1 }, { d: "M16.9 15.4 q0-1.2 1.1-1.2 q1.1 0 1.1 1 q0 .7-.8 1 q-.3.2-.3.6", w: 1 }, { d: "M17.45 18.5 a0.55 0.55 0 1 0 1.1 0 a0.55 0.55 0 1 0 -1.1 0 Z" }],
  },
  crosshair: {
    parts: [{ line: "M12 3.6 V20.4 M3.6 12 H20.4", w: 3.4 }],
    x: 12, y: 12,
    marks: [{ d: "M11.1 12 a0.9 0.9 0 1 0 1.8 0 a0.9 0.9 0 1 0 -1.8 0 Z" }],
  },
  "zoom-in": {
    parts: [{ shape: "M10 3.4 a6.6 6.6 0 1 1 -0.01 0 Z" }, { line: "M14.6 14.6 L19.6 19.6", w: 4 }],
    x: 10, y: 10,
    marks: [{ d: "M10 7.6 V12.4 M7.6 10 H12.4", w: 1.4 }],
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
const ROUND = 2;
/** The rim, inside the edge, in pointer units (1 unit = 1 screen point). */
const RIM = 1;

/** How light a #rgb or #rrggbb color is, 0 to 1. */
function lightness(hex: string): number {
  let h = hex.slice(1);
  if (h.length < 6) h = [...h.slice(0, 3)].map((c) => c + c).join("");
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
/** The rim: the outline color of the app's floating panels, so the pointer
 *  matches them. If that's too close to the pointer's own color to see,
 *  it falls back to near-black or white, whichever stands out. */
function rimFor(dark: boolean, fill: string, outline?: string): string {
  const edge = outline && /^#[0-9a-f]{3,8}$/i.test(outline) ? outline : dark ? "#313945" : "#e1e6ec";
  if (Math.abs(lightness(edge) - lightness(fill)) >= 0.35) return edge;
  return lightness(fill) > 0.5 ? "#1c2024" : "#ffffff";
}
const safe = (color: string) => (/^#[0-9a-f]{3,8}$/i.test(color) ? color : "#3a4656");

/**
 * Paints one pointer at `scale` device pixels per unit. The rim is the
 * whole shape in the rim color; the color goes on top with every edge
 * pulled in by the rim's width, so the shape never gets fatter.
 */
export function paintPointer(ctx: CanvasRenderingContext2D, kind: CursorKind, color: string, dark: boolean, scale: number, outline?: string) {
  const d = ROUNDED[kind];
  const fill = safe(color);
  const rim = rimFor(dark, fill, outline);
  const paths = d.parts.map((p) => ({ p, path: new Path2D("shape" in p ? p.shape : p.line) }));
  const pass = (c: string, inset: number) => {
    ctx.fillStyle = ctx.strokeStyle = c;
    for (const { p, path } of paths) {
      if ("shape" in p) {
        // The stroke rounds the corners; a thinner one pulls the edge in.
        const w = 2 * ROUND - 2 * inset;
        ctx.fill(path);
        if (w > 0) {
          ctx.lineWidth = w;
          ctx.stroke(path);
        }
      } else {
        ctx.lineWidth = Math.max(0.6, p.w - 2 * inset);
        ctx.stroke(path);
      }
    }
  };
  ctx.save();
  ctx.scale(scale, scale);
  ctx.lineJoin = "round";
  ctx.lineCap = "round";
  // A soft shadow just below.
  ctx.save();
  ctx.globalAlpha = 0.2;
  ctx.translate(0, 0.7);
  pass("#000", 0);
  ctx.restore();
  pass(rim, 0);
  pass(fill, RIM);
  ctx.fillStyle = ctx.strokeStyle = rim;
  for (const m of d.marks ?? []) {
    const path = new Path2D(m.d);
    if (m.w) {
      ctx.lineWidth = m.w;
      ctx.stroke(path);
    } else ctx.fill(path);
  }
  ctx.restore();
}

const cache = new Map<string, string>();

const pixelScale = () => Math.min(2, Math.max(1, Math.round(window.devicePixelRatio || 1)));

function toCss(kind: CursorKind, color: string, dark: boolean, outline: string): string {
  const scale = pixelScale();
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = SIZE * scale;
  paintPointer(canvas.getContext("2d")!, kind, color, dark, scale, outline);
  const png = canvas.toDataURL("image/png");
  const d = ROUNDED[kind];
  const x = Math.round(d.x);
  const y = Math.round(d.y);
  const fallback = kind === "default" ? "auto" : kind;
  return scale > 1 ? `-webkit-image-set(url("${png}") ${scale}x) ${x} ${y}, ${fallback}` : `url("${png}") ${x} ${y}, ${fallback}`;
}

/**
 * CSS cursor values for every state, as PNGs because not every system's web
 * view takes SVG pointers.
 */
export function pointerCss(color: string, dark: boolean, outline = ""): Record<CursorKind, string> {
  const out = {} as Record<CursorKind, string>;
  for (const kind of CURSOR_KINDS) {
    const key = `${color}|${outline}|${kind}|${dark}|${pixelScale()}`;
    let css = cache.get(key);
    if (!css) {
      css = toCss(kind, color, dark, outline);
      cache.set(key, css);
    }
    out[kind] = css;
  }
  return out;
}
