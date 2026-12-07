// The app's mouse pointer, drawn in the color of the page you're on. People
// who prefer their system pointer pick "System" in Accessibility.

export type PointerStyle = "system" | "classic" | "outline" | "rounded" | "dot";

export const POINTER_STYLES: Array<{ value: PointerStyle; label: string }> = [
  { value: "rounded", label: "Rounded" },
  { value: "classic", label: "Classic" },
  { value: "outline", label: "Outline" },
  { value: "dot", label: "Dot" },
  { value: "system", label: "System" },
];

const ARROW = "M5 3 L5 24.5 L10.4 19.4 L14 27.6 L17.6 26 L14 18 L21.5 18 Z";

/** The pointer as an SVG picture (32×32), with its hot spot. */
export function pointerSvg(style: PointerStyle, color: string): { svg: string; x: number; y: number } | null {
  // Only plain hex colors go into the picture.
  const c = /^#[0-9a-f]{3,8}$/i.test(color) ? color : "#6e56cf";
  const open = `<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 32 32">`;
  switch (style) {
    case "classic":
      return {
        svg: `${open}<path d="${ARROW}" fill="none" stroke="rgba(0,0,0,0.35)" stroke-width="4" stroke-linejoin="miter"/>` +
          `<path d="${ARROW}" fill="${c}" stroke="#fff" stroke-width="1.8" stroke-linejoin="miter"/></svg>`,
        x: 5, y: 3,
      };
    case "outline":
      return {
        svg: `${open}<path d="${ARROW}" fill="none" stroke="rgba(0,0,0,0.25)" stroke-width="4.4" stroke-linejoin="round"/>` +
          `<path d="${ARROW}" fill="#fff" stroke="${c}" stroke-width="2.4" stroke-linejoin="round"/></svg>`,
        x: 5, y: 3,
      };
    case "rounded":
      return {
        svg: `${open}<path d="${ARROW}" fill="none" stroke="rgba(0,0,0,0.3)" stroke-width="5" stroke-linejoin="round"/>` +
          `<path d="${ARROW}" fill="${c}" stroke="#fff" stroke-width="2.6" stroke-linejoin="round"/></svg>`,
        x: 5, y: 3,
      };
    case "dot":
      return {
        svg: `${open}<circle cx="16" cy="16" r="7.5" fill="rgba(0,0,0,0.28)"/><circle cx="16" cy="16" r="6.6" fill="#fff"/>` +
          `<circle cx="16" cy="16" r="4.6" fill="${c}"/></svg>`,
        x: 16, y: 16,
      };
    default:
      return null;
  }
}

const cache = new Map<string, string>();

/**
 * A CSS cursor value for the style and color, drawn to PNG first because
 * not every system's web view takes SVG pointers. "" means the system one.
 */
export async function pointerCss(style: PointerStyle, color: string): Promise<string> {
  const pic = pointerSvg(style, color);
  if (!pic) return "";
  const key = `${style}|${color}`;
  const hit = cache.get(key);
  if (hit) return hit;
  const img = new Image();
  img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(pic.svg)}`;
  await img.decode();
  const scale = Math.min(2, Math.max(1, Math.round(window.devicePixelRatio || 1)));
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 32 * scale;
  canvas.getContext("2d")!.drawImage(img, 0, 0, 32 * scale, 32 * scale);
  const png = canvas.toDataURL("image/png");
  const css = scale > 1
    ? `-webkit-image-set(url("${png}") ${scale}x) ${pic.x} ${pic.y}, auto`
    : `url("${png}") ${pic.x} ${pic.y}, auto`;
  cache.set(key, css);
  return css;
}
