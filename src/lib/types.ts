// Shapes returned by the Rust core (see crates/prepro-core). Keep in sync.

export type Marking = "highlight" | "circle" | "asterisk" | "box" | "underline";

export interface CategoryStyle {
  id: string;
  label: string;
  color: string;
  marking: Marking;
}

export type DocumentKind =
  | "catalog"
  | "script"
  | "stripboard"
  | "shot_list"
  | "storyboard"
  | "equipment_list"
  | "call_sheet"
  | "comments";

export interface DocumentMeta {
  id: string;
  kind: DocumentKind;
  title: string;
  created_at: string;
}

export interface CategoryCount {
  category: CategoryStyle;
  count: number;
}

export interface ProjectSummary {
  title: string;
  path: string;
  documents: DocumentMeta[];
  categories: CategoryCount[];
  element_total: number;
  /** Paperwork this computer may only look at, in a shared project. */
  read_only: DocumentKind[];
  /** The same, one kind of paperwork at a time. */
  read_only_areas: Area[];
  /** This person's access in plain words, when shared through a server. */
  access: string | null;
  /** Pro tools this production turned on. */
  pro: ProTools;
}

/** Mirrors prepro_core::ProTools: hidden features a production turns on. */
export interface ProTools {
  /** The master switch; off hides every pro feature but keeps the choices. */
  enabled: boolean;
  /** Keys from crates/prepro-core/src/pro_features.json. */
  features: string[];
  /** Paperwork card keys (paperwork.ts) this production doesn't use. */
  hidden?: string[];
  /** Picked at setup: "student_short", "indie_feature", "union_shoot", or "". */
  kind?: string;
}

export interface Element {
  id: string;
  category: string;
  name: string;
  notes: string;
  /** Came from a script tag; flagged once no script tags it any more. */
  from_script?: boolean;
  /** Done in post (visual effects): off on-set lists, equipment, and call sheet needs; on the visual effects list. */
  in_post?: boolean;
}

export interface ElementPatch {
  category?: string;
  name?: string;
  notes?: string;
  from_script?: boolean;
  in_post?: boolean;
}

export type TagStatus = "suggested" | "accepted";

export interface SceneTag {
  category: string;
  /** The tag name: what the breakdown calls it. */
  name: string;
  element: string | null;
  status: TagStatus;
  /** The script's own words for it, once per spelling (empty when unknown). */
  words?: string[];
}

/** A script line that matches a search (prepro_core::script::TextHit). */
export interface TextHit {
  sid: string;
  /** The scene's place in the script, from 0. */
  scene: number;
  text: string;
}

export interface Scene {
  sid: string;
  number: string;
  heading: string;
  int_ext: string | null;
  set: string;
  time: string | null;
  eighths: number;
  tags: SceneTag[];
  speaking: string[];
  /** Script revisions that changed this scene, oldest first. */
  revised: string[];
  /** One line on what happens, typed by a person ("" when not set). */
  synopsis: string;
}

/** Mirrors prepro_core::Revision: one round of script changes, by paper color. */
export interface Revision {
  id: string;
  name: string;
  color: string;
  started: string;
  /** A copy from before it started is kept, so cancelling can put the words back. */
  can_revert: boolean;
}

export interface DraftChanges {
  changed: number;
  kept_tags: number;
  new_scenes: number;
  removed_scenes: number;
}

export interface ImportDraft extends ImportResult {
  changes: DraftChanges;
}

export interface ImportResult {
  document: DocumentMeta;
  scenes: number;
  suggestions: number;
}

export interface DepartmentItem {
  element: Element;
  scenes: string[];
  eighths: number;
}

/** Paper size for PDFs (prepro_pdf::Paper). */
export type Paper = "us-letter" | "a4";

/** A scene as a stripboard strip (prepro_core::SceneStrip). */
export interface SceneStrip {
  sid: string;
  script: string;
  number: string;
  heading: string;
  int_ext: string | null;
  set: string;
  time: string | null;
  eighths: number;
  cast: string[];
  /** The script's episode number, set only while the TV episodes pro tool is on. */
  episode: string | null;
  /** Cast ID number of each person in `cast`, side by side; null when not on the cast list. */
  cast_ids: (number | null)[];
  /** The scene's one-line synopsis ("" when not set). */
  synopsis: string;
  /** Estimated minutes to shoot it, if someone set one. */
  minutes?: number | null;
}

/** Mirrors prepro_core::Episode: a script and its episode number ("" when not set). */
/** Something that doesn't add up across the paperwork (a reminder, never a block). */
export interface Clash {
  severity: "clash" | "missing";
  kind: string;
  message: string;
  fix_in: "stripboard" | "people" | "equipment";
  day: string | null;
  /** The person or set it's about, so "Fix in" can open that row. */
  subject: string;
  /** Stays the same while the problem does, for "Mark as OK". */
  key: string;
  /** Marked as OK, so hidden unless asked for. */
  ok: boolean;
}

/** A saved version of the whole production (a named snapshot). */
export interface Version {
  id: string;
  name: string;
  saved_at: string;
  by: string;
  documents: number;
}

export interface Episode {
  script: string;
  title: string;
  number: string;
}

export type BoardStrip =
  | { kind: "scene"; scene: SceneStrip }
  | { kind: "missing"; sid: string }
  | { kind: "banner"; text: string };

export interface BoardDay {
  id: string;
  /** YYYY-MM-DD, or "" while not set. */
  date: string;
  notes: string;
  strips: BoardStrip[];
  eighths: number;
  /** Shot by the second unit (pro tool). */
  second_unit: boolean;
  /** 1-based day number within its unit. */
  number: number;
}

export interface Board {
  days: BoardDay[];
  unscheduled: SceneStrip[];
}

export interface DayPatch {
  date?: string | null;
  notes?: string | null;
  second_unit?: boolean | null;
}

export interface CastMember {
  element: Element;
  /** Cast ID number for call sheets. */
  number: number;
  /** True when a person typed the number. */
  number_fixed: boolean;
  actor: string;
  phone: string;
  email: string;
  scenes: string[];
  eighths: number;
  /** Under 18, for the rest and hours warnings (pro tool). */
  minor: boolean;
}

export interface CastPatch {
  /** "" clears a typed number. */
  number?: string;
  actor?: string;
  phone?: string;
  email?: string;
  minor?: boolean;
}

export interface Location {
  set: string;
  scenes: string[];
  address: string;
  contact: string;
  phone: string;
  parking: string;
  hospital: string;
  notes: string;
  /** Location packets (pro tool). */
  permit: string;
  directions: string;
  map_link: string;
  /** Where it is on the map ("45.52310, -122.67650"): typed, found by address lookup, or read from the map link. */
  position: string;
}

export type LocationPatch = Partial<Omit<Location, "set" | "scenes">>;

/** Mirrors prepro_core::Profile: the person using this computer. */
export interface Profile {
  /** Their main crew line (all zeros when only a sync server knows them). */
  id: string;
  name: string;
  /** Every job they hold, main one first. */
  roles: string[];
}

/** Mirrors prepro_core::ProfilePatch. */
export interface ProfilePatch {
  name?: string;
  /** Also directs. */
  director?: boolean;
}

export interface CrewMember {
  id: string;
  name: string;
  role: string;
  department: string;
  phone: string;
  email: string;
}

export type CrewPatch = Partial<Omit<CrewMember, "id">>;

export interface CallTimes {
  crew_call: string;
  shoot_call: string;
  lunch: string;
  wrap: string;
  weather: string;
  sunrise: string;
  sunset: string;
  /** The day's notes: the same field as the stripboard's notes for the day. */
  notes: string;
  /** Minutes between scenes (empty = 20), crew call to shooting call (60), last scene to wrap (30). */
  setup?: string;
  prep?: string;
  wrap_out?: string;
}

/** Crew or shooting call worked out from the other one and the prep time. */
export interface AutoCalls {
  crew_call: string;
  shoot_call: string;
}

export interface CastCall {
  element: string | null;
  number: number | null;
  character: string;
  actor: string;
  phone: string;
  scenes: string[];
  pickup: string;
  makeup: string;
  on_set: string;
}

export type CastCallPatch = Partial<Pick<CastCall, "pickup" | "makeup" | "on_set">>;

export interface CrewCall {
  member: CrewMember;
  /** "" means the general crew call. */
  call: string;
}

export interface DayNeeds {
  category: string;
  label: string;
  color: string;
  items: string[];
}

export interface CallSheet {
  day: string;
  day_number: number;
  day_count: number;
  /** Shot by the second unit; day numbers then count that unit's days. */
  second_unit: boolean;
  date: string;
  production: string;
  times: CallTimes;
  scenes: SceneStrip[];
  banners: string[];
  /** Where each banner sits: how many of the day's scenes come before it. */
  banner_before?: number[];
  eighths: number;
  locations: Location[];
  cast: CastCall[];
  crew: CrewCall[];
  needs: DayNeeds[];
  info: ProductionInfo;
  key_contacts: KeyContact[];
  /** Scene times, lunch, and wrap from time estimates, when every scene has one and a call time is set. */
  plan?: DayPlan | null;
  /** Sunrise and sunset worked out from the first location with a map position and the date. */
  sun?: SunTimes | null;
  auto?: AutoCalls;
}

/** Mirrors prepro_core::paging::PagesInfo: the script as printed pages. */
export interface PagesInfo {
  count: number;
  /** YYYY-MM-DD when page numbers were locked, or null. */
  locked_at: string | null;
  /** Pages added since locking, such as 12A. */
  added: string[];
}

/** Mirrors prepro_core::SunTimes. */
export interface SunTimes {
  sunrise: string;
  sunset: string;
  /** The location they were worked out for. */
  set: string;
}

/** Mirrors prepro_core::geo::Place: a match from the address lookup. */
export interface Place {
  label: string;
  position: { lat: number; lon: number };
}

/** Mirrors prepro_core::geo::Hospital. */
export interface Hospital {
  name: string;
  address: string;
  phone: string;
  km: number;
  emergency: boolean | null;
}

/** Mirrors prepro_core::Frame: one storyboard picture for a shot, made by a person. */
export interface Frame {
  id: string;
  shot: string;
  blob: string;
  mime: string;
  /** Drawn on the app's sketch pad, so it can be opened there again. */
  drawn: boolean;
  caption: string;
  available: boolean;
  /** The 3D blocking setup it was made from (blocking.ts Stage as JSON), or "". */
  stage: string;
}

/** Mirrors prepro_core::Overhead: a top-down plan of one setup (overhead.ts Plan as JSON). */
export interface Overhead {
  id: string;
  sid: string;
  shot: string | null;
  /** The storyboard frame whose 3D blocking it started from. */
  frame: string | null;
  title: string;
  plan: string;
  /** The drawing as SVG, kept for PDFs. */
  picture: string;
}

/** Mirrors prepro_core::OverheadPatch. An empty shot or frame clears the link. */
export interface OverheadPatch {
  title?: string;
  shot?: string;
  frame?: string;
  plan?: string;
  picture?: string;
}

/** The optional tagging model's state (src-tauri tagging.rs). */
export interface TaggingModelStatus {
  name: string;
  license: string;
  /** Approximate download size in bytes. */
  bytes: number;
  installed: boolean;
  busy: boolean;
}

export interface TaggingResult {
  /** Yjs update for the editor, base64. */
  update: string;
  /** New suggestions for phrases nothing tagged. */
  count: number;
  /** Word-list suggestions the model agreed with, moved, or set aside. */
  kept: number;
  moved: number;
  dropped: number;
  scenes: number;
}

/** Mirrors prepro_core::ProductionInfo: who's making the film, for paperwork headers. */
export interface ProductionInfo {
  company: string;
  address: string;
  phone: string;
  email: string;
  /** The production's icon on Home: a key from PRODUCTION_ICONS, and a color. */
  icon: string;
  color: string;
  /** A banner picture across the top of Home: a blob hash, or empty. */
  banner: string;
  /** A photo used as the production's icon instead of the preset one: a blob hash, or empty. */
  photo: string;
  /** A picture behind Home and every page, dimmed and blurred: a blob hash, or empty. */
  wallpaper: string;
  /** The shoot's time zone ("America/Los_Angeles"), for sunrise and sunset. */
  time_zone: string;
  /** How shots are boarded: pictures, drawings, or 3D blocking; empty until picked. */
  board_style: "" | "pictures" | "drawings" | "blocking";
}

export type ProductionInfoPatch = Partial<ProductionInfo>;

/** Mirrors prepro_core::KeyContact: a key crew member everyone may need to reach. */
export interface KeyContact {
  role: string;
  name: string;
  phone: string;
}

export interface Shot {
  id: string;
  sid: string;
  /** Scene number plus a letter: 12A, 12B… */
  number: string;
  size: string;
  angle: string;
  movement: string;
  lens: string;
  description: string;
  notes: string;
  done: boolean;
  /** Has visual effects added in post. */
  vfx?: boolean;
  /** What to film for the effects team: a clean background, green screen… */
  plate?: string;
  /** Lined script: paragraphs of the scene it films, "from-to" from the heading (0); empty = whole scene. */
  covers?: string;
  /** Lined script: who speaks off camera in this shot, comma separated. */
  off_camera?: string;
}

export type ShotPatch = Partial<Omit<Shot, "id" | "sid" | "number">>;

export interface SceneShots {
  scene: SceneStrip;
  shots: Shot[];
}

export interface EquipmentItem {
  id: string;
  department: string;
  name: string;
  quantity: string;
  vendor: string;
  /** YYYY-MM-DD or "". */
  pickup: string;
  return_date: string;
  cost: string;
  notes: string;
  element: string | null;
  /** Equipment costs (pro tool): the rate as typed and what it's per. */
  rate: string;
  rate_per: "day" | "week" | "flat";
  /** Days needed: pickup to return, or the whole shoot. */
  days: number | null;
  /** Rate x quantity x days (or weeks) in cents; without a rate, the cost if it's a number. */
  total_cents: number | null;
}

export type EquipmentPatch = Partial<Omit<EquipmentItem, "id" | "element" | "days" | "total_cents">>;

/** Mirrors prepro_core::FolderStatus. */
export interface FolderStatus {
  folder: string;
  /** Other computers that have written to the shared project. */
  others: number;
  last_sync: string | null;
  problem: string | null;
}

/** What the sync settings panel shows. */
export interface SyncStatus {
  folder: FolderStatus | null;
}

/** Mirrors prepro_core::SharedProject: a project found in a shared folder. */
export interface SharedProject {
  title: string;
  project_id: string;
  path: string;
  computers: number;
}

/** Sent when changes from another computer arrive. */
export interface RemoteChange {
  docs: string[];
  manifest: boolean;
}

/** Mirrors prepro_core::Access. Nothing ticked means view only. */
export interface Access {
  producer: boolean;
  script: boolean;
  breakdown: boolean;
  schedule: boolean;
  // Finer settings; left out, each follows breakdown (or schedule, for call sheets).
  people?: boolean | null;
  shot_list?: boolean | null;
  storyboards?: boolean | null;
  equipment?: boolean | null;
  call_sheets?: boolean | null;
}

/** Mirrors prepro_core::Area: one kind of paperwork someone may change. */
export type Area = "script" | "breakdown" | "people" | "shot_list" | "storyboards" | "equipment" | "schedule" | "call_sheets";

/** Mirrors prepro_sync::Member: one person on the server's crew list. */
export interface Member {
  id: string;
  name: string;
  email: string;
  /** Their crew role, e.g. "Gaffer". It sets their starting access. */
  role: string;
  access: Access;
  /** Their personal invite link: whoever has it can sign in as them. */
  link: string;
  alerts: boolean;
  /** When they first signed in with their link (RFC 3339); missing while invited but not joined yet. */
  joined?: string | null;
}

/** Mirrors prepro_sync::Present: someone connected right now. */
export interface Present {
  member: string;
  name: string;
  place: string;
}

/** Mirrors the app's ServerStatus. */
export interface ServerStatus {
  url: string | null;
  connected: boolean;
  server_name: string;
  my_name: string;
  access: Access | null;
  access_text: string;
  people: Present[];
  members: Member[];
  problem: string | null;
  mail: MailView | null;
  mail_result: [boolean, string] | null;
  /** `tailscale`: the same server through Tailscale, for crew in other places. */
  hosting: { address: string; setup_code: string; tailscale?: string | null } | null;
  /** People on the same Wi-Fi asking to join (producers only). */
  knocks: KnockView[];
  /** Disconnected on purpose; the link is kept for Reconnect. */
  paused: boolean;
  /** The server stopped this link (removed, or given a new one). */
  rejected: boolean;
}

/** Mirrors prepro_sync::protocol::KnockView: someone asking to join. */
export interface KnockView {
  id: string;
  name: string;
}

/** Mirrors src-tauri lan.rs: a production hosted on this network. */
export interface LanProduction {
  id: string;
  title: string;
  url: string;
}

/** Whether the producer let you in: waiting, in (with an invite link), or out. */
export interface KnockAnswer {
  state: "waiting" | "in" | "out";
  link: string | null;
}

/** What an invite link leads to, before joining. */
export interface InviteInfo {
  production: string;
  name: string;
  access: string;
  server: string;
}

/** The email account alerts go out from. The password is never sent back. */
export interface MailView {
  host: string;
  port: number;
  security: string;
  username: string;
  has_password: boolean;
  from: string;
}

/** What the producer types to set up alerts. An empty password keeps the saved one. */
export interface MailSettings {
  host: string;
  port: number;
  security: string;
  username: string;
  password: string;
  from: string;
}

/** Mirrors prepro_core::Comment. */
export interface Comment {
  id: string;
  /** What it's about: "scene:<sid>", "day:<id>", "shot:<id>", "element:<id>", "pin:<spot>"… */
  target: string;
  author: string;
  text: string;
  at: string;
  resolved: boolean;
  mentions: string[];
  /** The thread's first comment, for a reply. */
  parent: string | null;
  /** Where it was left, in words, for the all-comments view. */
  place: string;
  /** The app's link back to that page (a Nav as JSON). */
  link: string;
}

/** Mirrors prepro_core::NewComment. */
export interface NewComment {
  target: string;
  author: string;
  text: string;
  parent?: string | null;
  place?: string;
  link?: string;
}

/** Mirrors prepro_core::DoodMark: a mark set on a day someone doesn't work. */
export type DoodMark = "travel" | "hold" | "drop";

/** Mirrors prepro_core::DayOutOfDays. */
export interface DayOutOfDays {
  /** label: "Day 3", or "2nd unit day 1". */
  days: Array<{ id: string; date: string; label: string }>;
  rows: DoodRow[];
}

export interface DoodRow {
  element: string | null;
  number: number | null;
  character: string;
  actor: string;
  /** One code per day: SW, W, WF, SWF, PW, PWF, H, T, D or "". */
  cells: string[];
  work: number;
  hold: number;
  travel: number;
  total: number;
  start: string;
  finish: string;
}

/** Mirrors prepro_core::RestRules: the production's limits, in hours. */
export interface RestRules {
  crew_rest: number;
  cast_rest: number;
  minor_hours: number;
}

/** Mirrors prepro_core::ScheduleWarning. */
export interface ScheduleWarning {
  day: string;
  day_number: number;
  /** "Day 3", or "2nd unit day 1". */
  day_label: string;
  who: string;
  text: string;
}

export interface ScheduleVersion {
  id: string;
  name: string;
  /** When it was saved, RFC 3339. */
  saved: string;
  days: number;
  scenes: number;
}

export interface ScheduleVersions {
  /** The name of the live schedule. */
  current: string;
  /** Saved versions, newest first. */
  versions: ScheduleVersion[];
}

export interface SceneChange {
  sid: string;
  number: string;
  heading: string;
  /** Day number in the live schedule; null when not scheduled. */
  current_day: number | null;
  other_day: number | null;
}

export interface ScheduleCompare {
  current: string;
  other: string;
  current_days: number;
  other_days: number;
  current_end: string;
  other_end: string;
  changes: SceneChange[];
}

export interface Opened {
  name: string;
  /** RFC 3339, the first time they opened this version. */
  at: string;
}

export interface PublishedVersion {
  version: number;
  published_at: string;
  by: string;
  opened: Opened[];
}

export interface Publishing {
  day: string;
  /** Newest first. */
  versions: PublishedVersion[];
  /** The call sheet changed since the latest version was published. */
  changed: boolean;
  /** People on the latest version who haven't opened it yet. */
  not_opened: string[];
}

/** What happened to a scheduled scene; "unknown" until filled in. */
export type SceneStatus = "unknown" | "done" | "partial" | "not_shot";

export interface ActualTimes {
  crew_call: string;
  first_shot: string;
  lunch_start: string;
  lunch_end: string;
  camera_wrap: string;
  wrap: string;
}

export interface ReportScene {
  scene: SceneStrip;
  status: SceneStatus;
  shots_done: number;
  shots_total: number;
}

export interface ReportCast {
  element: string | null;
  character: string;
  actor: string;
  /** Planned, from the call sheet. */
  called: string;
  arrived: string;
  wrapped: string;
}

export interface DailyReport {
  day: string;
  day_number: number;
  day_count: number;
  second_unit: boolean;
  date: string;
  production: string;
  planned: CallTimes;
  actual: ActualTimes;
  scenes: ReportScene[];
  eighths_scheduled: number;
  eighths_done: number;
  shots_done: number;
  shots_total: number;
  cast: ReportCast[];
  delays: string;
  incidents: string;
  notes: string;
}

export type DailyReportPatch = Partial<ActualTimes & { delays: string; incidents: string; notes: string }>;

export interface RefImage {
  id: string;
  /** shot:<id>, element:<id> or location:<SET>. */
  target: string;
  blob: string;
  mime: string;
  name: string;
  caption: string;
  added_by: string;
  at: string;
  /** The picture is on this computer (it may still be copying). */
  available: boolean;
}

/** Mirrors prepro_core::sheet_import: lists that can come in from a spreadsheet. */
export type ListKind = "cast" | "crew" | "locations" | "equipment";

export interface ImportField {
  key: string;
  label: string;
  /** Column index, or null for "not in this file". */
  column: number | null;
}

export interface ImportSheet {
  name: string;
  headers: string[];
  fields: ImportField[];
  rows: string[][];
}

export interface ImportReport {
  added: number;
  updated: number;
  skipped: number;
}

/** Mirrors prepro_core::DayPlan. */
export interface DayPlan {
  starts: string[];
  lunch: string | null;
  /** Index of the scene lunch comes right before. */
  lunch_before: number | null;
  /** When the last scene ends; wrap adds the wrap time. */
  end?: string;
  wrap: string;
  /** When each banner starts, side by side with the call sheet's banners. */
  banner_times?: string[];
}

/** How a category's suggestions fared in review (core review_stats.rs). */
export interface ReviewStat {
  category: string;
  /** "words" (the word list) or "model" (found or checked by the tagging model). */
  source: "words" | "model";
  accepted: number;
  /** Accepted as another category. */
  changed: number;
  rejected: number;
}

/** One performer's times on an actor time sheet (core exhibit_g.rs). */
export interface ActorTimes {
  element: string | null;
  number: number | null;
  character: string;
  actor: string;
  /** From the day out of days: "SW", "W", "WF", "SWF", "PW", "PWF", or "H". */
  status: string;
  /** Planned, from the call sheet. */
  called: string;
  makeup_in: string;
  on_set: string;
  meal1_out: string;
  meal1_in: string;
  meal2_out: string;
  meal2_in: string;
  dismissed: string;
  makeup_out: string;
  stunt: string;
  outfits: string;
  /** Meal penalties from the typed times; null until there's a start time. */
  penalties: number | null;
}

export interface ExhibitG {
  day: string;
  day_number: number;
  day_count: number;
  second_unit: boolean;
  date: string;
  production: string;
  rows: ActorTimes[];
  penalties: number;
}

export type ActorTimesPatch = Partial<Pick<ActorTimes, "makeup_in" | "on_set" | "meal1_out" | "meal1_in" | "meal2_out" | "meal2_in" | "dismissed" | "makeup_out" | "stunt" | "outfits">>;

/** What Ctrl+Z (or Ctrl+Shift+Z) did; mirrors the desktop app's UndoState. */
export interface UndoState {
  done: boolean;
  can_undo: boolean;
  can_redo: boolean;
}
