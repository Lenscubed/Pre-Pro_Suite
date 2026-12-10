// Map positions and sunrise/sunset, like prepro_core::geo. The browser mock
// uses these; the app gets the same answers from the core.

import type { Location, SunTimes } from "./types";
import { formatTime, parseTime } from "./dayPlan";

export interface LatLon {
  lat: number;
  lon: number;
}

function latLon(lat: number, lon: number): LatLon | null {
  if (!Number.isFinite(lat) || !Number.isFinite(lon)) return null;
  if (Math.abs(lat) > 90 || Math.abs(lon) > 180 || (lat === 0 && lon === 0)) return null;
  return { lat, lon };
}

const num = (s: string) => parseFloat(s.trim().match(/^[-+]?[\d.]+/)?.[0] ?? "NaN");
const pair = (a: string, b: string) => latLon(num(a), num(b));

export function positionText(p: LatLon): string {
  return `${p.lat.toFixed(5)}, ${p.lon.toFixed(5)}`;
}

export function mapLink(p: LatLon): string {
  const [a, b] = [p.lat.toFixed(5), p.lon.toFixed(5)];
  return `https://www.openstreetmap.org/?mlat=${a}&mlon=${b}#map=17/${a}/${b}`;
}

export function kmBetween(a: LatLon, b: LatLon): number {
  const r = (d: number) => (d * Math.PI) / 180;
  const h = Math.sin(r(b.lat - a.lat) / 2) ** 2 + Math.cos(r(a.lat)) * Math.cos(r(b.lat)) * Math.sin(r(b.lon - a.lon) / 2) ** 2;
  return 2 * 6371 * Math.asin(Math.sqrt(h));
}

/** "45.5231, -122.6765" (or a space instead of the comma). */
export function parsePosition(s: string): LatLon | null {
  const m = s.trim().match(/^([-+]?[\d.]+)\s*[,\s]\s*([-+]?[\d.]+)$/);
  return m ? pair(m[1], m[2]) : null;
}

/** The position in a Google, OpenStreetMap, Apple, or geo: map link. */
export function positionFromLink(link: string): LatLon | null {
  const l = link.trim();
  if (l.startsWith("geo:")) {
    const [a, b] = l.slice(4).split(",");
    return b === undefined ? null : pair(a, b);
  }
  const parts = l.split(/[?&#]/);
  const param = (name: string) => parts.find((p) => p.startsWith(`${name}=`))?.slice(name.length + 1);
  const mlat = param("mlat"), mlon = param("mlon");
  if (mlat && mlon) return pair(mlat, mlon);
  const map = param("map")?.split("/");
  if (map && map.length >= 3) return pair(map[1], map[2]);
  for (const name of ["q", "ll", "query", "destination", "daddr", "sll"]) {
    const v = param(name)?.replace(/%2C/gi, ",");
    const [a, b] = v?.split(",") ?? [];
    const p = a !== undefined && b !== undefined ? pair(a, b) : null;
    if (p) return p;
  }
  const at = l.indexOf("/@");
  if (at >= 0) {
    const [a, b] = l.slice(at + 2).split(",");
    return b === undefined ? null : pair(a, b);
  }
  const i = l.indexOf("!3d"), j = l.indexOf("!4d");
  return i >= 0 && j >= 0 ? pair(l.slice(i + 3), l.slice(j + 3)) : null;
}

export function locationPosition(l: Pick<Location, "position" | "map_link">): LatLon | null {
  return parsePosition(l.position ?? "") ?? positionFromLink(l.map_link ?? "");
}

/** Sunrise and sunset in minutes after midnight UTC (NOAA's simplified formulas). */
export function sunUtc(date: string, at: LatLon): [number, number] | null {
  const m = date.trim().match(/^(\d{4})-(\d{2})-(\d{2})$/);
  if (!m) return null;
  const y = +m[1];
  const leap = (y % 4 === 0 && y % 100 !== 0) || y % 400 === 0;
  const ordinal0 = Math.round((Date.UTC(y, +m[2] - 1, +m[3]) - Date.UTC(y, 0, 1)) / 86400000);
  const g = ((2 * Math.PI) / (leap ? 366 : 365)) * ordinal0;
  const eqtime = 229.18 * (0.000075 + 0.001868 * Math.cos(g) - 0.032077 * Math.sin(g) - 0.014615 * Math.cos(2 * g) - 0.040849 * Math.sin(2 * g));
  const decl = 0.006918 - 0.399912 * Math.cos(g) + 0.070257 * Math.sin(g) - 0.006758 * Math.cos(2 * g) + 0.000907 * Math.sin(2 * g) - 0.002697 * Math.cos(3 * g) + 0.00148 * Math.sin(3 * g);
  const lat = (at.lat * Math.PI) / 180;
  const cosHa = Math.cos((90.833 * Math.PI) / 180) / (Math.cos(lat) * Math.cos(decl)) - Math.tan(lat) * Math.tan(decl);
  if (cosHa < -1 || cosHa > 1) return null;
  const ha = (Math.acos(cosHa) * 180) / Math.PI;
  return [720 - 4 * (at.lon + ha) - eqtime, 720 - 4 * (at.lon - ha) - eqtime];
}

/** Minutes from UTC at noon on `date` in an IANA zone; a guess from the longitude without one. */
export function utcOffset(date: string, zone: string, at: LatLon): number {
  const rough = Math.round(at.lon / 15) * 60;
  if (!zone.trim()) return rough;
  try {
    const noon = new Date(`${date}T12:00:00Z`);
    const parts = new Intl.DateTimeFormat("en-US", { timeZone: zone.trim(), hourCycle: "h23", year: "numeric", month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit" }).formatToParts(noon);
    const v = (t: string) => +(parts.find((p) => p.type === t)?.value ?? 0);
    const local = Date.UTC(v("year"), v("month") - 1, v("day"), v("hour"), v("minute"));
    return Math.round((local - noon.getTime()) / 60000);
  } catch {
    return rough;
  }
}

/** Sunrise and sunset at the first location with a position, written like the call times. */
export function sunTimes(date: string, zone: string, locations: Location[], crewCall: string, shootCall: string): SunTimes | null {
  for (const l of locations) {
    const at = locationPosition(l);
    if (!at) continue;
    const sun = sunUtc(date, at);
    if (!sun) return null;
    const off = utcOffset(date, zone, at);
    const typed = parseTime(crewCall) ?? parseTime(shootCall);
    const twelve = typed ? typed[1] : true;
    const local = (m: number) => formatTime((((Math.round(m + off)) % 1440) + 1440) % 1440, twelve);
    return { sunrise: local(sun[0]), sunset: local(sun[1]), set: l.set };
  }
  return null;
}

/** The computer's own time zone, to fill in a production's when it has none. */
export function deviceTimeZone(): string {
  try {
    return Intl.DateTimeFormat().resolvedOptions().timeZone ?? "";
  } catch {
    return "";
  }
}

/** Miles in the US, UK, and a few others; kilometers elsewhere. */
export function usesMiles(): boolean {
  const region = typeof navigator !== "undefined" ? (navigator.language.split("-")[1] ?? "").toUpperCase() : "";
  return ["US", "GB", "LR", "MM"].includes(region);
}

export function distanceText(km: number): string {
  return usesMiles() ? `${(km / 1.609344).toFixed(1)} mi` : `${km.toFixed(1)} km`;
}

/** A few common zones, for systems that can't list them all. */
const COMMON_ZONES = [
  "America/Los_Angeles", "America/Denver", "America/Chicago", "America/New_York", "America/Toronto", "America/Mexico_City",
  "America/Sao_Paulo", "Europe/London", "Europe/Paris", "Europe/Berlin", "Africa/Lagos", "Africa/Johannesburg",
  "Asia/Dubai", "Asia/Kolkata", "Asia/Singapore", "Asia/Tokyo", "Australia/Sydney", "Pacific/Auckland", "UTC",
];

/** "UTC−8" or "UTC+5:30" for a zone now. */
export function offsetLabel(zone: string, now = new Date()): string {
  const date = `${now.getUTCFullYear()}-${String(now.getUTCMonth() + 1).padStart(2, "0")}-${String(now.getUTCDate()).padStart(2, "0")}`;
  const m = utcOffset(date, zone, { lat: 0, lon: 0 });
  const sign = m < 0 ? "−" : "+";
  const a = Math.abs(m);
  return m === 0 ? "UTC" : `UTC${sign}${Math.floor(a / 60)}${a % 60 ? `:${String(a % 60).padStart(2, "0")}` : ""}`;
}

/** Every time zone as a choice, grouped by region, cities in plain words:
 *  "Los Angeles (UTC−8)" under America. */
export function timeZoneOptions(now = new Date()): Array<{ value: string; label: string; group: string }> {
  let zones: string[] = [];
  try {
    zones = (Intl as unknown as { supportedValuesOf?: (k: string) => string[] }).supportedValuesOf?.("timeZone") ?? [];
  } catch {
    zones = [];
  }
  if (!zones.length) zones = COMMON_ZONES;
  return zones
    .map((z) => {
      const [region, ...rest] = z.split("/");
      const place = (rest.length ? rest.join(", ") : region).replace(/_/g, " ");
      return { value: z, label: `${place} (${offsetLabel(z, now)})`, group: rest.length ? region.replace(/_/g, " ") : "Other" };
    })
    .sort((a, b) => a.group.localeCompare(b.group) || a.label.localeCompare(b.label));
}
