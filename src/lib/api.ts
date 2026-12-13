import { tracked } from "./saveStatus.svelte";
// The one place the UI talks to the Rust core. In a plain browser it falls
// back to the in-memory mock so the UI can be developed and tested anywhere.

import { invoke, isTauri } from "@tauri-apps/api/core";
import { formalName, rememberFolder, suggestPath } from "./fileNames";
import { pickedBytes } from "./base64";
import { mock } from "./mock";
import type {
  Hospital,
  PagesInfo,
  Place,
  TaggingModelStatus,
  TaggingResult,
  Frame,
  Overhead,
  OverheadPatch,
  ReviewStat,
  ExhibitG,
  ActorTimesPatch,
  ProductionInfo,
  ProductionInfoPatch,
  RestRules,
  ScheduleWarning,
  ScheduleVersions,
  Publishing,
  DailyReport,
  RefImage,
  DailyReportPatch,
  SceneStatus,
  ScheduleCompare,
  Revision,
  ListKind,
  ImportField,
  ImportSheet,
  ImportReport,
  Episode,
  Version,
  Clash,
  DayOutOfDays,
  DoodMark,
  ProTools,
  Board,
  EquipmentItem,
  EquipmentPatch,
  SceneShots,
  KnockAnswer,
  LanProduction,
  Shot,
  ShotPatch,
  CallSheet,
  CallTimes,
  CastCallPatch,
  CastMember,
  CastPatch,
  CrewMember,
  CrewPatch,
  Location,
  LocationPatch,
  CategoryStyle,
  DayPatch,
  DepartmentItem,
  DocumentKind,
  DocumentMeta,
  Element,
  ElementPatch,
  ImportResult,
  ImportDraft,
  Paper,
  ProjectSummary,
  Scene,
  TextHit,
  SharedProject,
  SyncStatus,
  Access,
  InviteInfo,
  Member,
  ServerStatus,
  MailSettings,
  MailView,
  Comment,
  NewComment,
  Profile,
  ProfilePatch,
  UndoState,
} from "./types";

export const inDesktopApp = isTauri();

async function call<T>(cmd: keyof typeof mock, args: Record<string, unknown> = {}): Promise<T> {
  return tracked(cmd, () => send<T>(cmd, args));
}

async function send<T>(cmd: keyof typeof mock, args: Record<string, unknown>): Promise<T> {
  if (inDesktopApp) return invoke<T>(cmd, args);
  // Mirror the desktop app: errors arrive as rejected promises with a message.
  try {
    return (mock[cmd] as (a: unknown) => T)(args);
  } catch (e) {
    throw e instanceof Error ? e.message : String(e);
  }
}

export const api = {
  defaultPalette: () => call<CategoryStyle[]>("default_palette"),
  createProject: (path: string, title: string) => call<ProjectSummary>("create_project", { path, title }),
  openProject: (path: string) => call<ProjectSummary>("open_project", { path }),
  openSample: (days: [string, string, string, string]) => call<ProjectSummary>("open_sample", { days }),
  closeProject: () => call<void>("close_project"),
  summary: () => call<ProjectSummary>("project_summary"),
  listElements: () => call<Element[]>("list_elements"),
  unusedElements: () => call<string[]>("unused_elements"),
  searchElements: (text: string) => call<Element[]>("search_elements", { text }),
  addElement: (category: string, name: string, notes = "") =>
    call<Element>("add_element", { category, name, notes }),
  updateElement: (id: string, patch: ElementPatch) => call<Element>("update_element", { id, patch }),
  removeElement: (id: string) => call<void>("remove_element", { id }),
  addDocument: (kind: DocumentKind, title: string) => call<DocumentMeta>("add_document", { kind, title }),
  setPalette: (palette: CategoryStyle[]) => call<ProjectSummary>("set_palette", { palette }),
  setProTools: (pro: ProTools) => call<ProjectSummary>("set_pro_tools", { pro }),
  /** Name to watermark the next PDFs with; null for none. */
  setPdfWatermark: (name: string | null) => call<void>("set_pdf_watermark", { name }),
  restRules: () => call<RestRules>("rest_rules"),
  setRestRules: (rules: RestRules) => call<RestRules>("set_rest_rules", { rules }),
  scheduleWarnings: () => call<ScheduleWarning[]>("schedule_warnings"),
  clashes: () => call<Clash[]>("list_clashes"),
  /** Steps back the last change to lists, tables, or the stripboard. */
  undo: () => call<UndoState>("undo"),
  /** Puts back the last change undone. */
  redo: () => call<UndoState>("redo"),
  /** While the script editor is open, its changes stay out of Ctrl+Z on other pages. */
  setUndoPaused: (paused: boolean) => call<UndoState>("set_undo_paused", { paused }),
  setClashOk: (key: string, ok: boolean) => call<Clash[]>("set_clash_ok", { key, ok }),
  scheduleVersions: () => call<ScheduleVersions>("schedule_versions"),
  saveScheduleVersion: (name: string) => call<ScheduleVersions>("save_schedule_version", { name }),
  switchScheduleVersion: (id: string) => call<Board>("switch_schedule_version", { id }),
  renameScheduleVersion: (id: string | null, name: string) => call<ScheduleVersions>("rename_schedule_version", { id, name }),
  deleteScheduleVersion: (id: string) => call<ScheduleVersions>("delete_schedule_version", { id }),
  compareScheduleVersion: (id: string) => call<ScheduleCompare>("compare_schedule_version", { id }),
  dayOutOfDays: () => call<DayOutOfDays>("day_out_of_days"),
  setDoodMark: (day: string, element: string | null, character: string, mark: DoodMark | null) =>
    call<DayOutOfDays>("set_dood_mark", { day, element, character, mark }),
  exportDoodPdf: (path: string, paper: Paper) => call<void>("export_dood_pdf", { path, paper }),
  resolveElement: (category: string, name: string) => call<Element>("resolve_element", { category, name }),
  importScript: (source: string, fileName: string) => call<ImportResult>("import_script", { source, fileName }),
  /** A PDF or Word script, as base64 bytes. */
  newScript: (title: string) => call<ImportResult>("new_script", { title }),
  removeScript: (id: string) => call<void>("remove_script", { id }),
  importScriptFile: (data: string, fileName: string) => call<ImportResult>("import_script_file", { data, fileName }),
  importDraft: (id: string, source: string) => call<ImportDraft>("import_draft", { id, source }),
  importDraftFile: (id: string, data: string) => call<ImportDraft>("import_draft_file", { id, data }),
  docState: (id: string) => call<string>("doc_state", { id }),
  applyUpdate: (id: string, update: string) => call<void>("apply_update", { id, update }),
  taggingModelStatus: () => call<TaggingModelStatus>("tagging_model_status"),
  downloadTaggingModel: () => call<void>("download_tagging_model"),
  cancelTaggingModel: () => call<void>("cancel_tagging_model"),
  removeTaggingModel: () => call<void>("remove_tagging_model"),
  runTaggingModel: (id: string) => call<TaggingResult>("run_tagging_model", { id }),
  suggestTags: (id: string) => call<{ update: string; count: number }>("suggest_tags", { id }),
  scenes: (id: string) => call<Scene[]>("list_scenes", { id }),
  searchScript: (id: string, query: string) => call<TextHit[]>("search_script", { id, query }),
  revisions: (id: string) => call<Revision[]>("script_revisions", { id }),
  startRevision: (id: string, before?: string) => call<Revision[]>("start_revision", { id, before: before ?? null }),
  cancelRevision: (id: string) => call<Revision[]>("cancel_revision", { id }),
  revisionBefore: (id: string) => call<string | null>("revision_before", { id }),
  episodes: () => call<Episode[]>("list_episodes"),
  versions: () => call<Version[]>("list_versions"),
  saveVersion: (name: string, by: string) => call<Version>("save_version", { name, by }),
  renameVersion: (id: string, name: string) => call<Version>("rename_version", { id, name }),
  deleteVersion: (id: string) => call<void>("delete_version", { id }),
  openVersionAsCopy: (id: string) => call<ProjectSummary>("open_version_as_copy", { id }),
  setEpisode: (id: string, number: string) => call<Episode[]>("set_episode", { id, number }),
  department: (category: string) => call<DepartmentItem[]>("department", { category }),
  board: () => call<Board>("board"),
  addShootDay: (date = "") => call<Board>("add_shoot_day", { date }),
  updateShootDay: (id: string, patch: DayPatch) => call<Board>("update_shoot_day", { id, patch }),
  removeShootDay: (id: string) => call<Board>("remove_shoot_day", { id }),
  moveShootDay: (id: string, to: number) => call<Board>("move_shoot_day", { id, to }),
  /** `day: null` takes the scene off the board. */
  moveStrip: (sid: string, day: string | null, index: number) => call<Board>("move_strip", { sid, day, index }),
  addBanner: (day: string, index: number, text: string) => call<Board>("add_banner", { day, index, text }),
  removeBanner: (day: string, index: number) => call<Board>("remove_banner", { day, index }),
  moveBanner: (fromDay: string, from: number, toDay: string, to: number) =>
    call<Board>("move_banner", { fromDay, from, toDay, to }),
  exportSchedulePdf: (path: string, paper: Paper) => call<void>("export_schedule_pdf", { path, paper }),
  castList: () => call<CastMember[]>("cast_list"),
  updateCast: (element: string, patch: CastPatch) => call<CastMember[]>("update_cast", { element, patch }),
  locations: () => call<Location[]>("locations"),
  updateLocation: (set: string, patch: LocationPatch) => call<Location[]>("update_location", { set, patch }),
  crew: () => call<CrewMember[]>("crew"),
  /** You, on this computer; `knownAs` is the name a sync server knows you by. */
  me: (knownAs?: string) => call<Profile | null>("me", { knownAs: knownAs || null }),
  setMe: (patch: ProfilePatch) => call<Profile>("set_me", { patch }),
  addCrew: (patch: CrewPatch) => call<CrewMember[]>("add_crew", { patch }),
  updateCrew: (id: string, patch: CrewPatch) => call<CrewMember[]>("update_crew", { id, patch }),
  removeCrew: (id: string) => call<CrewMember[]>("remove_crew", { id }),
  /** Dragged order. Cast order also sets the cast ID numbers (1, 2, 3…). */
  reorderCast: (elements: string[]) => call<CastMember[]>("reorder_cast", { elements }),
  reorderCrew: (ids: string[]) => call<CrewMember[]>("reorder_crew", { ids }),
  reorderLocations: (sets: string[]) => call<Location[]>("reorder_locations", { sets }),
  productionInfo: () => call<ProductionInfo>("production_info"),
  updateProductionInfo: (patch: ProductionInfoPatch) => call<ProductionInfo>("update_production_info", { patch }),
  setProductionBanner: (data: string) => call<ProductionInfo>("set_production_banner", { data }),
  setProductionPhoto: (data: string) => call<ProductionInfo>("set_production_photo", { data }),
  setProductionWallpaper: (data: string) => call<ProductionInfo>("set_production_wallpaper", { data }),
  setSynopsis: (sid: string, text: string) => call<void>("set_synopsis", { sid, text }),
  setEstimate: (sid: string, minutes: number | null) => call<void>("set_estimate", { sid, minutes }),
  exportContactsPdf: (path: string, paper: Paper) => call<void>("export_contacts_pdf", { path, paper }),
  callSheet: (day: string) => call<CallSheet>("call_sheet", { day }),
  /** Online lookups, off until the person turns them on (prefs.onlineLookups). */
  lookupAddress: (address: string) => call<Place[]>("lookup_address", { address }),
  findHospitals: (lat: number, lon: number) => call<Hospital[]>("find_hospitals", { lat, lon }),
  fetchForecast: (lat: number, lon: number, date: string) => call<string | null>("fetch_forecast", { lat, lon, date }),
  updateCallTimes: (day: string, patch: Partial<CallTimes>) => call<CallSheet>("update_call_times", { day, patch }),
  updateCastCall: (day: string, element: string | null, character: string, patch: CastCallPatch) =>
    call<CallSheet>("update_cast_call", { day, element, character, patch }),
  updateCrewCall: (day: string, crew: string, callTime: string) => call<CallSheet>("update_crew_call", { day, crew, call: callTime }),
  exportCallSheetPdf: (day: string, path: string, paper: Paper) => call<void>("export_call_sheet_pdf", { day, path, paper }),
  publishCallSheet: (day: string, by: string) => call<Publishing>("publish_call_sheet", { day, by }),
  callSheetPublishing: (day: string) => call<Publishing>("call_sheet_publishing", { day }),
  /** Shoot days whose call sheet was sent out at least once. */
  sentCallSheets: () => call<string[]>("sent_call_sheets"),
  dailyReport: (day: string) => call<DailyReport>("daily_report", { day }),
  updateDailyReport: (day: string, patch: DailyReportPatch) => call<DailyReport>("update_daily_report", { day, patch }),
  setReportScene: (day: string, sid: string, status: SceneStatus) => call<DailyReport>("set_report_scene", { day, sid, status }),
  setReportCast: (day: string, element: string | null, character: string, arrived: string | null, wrapped: string | null) =>
    call<DailyReport>("set_report_cast", { day, element, character, arrived, wrapped }),
  exhibitG: (day: string) => call<ExhibitG>("exhibit_g", { day }),
  setActorTimes: (day: string, element: string | null, character: string, patch: ActorTimesPatch) =>
    call<ExhibitG>("set_actor_times", { day, element, character, patch }),
  exportExhibitGPdf: (day: string, path: string, paper: Paper) => call<void>("export_exhibit_g_pdf", { day, path, paper }),
  exportDailyReportPdf: (day: string, path: string, paper: Paper) => call<void>("export_daily_report_pdf", { day, path, paper }),
  referenceImages: (target: string | null) => call<RefImage[]>("reference_images", { target }),
  referenceImageCounts: () => call<Record<string, number>>("reference_image_counts"),
  addReferenceImage: (target: string, data: string, name: string, by: string) => call<RefImage[]>("add_reference_image", { target, data, name, by }),
  setReferenceCaption: (id: string, caption: string) => call<RefImage[]>("set_reference_caption", { id, caption }),
  removeReferenceImage: (id: string) => call<RefImage[]>("remove_reference_image", { id }),
  storeManaged: () => call<boolean>("store_managed"),
  imageData: (blob: string) => call<string>("image_data", { blob }),
  frames: () => call<Frame[]>("storyboard_frames"),
  reviewStats: () => call<ReviewStat[]>("review_stats"),
  addFrame: (shot: string, data: string, drawn: boolean) => call<Frame[]>("add_frame", { shot, data, drawn }),
  replaceFrame: (id: string, data: string, drawn: boolean) => call<Frame[]>("replace_frame", { id, data, drawn }),
  setFrameCaption: (id: string, caption: string) => call<Frame[]>("set_frame_caption", { id, caption }),
  setFrameStage: (id: string, stage: string) => call<Frame[]>("set_frame_stage", { id, stage }),
  moveFrame: (id: string, index: number) => call<Frame[]>("move_frame", { id, index }),
  removeFrame: (id: string) => call<Frame[]>("remove_frame", { id }),
  exportStoryboardPdf: (path: string, paper: Paper) => call<void>("export_storyboard_pdf", { path, paper }),
  exportLocationPacketsPdf: (set: string | null, path: string, paper: Paper) => call<void>("export_location_packets_pdf", { set, path, paper }),
  exportPublishedCallSheetPdf: (day: string, version: number, path: string, paper: Paper) =>
    call<void>("export_published_call_sheet_pdf", { day, version, path, paper }),
  shotList: () => call<SceneShots[]>("shot_list"),
  overheads: (sid?: string) => call<Overhead[]>("overheads", { sid: sid ?? null }),
  /** Overhead departments this person places gear for; null = all. */
  myGearDepartments: () => call<string[] | null>("my_gear_departments"),
  addOverhead: (sid: string, patch: OverheadPatch) => call<Overhead>("add_overhead", { sid, patch }),
  updateOverhead: (id: string, patch: OverheadPatch) => call<Overhead>("update_overhead", { id, patch }),
  removeOverhead: (id: string) => call<void>("remove_overhead", { id }),
  exportOverheadsPdf: (path: string, paper: Paper, sid?: string) => call<void>("export_overheads_pdf", { sid: sid ?? null, path, paper }),
  orphanShots: () => call<Shot[]>("orphan_shots"),
  addShot: (sid: string, patch: ShotPatch) => call<SceneShots[]>("add_shot", { sid, patch }),
  updateShot: (id: string, patch: ShotPatch) => call<SceneShots[]>("update_shot", { id, patch }),
  removeShot: (id: string) => call<SceneShots[]>("remove_shot", { id }),
  moveShot: (id: string, to: number) => call<SceneShots[]>("move_shot", { id, to }),
  exportShotListPdf: (path: string, paper: Paper) => call<void>("export_shot_list_pdf", { path, paper }),
  /** Printed pages: locked page numbers, and PDFs of the script as pages. */
  pagesInfo: (script: string) => call<PagesInfo>("pages_info", { script }),
  lockPages: (script: string, lock: boolean) => call<PagesInfo>("lock_pages", { script, lock }),
  exportScriptPdf: (script: string, kind: "plain" | "actor" | "lined", actor: string | null, path: string, paper: Paper, filmedOnly = false) =>
    call<void>("export_script_pdf", { script, kind, actor, filmedOnly, path, paper }),
  exportSidesPdf: (day: string, path: string, paper: Paper) => call<void>("export_sides_pdf", { day, path, paper }),
  equipment: () => call<EquipmentItem[]>("equipment"),
  addEquipment: (patch: EquipmentPatch) => call<EquipmentItem[]>("add_equipment", { patch }),
  updateEquipment: (id: string, patch: EquipmentPatch) => call<EquipmentItem[]>("update_equipment", { id, patch }),
  removeEquipment: (id: string) => call<EquipmentItem[]>("remove_equipment", { id }),
  equipmentFromBreakdown: (category: string, department: string) =>
    call<{ items: EquipmentItem[]; added: number }>("equipment_from_breakdown", { category, department }),
  exportEquipmentPdf: (path: string, paper: Paper) => call<void>("export_equipment_pdf", { path, paper }),
  exportBreakdownPdf: (id: string, path: string, includeSuggested: boolean, paper: Paper) =>
    call<void>("export_breakdown_pdf", { id, path, includeSuggested, paper }),
  exportDepartmentPdf: (category: string, path: string, paper: Paper) =>
    call<void>("export_department_pdf", { category, path, paper }),
  syncStatus: () => call<SyncStatus>("sync_status"),
  shareToFolder: (folder: string) => call<SyncStatus>("share_to_folder", { folder }),
  stopFolderSync: () => call<SyncStatus>("stop_folder_sync"),
  findSharedProjects: (folder: string) => call<SharedProject[]>("find_shared_projects", { folder }),
  joinSharedProject: (shared: string, path: string) =>
    call<ProjectSummary>("join_shared_project", { shared, path }),
  serverStatus: () => call<ServerStatus>("server_status"),
  hostHere: (name: string, email: string) => call<ServerStatus>("host_here", { name, email }),
  connectServer: (url: string, setupCode: string, name: string, email: string) =>
    call<ServerStatus>("connect_server", { url, setupCode, name, email }),
  stopServerSync: () => call<ServerStatus>("stop_server_sync"),
  reconnectServer: () => call<ServerStatus>("reconnect_server"),
  leaveProduction: () => call<ServerStatus>("leave_production"),
  checkInvite: (link: string) => call<InviteInfo>("check_invite", { link }),
  joinWithLink: (link: string, path: string) => call<ProjectSummary>("join_with_link", { link, path }),
  /** Productions hosted on this Wi-Fi (listens for a couple of seconds). */
  lanProductions: () => call<LanProduction[]>("lan_productions"),
  /** Asks to join one; returns the request id. */
  lanKnock: (url: string, project: string, name: string) => call<string>("lan_knock", { url, project, name }),
  lanKnockStatus: (url: string, id: string) => call<KnockAnswer>("lan_knock_status", { url, id }),
  /** Names on the team that haven't joined yet, to claim when asking to join. */
  lanNames: (url: string, project: string) => call<string[]>("lan_names", { url, project }),
  /** Producer: let someone in with a job, or turn them away (null). */
  answerKnock: (knock: string, role: string | null, person: string | null = null) => call<void>("answer_knock", { knock, role, person }),
  setPlace: (place: string) => call<void>("set_place", { place }),
  sendCursor: (doc: string, data: string) => call<void>("send_cursor", { doc, data }),
  members: () => call<Member[]>("members"),
  /** Leave out `access` to use the role's starting access. */
  invite: (name: string, email: string, role: string, access?: Access) =>
    call<Member[]>("invite", { name, email, role, access: access ?? null }),
  /** A new role without `access` resets their access to the role's. */
  updateMember: (member: string, change: { role?: string; access?: Access; alerts?: boolean; email?: string }) =>
    call<Member[]>("update_member", { member, role: change.role ?? null, access: change.access ?? null, alerts: change.alerts ?? null, email: change.email ?? null }),
  removeMember: (member: string) => call<Member[]>("remove_member", { member }),
  newLink: (member: string) => call<Member[]>("new_link", { member }),
  prepareListImport: (path: string, kind: ListKind) => call<ImportSheet[]>("prepare_list_import", { path, kind }),
  importList: (kind: ListKind, fields: ImportField[], rows: string[][]) => call<ImportReport>("import_list", { kind, fields, rows }),
  getMail: () => call<MailView | null>("get_mail"),
  setMail: (settings: MailSettings | null) => call<MailView | null>("set_mail", { settings }),
  testMail: (to: string) => call<string>("test_mail", { to }),
  sendInvite: (member: string) => call<string>("send_invite", { member }),
  comments: (target?: string) => call<Comment[]>("comments", { target: target ?? null }),
  commentCounts: () => call<Record<string, number>>("comment_counts"),
  addComment: (comment: NewComment) => call<Comment[]>("add_comment", { comment }),
  /** Profile pictures: lowercased name → picture blob. */
  avatars: () => call<Record<string, string>>("avatars"),
  setAvatar: (name: string, data: string | null) => call<Record<string, string>>("set_avatar", { name, data }),
  /** Each person's color: lowercased name → "#rrggbb". */
  personColors: () => call<Record<string, string>>("person_colors"),
  /** Names an @mention can pick from. */
  mentionNames: () => call<string[]>("mention_names"),
  setPersonColor: (name: string, color: string | null) => call<Record<string, string>>("set_person_color", { name, color }),
  resolveComment: (id: string, resolved: boolean) => call<Comment[]>("resolve_comment", { id, resolved }),
  removeComment: (id: string) => call<Comment[]>("remove_comment", { id }),
};

/** Asks for a folder. Only works in the desktop app. */
/** Asks for a spreadsheet file to open. Desktop app only. */
export async function pickSpreadsheet(): Promise<string | null> {
  if (!inDesktopApp) throw new Error("importing a spreadsheet needs the desktop app");
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({
    multiple: false,
    filters: [{ name: "Spreadsheets", extensions: ["csv", "tsv", "txt", "xlsx", "xls", "ods"] }],
  });
  return typeof picked === "string" ? picked : null;
}

/** Script files the app reads, for the file chooser. */
export const SCRIPT_EXTENSIONS = ["fountain", "spmd", "txt", "fdx", "pdf", "docx", "doc"];

/**
 * Asks for a script file with the system's own chooser and reads it. Desktop
 * app only: the web page's file picker on Linux showed only plain text files.
 */
export async function pickScriptFile(): Promise<File | null> {
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({
    multiple: false,
    filters: [
      { name: "Scripts (PDF, Word, Final Draft, Fountain, text)", extensions: SCRIPT_EXTENSIONS },
      { name: "All files", extensions: ["*"] },
    ],
  });
  if (typeof picked !== "string") return null;
  const raw = await invoke<ArrayBuffer | ArrayBufferView | number[]>("read_picked_file", { path: picked });
  return new File([pickedBytes(raw)], picked.split(/[\\/]/).pop() ?? picked);
}

export async function pickFolder(): Promise<string | null> {
  if (!inDesktopApp) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({ directory: true, multiple: false });
  return typeof picked === "string" ? picked : null;
}

/**
 * Asks where to save, then writes the PDF there. Returns the path, or null if
 * the person cancelled. In a plain browser there is no file system, so this
 * opens the print dialog instead (which can also save as PDF).
 */
export async function savePdf(suggestedName: string, write: (path: string) => Promise<void>, date = ""): Promise<string | null> {
  if (!inDesktopApp) {
    print();
    return null;
  }
  const { save } = await import("@tauri-apps/plugin-dialog");
  const path = await save({
    defaultPath: suggestPath(formalName(suggestedName, date) + ".pdf"),
    filters: [{ name: "PDF", extensions: ["pdf"] }],
  });
  if (!path) return null;
  rememberFolder(path);
  await write(path);
  return path;
}

/**
 * "Save a package": every PDF for one shoot day (or, with no day, the whole
 * production) in one zip, or joined into one PDF when `combined`. Returns the path and how many PDFs went in, or
 * null if the person cancelled. Needs the desktop app.
 */
export async function savePackage(suggestedName: string, day: string | null, paper: Paper, date = "", combined = false): Promise<{ path: string; count: number } | null> {
  if (!inDesktopApp) throw new Error("saving a package needs the desktop app");
  const { save } = await import("@tauri-apps/plugin-dialog");
  const ext = combined ? "pdf" : "zip";
  const path = await save({
    defaultPath: suggestPath(formalName(suggestedName, date) + "." + ext),
    filters: [combined ? { name: "PDF", extensions: ["pdf"] } : { name: "Zip", extensions: ["zip"] }],
  });
  if (!path) return null;
  rememberFolder(path);
  await call<void>("set_pdf_watermark", { name: null });
  const count = await call<number>("export_package", { day, path, paper, combined });
  return { path, count };
}

/**
 * Asks where to save a spreadsheet, then writes it. `kind` picks the file type.
 * Returns the path, or null if the person cancelled. Needs the desktop app.
 */
export async function saveSpreadsheet(suggestedName: string, kind: "csv" | "xlsx", table: string | null): Promise<string | null> {
  if (!inDesktopApp) throw new Error("saving a spreadsheet needs the desktop app");
  const { save } = await import("@tauri-apps/plugin-dialog");
  const path = await save({
    defaultPath: suggestPath(formalName(suggestedName) + "." + kind),
    filters: [kind === "csv" ? { name: "CSV", extensions: ["csv"] } : { name: "Excel", extensions: ["xlsx"] }],
  });
  if (!path) return null;
  rememberFolder(path);
  await call<void>("export_spreadsheet", { path, table });
  return path;
}

/** Asks where to save, then writes the script as a Final Draft file. */
export async function saveFinalDraft(id: string, title: string): Promise<string | null> {
  if (!inDesktopApp) throw new Error("saving a Final Draft file needs the desktop app");
  const { save } = await import("@tauri-apps/plugin-dialog");
  const path = await save({
    defaultPath: suggestPath(formalName(title, "", false) + ".fdx"),
    filters: [{ name: "Final Draft", extensions: ["fdx"] }],
  });
  if (!path) return null;
  rememberFolder(path);
  await call<void>("export_fdx", { id, path });
  return path;
}

/** Turns any thrown value into a sentence for the UI. */
export function errorText(e: unknown): string {
  const s = e instanceof Error ? e.message : String(e);
  return s.charAt(0).toUpperCase() + s.slice(1);
}
