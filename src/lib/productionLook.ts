// Each production's own icon and color, shown on Home and in the start
// screen's Recent list, so productions are easy to tell apart.

import {
  Camera, Clapperboard, Drama, Film, Flame, Ghost, Heart, Leaf, Moon, Mountain, Music, Rocket, Skull, Star,
  Sun, Waves,
} from "@lucide/svelte";

export const PRODUCTION_ICONS = {
  clapperboard: Clapperboard, film: Film, camera: Camera, drama: Drama, star: Star, heart: Heart, moon: Moon,
  sun: Sun, mountain: Mountain, waves: Waves, leaf: Leaf, flame: Flame, rocket: Rocket, ghost: Ghost, skull: Skull,
  music: Music,
} as Record<string, typeof Film>;

/** The section colors from Production Home, so everything matches. */
export const PRODUCTION_COLORS = ["#6e56cf", "#0090ff", "#12a594", "#46a758", "#ffc53d", "#f76b15", "#e5484d", "#d6409f", "#8e4ec6", "#3e63dd"];

/** A production with no choices yet still gets a steady color from its title. */
export function defaultColor(title: string): string {
  let h = 0;
  for (const c of title) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  return PRODUCTION_COLORS[h % PRODUCTION_COLORS.length];
}

export function lookOf(info: { icon?: string; color?: string } | null | undefined, title: string) {
  return {
    icon: info?.icon && PRODUCTION_ICONS[info.icon] ? info.icon : "clapperboard",
    color: info?.color || defaultColor(title),
  };
}
