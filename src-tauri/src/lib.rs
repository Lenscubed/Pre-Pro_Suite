//! Tauri shell: a thin layer of commands over `prepro_core::Workspace`.
//! No paperwork logic lives here, so it can be tested without a window.

use std::sync::Mutex;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use prepro_core::Uuid;
use prepro_core::catalog::ElementPatch;
use prepro_core::{
    Board, CallSheet, CallTimesPatch, CastCallPatch, CastMember, CastPatch, CategoryStyle, Comment,
    CrewMember, CrewPatch, DayPatch, DepartmentItem, DocumentKind, DocumentMeta, Element,
    EquipmentItem, EquipmentPatch, ImportResult, Location, LocationPatch, ProjectSummary, Scene,
    SceneShots, ShotPatch, Workspace,
};
use prepro_pdf::Paper;
use tauri::State;

mod lan;
mod lookups;
mod package;
mod remote;
mod sync;
mod tagging;

/// The open project, if any, and how it syncs. One project per window for now.
///
/// Lock order: `folder` before `ws`, always, so the sync loop and commands
/// never deadlock.
#[derive(Default)]
pub(crate) struct AppState {
    pub(crate) ws: Mutex<Option<Workspace>>,
    pub(crate) folder: Mutex<sync::FolderState>,
    pub(crate) remote: remote::RemoteState,
    /// Name to watermark PDFs with (the "Watermarked PDFs" pro tool).
    pub(crate) watermark: Mutex<Option<String>>,
    /// The optional tagging model.
    pub(crate) tagging: tagging::TaggingState,
}

type CmdResult<T> = Result<T, String>;

const UNAVAILABLE: &str = "the app state is unavailable";

fn with_ws<T>(
    state: &State<AppState>,
    f: impl FnOnce(&mut Workspace) -> prepro_core::Result<T>,
) -> CmdResult<T> {
    let mut guard = state.ws.lock().map_err(|_| UNAVAILABLE.to_string())?;
    let ws = guard.as_mut().ok_or("no project is open")?;
    // Whatever the command changes becomes one Ctrl+Z step.
    ws.undo_begin();
    let out = f(ws);
    ws.undo_end();
    out.map_err(|e| e.to_string())
}

#[tauri::command]
fn default_palette() -> Vec<CategoryStyle> {
    prepro_core::default_palette()
}

/// Makes a PDF, watermarked with the name set by `set_pdf_watermark`.
fn marked(
    state: &State<AppState>,
    f: impl FnOnce() -> prepro_pdf::Result<Vec<u8>>,
) -> CmdResult<Vec<u8>> {
    let name = state
        .watermark
        .lock()
        .map(|w| w.clone())
        .unwrap_or_default();
    prepro_pdf::watermarked(name.as_deref(), f).map_err(|e| e.to_string())
}

/// The name to watermark the next PDFs with (pro tool); `None` for none.
#[tauri::command]
fn set_pdf_watermark(state: State<AppState>, name: Option<String>) {
    if let Ok(mut w) = state.watermark.lock() {
        *w = name;
    }
}

/// Makes `ws` the open project, stopping any sync of the previous one and
/// resuming this one's.
pub(crate) fn set_open(
    app: &tauri::AppHandle,
    state: &State<'_, AppState>,
    ws: Option<Workspace>,
) -> CmdResult<()> {
    state.remote.stop();
    let mut folder = state.folder.lock().map_err(|_| UNAVAILABLE)?;
    let mut guard = state.ws.lock().map_err(|_| UNAVAILABLE)?;
    folder.stop();
    *guard = ws;
    if let Some(ws) = guard.as_mut() {
        folder.resume(ws);
        state.remote.resume(app, ws);
    }
    Ok(())
}

#[tauri::command]
fn create_project(
    app: tauri::AppHandle,
    state: State<AppState>,
    path: String,
    title: String,
) -> CmdResult<ProjectSummary> {
    let ws = Workspace::create(&path, &title).map_err(|e| e.to_string())?;
    let summary = ws.summary().map_err(|e| e.to_string())?;
    set_open(&app, &state, Some(ws))?;
    Ok(summary)
}

/// Opens the sample production, making it the first time (or after the
/// person deleted it). `days` are the dates of its four shoot days.
#[tauri::command]
fn open_sample(
    app: tauri::AppHandle,
    state: State<AppState>,
    days: [String; 4],
) -> CmdResult<ProjectSummary> {
    use tauri::Manager;
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("Sample production");
    let ws = if dir.join(prepro_core::project::MANIFEST_FILE).exists() {
        Workspace::open(&dir)
    } else {
        let _ = std::fs::remove_dir_all(&dir);
        Workspace::create(&dir, prepro_core::sample::SAMPLE_TITLE).and_then(|mut ws| {
            ws.fill_sample([&days[0], &days[1], &days[2], &days[3]])?;
            Ok(ws)
        })
    }
    .map_err(|e| e.to_string())?;
    let summary = ws.summary().map_err(|e| e.to_string())?;
    set_open(&app, &state, Some(ws))?;
    Ok(summary)
}

#[tauri::command]
fn open_project(
    app: tauri::AppHandle,
    state: State<AppState>,
    path: String,
) -> CmdResult<ProjectSummary> {
    let ws = Workspace::open(&path).map_err(|e| e.to_string())?;
    set_open(&app, &state, Some(ws))?;
    with_ws(&state, |ws| ws.summary())
}

#[tauri::command]
fn close_project(app: tauri::AppHandle, state: State<AppState>) -> CmdResult<()> {
    set_open(&app, &state, None)
}

#[tauri::command]
fn list_versions(state: State<AppState>) -> CmdResult<Vec<prepro_core::versions::Version>> {
    with_ws(&state, |ws| ws.versions())
}

#[tauri::command]
fn save_version(
    state: State<AppState>,
    name: String,
    by: String,
) -> CmdResult<prepro_core::versions::Version> {
    with_ws(&state, |ws| ws.save_version(&name, &by))
}

#[tauri::command]
fn rename_version(
    state: State<AppState>,
    id: String,
    name: String,
) -> CmdResult<prepro_core::versions::Version> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.rename_version(id, &name))
}

#[tauri::command]
fn delete_version(state: State<AppState>, id: String) -> CmdResult<()> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.delete_version(id))
}

/// Opens a saved version as its own production, in a new folder next to
/// this one, and switches to it.
#[tauri::command]
fn open_version_as_copy(
    app: tauri::AppHandle,
    state: State<AppState>,
    id: String,
) -> CmdResult<ProjectSummary> {
    let id = parse_id(&id)?;
    let path = with_ws(&state, |ws| {
        let name = ws
            .versions()?
            .into_iter()
            .find(|v| v.id == id)
            .map(|v| v.name)
            .unwrap_or_default();
        let root = ws.project().root().to_path_buf();
        let parent = root.parent().unwrap_or(&root).to_path_buf();
        let stem = format!(
            "{} - {}",
            root.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Production"),
            name
        )
        .replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "-");
        let mut dest = parent.join(&stem);
        let mut n = 2;
        while dest.exists() {
            dest = parent.join(format!("{stem} {n}"));
            n += 1;
        }
        ws.open_version_as_copy(id, &dest)
    })?;
    let ws = Workspace::open(&path).map_err(|e| e.to_string())?;
    set_open(&app, &state, Some(ws))?;
    with_ws(&state, |ws| ws.summary())
}

#[tauri::command]
fn project_summary(state: State<AppState>) -> CmdResult<ProjectSummary> {
    with_ws(&state, |ws| ws.summary())
}

#[tauri::command]
fn list_elements(state: State<AppState>) -> CmdResult<Vec<Element>> {
    with_ws(&state, |ws| Ok(ws.elements()))
}

#[tauri::command]
fn search_elements(state: State<AppState>, text: String) -> CmdResult<Vec<Element>> {
    with_ws(&state, |ws| ws.search_elements(&text))
}

#[tauri::command]
fn add_element(
    state: State<AppState>,
    category: String,
    name: String,
    notes: String,
) -> CmdResult<Element> {
    with_ws(&state, |ws| ws.add_element(&category, &name, &notes))
}

#[tauri::command]
fn update_element(state: State<AppState>, id: String, patch: ElementPatch) -> CmdResult<Element> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.update_element(id, &patch))
}

#[tauri::command]
fn remove_element(state: State<AppState>, id: String) -> CmdResult<()> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.remove_element(id))
}

#[tauri::command]
fn add_document(
    state: State<AppState>,
    kind: DocumentKind,
    title: String,
) -> CmdResult<DocumentMeta> {
    with_ws(&state, |ws| ws.add_document(kind, &title))
}

#[tauri::command]
fn set_palette(state: State<AppState>, palette: Vec<CategoryStyle>) -> CmdResult<ProjectSummary> {
    with_ws(&state, |ws| {
        ws.set_palette(palette)?;
        ws.summary()
    })
}

#[tauri::command]
fn set_pro_tools(state: State<AppState>, pro: prepro_core::ProTools) -> CmdResult<ProjectSummary> {
    with_ws(&state, |ws| {
        ws.set_pro(pro)?;
        ws.summary()
    })
}

#[tauri::command]
fn resolve_element(state: State<AppState>, category: String, name: String) -> CmdResult<Element> {
    with_ws(&state, |ws| ws.resolve_element(&category, &name))
}

#[tauri::command]
fn import_script(
    state: State<AppState>,
    source: String,
    file_name: String,
) -> CmdResult<ImportResult> {
    let fallback = file_name
        .rsplit_once('.')
        .map_or(file_name.as_str(), |(stem, _)| stem)
        .to_owned();
    with_ws(&state, |ws| ws.import_script(&source, &fallback))
}

#[tauri::command]
fn new_script(state: State<AppState>, title: String) -> CmdResult<ImportResult> {
    with_ws(&state, |ws| ws.new_script(&title))
}

/// Deletes a script on every computer the production syncs with.
#[tauri::command]
fn remove_script(state: State<AppState>, id: Uuid) -> CmdResult<()> {
    with_ws(&state, |ws| ws.remove_script(id))
}

/// Imports a new draft of a script from text (Fountain or .fdx).
#[tauri::command]
fn import_draft(
    state: State<AppState>,
    id: String,
    source: String,
) -> CmdResult<prepro_core::ImportDraft> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.import_draft_text(id, &source))
}

/// Imports a new draft of a script from a PDF or Word file, as base64 bytes.
#[tauri::command]
fn import_draft_file(
    state: State<AppState>,
    id: String,
    data: String,
) -> CmdResult<prepro_core::ImportDraft> {
    let id = parse_id(&id)?;
    let bytes = B64
        .decode(data)
        .map_err(|_| "that file arrived damaged; try again".to_string())?;
    with_ws(&state, |ws| ws.import_draft_file(id, &bytes))
}

/// Imports a PDF or Word script, sent as base64 bytes.
#[tauri::command]
fn import_script_file(
    state: State<AppState>,
    data: String,
    file_name: String,
) -> CmdResult<ImportResult> {
    let bytes = B64
        .decode(data)
        .map_err(|_| "that file arrived damaged; try again".to_string())?;
    let fallback = file_name
        .rsplit_once('.')
        .map_or(file_name.as_str(), |(stem, _)| stem)
        .to_owned();
    with_ws(&state, |ws| ws.import_script_file(&bytes, &fallback))
}

/// The script as one base64 Yjs update, for the editor to load.
#[tauri::command]
fn doc_state(state: State<AppState>, id: String) -> CmdResult<String> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.doc_state(id)).map(|b| B64.encode(b))
}

/// An edit from the editor, as a base64 Yjs update.
#[tauri::command]
fn apply_update(state: State<AppState>, id: String, update: String) -> CmdResult<()> {
    let id = parse_id(&id)?;
    let bytes = B64
        .decode(update)
        .map_err(|_| "the editor sent a damaged update".to_string())?;
    with_ws(&state, |ws| ws.apply_update(id, &bytes))
}

#[derive(serde::Serialize)]
struct Suggested {
    update: String,
    count: usize,
}

#[tauri::command]
fn suggest_tags(state: State<AppState>, id: String) -> CmdResult<Suggested> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.suggest_tags(id)).map(|(u, count)| Suggested {
        update: B64.encode(u),
        count,
    })
}

#[tauri::command]
fn list_scenes(state: State<AppState>, id: String) -> CmdResult<Vec<Scene>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.scenes(id))
}

#[tauri::command]
fn search_script(
    state: State<AppState>,
    id: String,
    query: String,
) -> CmdResult<Vec<prepro_core::script::TextHit>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.search_script(id, &query))
}

#[tauri::command]
fn script_revisions(state: State<AppState>, id: String) -> CmdResult<Vec<prepro_core::Revision>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.revisions(id))
}

#[tauri::command]
fn list_episodes(state: State<AppState>) -> CmdResult<Vec<prepro_core::Episode>> {
    with_ws(&state, |ws| Ok(ws.episodes()))
}

#[tauri::command]
fn set_episode(
    state: State<AppState>,
    id: String,
    number: String,
) -> CmdResult<Vec<prepro_core::Episode>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.set_episode(id, &number))
}

#[tauri::command]
fn start_revision(
    state: State<AppState>,
    id: String,
    before: Option<String>,
) -> CmdResult<Vec<prepro_core::Revision>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.start_revision(id, before))
}

#[tauri::command]
fn unused_elements(state: State<AppState>) -> CmdResult<Vec<Uuid>> {
    with_ws(&state, |ws| ws.unused_elements())
}

#[tauri::command]
fn revision_before(state: State<AppState>, id: String) -> CmdResult<Option<String>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.revision_before(id))
}

#[tauri::command]
fn cancel_revision(state: State<AppState>, id: String) -> CmdResult<Vec<prepro_core::Revision>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.cancel_revision(id))
}

#[tauri::command]
fn department(state: State<AppState>, category: String) -> CmdResult<Vec<DepartmentItem>> {
    with_ws(&state, |ws| ws.department(&category))
}

/// Saves breakdown sheets for every scene of a script as a PDF at `path`.
#[tauri::command]
fn export_breakdown_pdf(
    state: State<AppState>,
    id: String,
    path: String,
    include_suggested: bool,
    paper: Paper,
) -> CmdResult<()> {
    breakdown_pdf(state, id, path, include_suggested, paper, None)
}

/// Breakdown sheets for a script, or only for the scenes in `only` (one
/// shoot day's package). Errors when no scene is left.
pub(crate) fn breakdown_pdf(
    state: State<AppState>,
    id: String,
    path: String,
    include_suggested: bool,
    paper: Paper,
    only: Option<&std::collections::HashSet<String>>,
) -> CmdResult<()> {
    let id = parse_id(&id)?;
    let (production, script, mut scenes, palette) = with_ws(&state, |ws| {
        let m = ws.project().manifest();
        let script = m
            .documents
            .iter()
            .find(|d| d.id == id)
            .map(|d| d.title.clone())
            .unwrap_or_default();
        Ok((m.title.clone(), script, ws.scenes(id)?, m.palette.clone()))
    })?;
    if let Some(only) = only {
        scenes.retain(|s| only.contains(&s.sid));
        if scenes.is_empty() {
            return Err("none of this script's scenes are on that day".into());
        }
    }
    let pdf = marked(&state, || {
        prepro_pdf::breakdown_sheets(
            &production,
            &script,
            &scenes,
            &palette,
            include_suggested,
            paper,
        )
    })?;
    write_pdf(&path, &pdf)
}

/// Saves one department's list as a PDF at `path`.
#[tauri::command]
fn export_department_pdf(
    state: State<AppState>,
    category: String,
    path: String,
    paper: Paper,
) -> CmdResult<()> {
    let (production, style, items) = with_ws(&state, |ws| {
        let m = ws.project().manifest();
        let style = m
            .palette
            .iter()
            .find(|c| c.id == category)
            .cloned()
            .ok_or_else(|| {
                prepro_core::Error::Invalid(format!("unknown breakdown category \"{category}\""))
            })?;
        Ok((m.title.clone(), style, ws.department(&category)?))
    })?;
    let pdf = marked(&state, || {
        prepro_pdf::department_list(&production, &style, &items, paper)
    })?;
    write_pdf(&path, &pdf)
}

#[tauri::command]
fn board(state: State<AppState>) -> CmdResult<Board> {
    with_ws(&state, |ws| Ok(ws.board()))
}

#[tauri::command]
fn add_shoot_day(state: State<AppState>, date: String) -> CmdResult<Board> {
    with_ws(&state, |ws| ws.add_shoot_day(&date))
}

#[tauri::command]
fn update_shoot_day(state: State<AppState>, id: String, patch: DayPatch) -> CmdResult<Board> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.update_shoot_day(id, &patch))
}

#[tauri::command]
fn remove_shoot_day(state: State<AppState>, id: String) -> CmdResult<Board> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.remove_shoot_day(id))
}

#[tauri::command]
fn move_shoot_day(state: State<AppState>, id: String, to: u32) -> CmdResult<Board> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.move_shoot_day(id, to))
}

/// Puts a scene on a day at `index`, or takes it off the board when `day` is null.
#[tauri::command]
fn move_strip(
    state: State<AppState>,
    sid: String,
    day: Option<String>,
    index: u32,
) -> CmdResult<Board> {
    let day = day.as_deref().map(parse_id).transpose()?;
    with_ws(&state, |ws| ws.move_strip(&sid, day, index))
}

#[tauri::command]
fn add_banner(state: State<AppState>, day: String, index: u32, text: String) -> CmdResult<Board> {
    let day = parse_id(&day)?;
    with_ws(&state, |ws| ws.add_banner(day, index, &text))
}

#[tauri::command]
fn move_banner(
    state: State<AppState>,
    from_day: String,
    from: u32,
    to_day: String,
    to: u32,
) -> CmdResult<Board> {
    let (from_day, to_day) = (parse_id(&from_day)?, parse_id(&to_day)?);
    with_ws(&state, |ws| ws.move_banner(from_day, from, to_day, to))
}

#[tauri::command]
fn remove_banner(state: State<AppState>, day: String, index: u32) -> CmdResult<Board> {
    let day = parse_id(&day)?;
    with_ws(&state, |ws| ws.remove_banner(day, index))
}

/// Saves the shooting schedule (one line per scene, grouped by day) as a PDF.
#[tauri::command]
fn export_schedule_pdf(state: State<AppState>, path: String, paper: Paper) -> CmdResult<()> {
    let (production, board, cast) = with_ws(&state, |ws| {
        let mut title = ws.project().manifest().title.clone();
        // With several schedule versions, say which one is printed.
        let versions = ws.schedule_versions();
        if ws.pro_on("schedule_versions") && !versions.versions.is_empty() {
            title = format!("{title} ({})", versions.current);
        }
        Ok((title, ws.board(), ws.cast_list()?))
    })?;
    let pdf = marked(&state, || {
        prepro_pdf::schedule(&production, &board, &cast, paper)
    })?;
    write_pdf(&path, &pdf)
}

#[tauri::command]
fn day_out_of_days(state: State<AppState>) -> CmdResult<prepro_core::DayOutOfDays> {
    with_ws(&state, |ws| ws.day_out_of_days())
}

#[tauri::command]
fn set_dood_mark(
    state: State<AppState>,
    day: String,
    element: Option<String>,
    character: String,
    mark: Option<prepro_core::DoodMark>,
) -> CmdResult<prepro_core::DayOutOfDays> {
    let day = parse_id(&day)?;
    let element = element.as_deref().map(parse_id).transpose()?;
    with_ws(&state, |ws| {
        ws.set_dood_mark(day, element, &character, mark)
    })
}

#[tauri::command]
fn export_dood_pdf(state: State<AppState>, path: String, paper: Paper) -> CmdResult<()> {
    let (production, dood) = with_ws(&state, |ws| {
        Ok((ws.project().manifest().title.clone(), ws.day_out_of_days()?))
    })?;
    let pdf = marked(&state, || {
        prepro_pdf::day_out_of_days(&production, &dood, paper)
    })?;
    write_pdf(&path, &pdf)
}

#[tauri::command]
fn rest_rules(state: State<AppState>) -> CmdResult<prepro_core::RestRules> {
    with_ws(&state, |ws| Ok(ws.rest_rules()))
}

#[tauri::command]
fn set_rest_rules(
    state: State<AppState>,
    rules: prepro_core::RestRules,
) -> CmdResult<prepro_core::RestRules> {
    with_ws(&state, |ws| ws.set_rest_rules(rules))
}

#[tauri::command]
fn list_clashes(state: State<AppState>) -> CmdResult<Vec<prepro_core::clashes::Clash>> {
    with_ws(&state, |ws| ws.clashes())
}

/// What Ctrl+Z did, and whether more can be undone or redone.
#[derive(serde::Serialize)]
struct UndoState {
    done: bool,
    can_undo: bool,
    can_redo: bool,
}

fn undo_state(
    state: &State<AppState>,
    step: impl FnOnce(&mut Workspace) -> prepro_core::Result<bool>,
) -> CmdResult<UndoState> {
    let mut guard = state.ws.lock().map_err(|_| UNAVAILABLE.to_string())?;
    let ws = guard.as_mut().ok_or("no project is open")?;
    let done = step(ws).map_err(|e| e.to_string())?;
    Ok(UndoState {
        done,
        can_undo: ws.can_undo(),
        can_redo: ws.can_redo(),
    })
}

#[tauri::command]
fn undo(state: State<AppState>) -> CmdResult<UndoState> {
    undo_state(&state, |ws| ws.undo())
}

#[tauri::command]
fn redo(state: State<AppState>) -> CmdResult<UndoState> {
    undo_state(&state, |ws| ws.redo())
}

#[tauri::command]
fn set_undo_paused(state: State<AppState>, paused: bool) -> CmdResult<UndoState> {
    undo_state(&state, |ws| {
        ws.set_undo_paused(paused);
        Ok(false)
    })
}

#[tauri::command]
fn set_clash_ok(
    state: State<AppState>,
    key: String,
    ok: bool,
) -> CmdResult<Vec<prepro_core::clashes::Clash>> {
    with_ws(&state, |ws| ws.set_clash_ok(&key, ok))
}

#[tauri::command]
fn schedule_warnings(state: State<AppState>) -> CmdResult<Vec<prepro_core::ScheduleWarning>> {
    with_ws(&state, |ws| ws.schedule_warnings())
}

#[tauri::command]
fn schedule_versions(state: State<AppState>) -> CmdResult<prepro_core::ScheduleVersions> {
    with_ws(&state, |ws| Ok(ws.schedule_versions()))
}

#[tauri::command]
fn save_schedule_version(
    state: State<AppState>,
    name: String,
) -> CmdResult<prepro_core::ScheduleVersions> {
    with_ws(&state, |ws| ws.save_schedule_version(&name))
}

#[tauri::command]
fn switch_schedule_version(state: State<AppState>, id: String) -> CmdResult<Board> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.switch_schedule_version(id))
}

#[tauri::command]
fn rename_schedule_version(
    state: State<AppState>,
    id: Option<String>,
    name: String,
) -> CmdResult<prepro_core::ScheduleVersions> {
    let id = id.as_deref().map(parse_id).transpose()?;
    with_ws(&state, |ws| ws.rename_schedule_version(id, &name))
}

#[tauri::command]
fn delete_schedule_version(
    state: State<AppState>,
    id: String,
) -> CmdResult<prepro_core::ScheduleVersions> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.delete_schedule_version(id))
}

#[tauri::command]
fn compare_schedule_version(
    state: State<AppState>,
    id: String,
) -> CmdResult<prepro_core::ScheduleCompare> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.compare_schedule_version(id))
}

#[tauri::command]
fn cast_list(state: State<AppState>) -> CmdResult<Vec<CastMember>> {
    with_ws(&state, |ws| ws.cast_list())
}

#[tauri::command]
fn update_cast(
    state: State<AppState>,
    element: String,
    patch: CastPatch,
) -> CmdResult<Vec<CastMember>> {
    let element = parse_id(&element)?;
    with_ws(&state, |ws| ws.update_cast(element, &patch))
}

#[tauri::command]
fn locations(state: State<AppState>) -> CmdResult<Vec<Location>> {
    with_ws(&state, |ws| Ok(ws.locations()))
}

#[tauri::command]
fn update_location(
    state: State<AppState>,
    set: String,
    patch: LocationPatch,
) -> CmdResult<Vec<Location>> {
    with_ws(&state, |ws| ws.update_location(&set, &patch))
}

/// You (this computer's person); `known_as` is the name a sync server uses.
#[tauri::command]
fn me(state: State<AppState>, known_as: Option<String>) -> CmdResult<Option<prepro_core::Profile>> {
    with_ws(&state, |ws| Ok(ws.me_or(known_as.as_deref())))
}

#[tauri::command]
fn set_me(
    state: State<AppState>,
    patch: prepro_core::ProfilePatch,
) -> CmdResult<prepro_core::Profile> {
    let me = with_ws(&state, |ws| ws.set_me(&patch))?;
    // Working together: the sync server learns the new name too, so you stay
    // the same person (not a new one) for everyone.
    if patch.name.is_some() {
        state.remote.rename_me(&me.name);
    }
    Ok(me)
}

#[tauri::command]
fn crew(state: State<AppState>) -> CmdResult<Vec<CrewMember>> {
    with_ws(&state, |ws| Ok(ws.crew()))
}

#[tauri::command]
fn add_crew(state: State<AppState>, patch: CrewPatch) -> CmdResult<Vec<CrewMember>> {
    with_ws(&state, |ws| ws.add_crew(&patch))
}

#[tauri::command]
fn update_crew(state: State<AppState>, id: String, patch: CrewPatch) -> CmdResult<Vec<CrewMember>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.update_crew(id, &patch))
}

#[tauri::command]
fn remove_crew(state: State<AppState>, id: String) -> CmdResult<Vec<CrewMember>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.remove_crew(id))
}

#[tauri::command]
fn reorder_cast(state: State<AppState>, elements: Vec<String>) -> CmdResult<Vec<CastMember>> {
    let ids = elements
        .iter()
        .map(|e| parse_id(e))
        .collect::<CmdResult<Vec<_>>>()?;
    with_ws(&state, |ws| ws.reorder_cast(&ids))
}

#[tauri::command]
fn reorder_crew(state: State<AppState>, ids: Vec<String>) -> CmdResult<Vec<CrewMember>> {
    let ids = ids
        .iter()
        .map(|e| parse_id(e))
        .collect::<CmdResult<Vec<_>>>()?;
    with_ws(&state, |ws| ws.reorder_crew(&ids))
}

#[tauri::command]
fn reorder_locations(state: State<AppState>, sets: Vec<String>) -> CmdResult<Vec<Location>> {
    with_ws(&state, |ws| ws.reorder_locations(&sets))
}

#[tauri::command]
fn production_info(state: State<AppState>) -> CmdResult<prepro_core::ProductionInfo> {
    with_ws(&state, |ws| Ok(ws.production_info()))
}

#[tauri::command]
fn update_production_info(
    state: State<AppState>,
    patch: prepro_core::ProductionInfoPatch,
) -> CmdResult<prepro_core::ProductionInfo> {
    with_ws(&state, |ws| ws.update_production_info(&patch))
}

/// Puts a picture across the top of Production Home.
#[tauri::command]
fn set_production_banner(
    state: State<AppState>,
    data: String,
) -> CmdResult<prepro_core::ProductionInfo> {
    let bytes = B64
        .decode(data.as_bytes())
        .map_err(|_| "the picture arrived damaged".to_string())?;
    with_ws(&state, |ws| ws.set_production_banner(&bytes))
}

/// Puts a picture behind Home and the pages.
#[tauri::command]
fn set_production_wallpaper(
    state: State<AppState>,
    data: String,
) -> CmdResult<prepro_core::ProductionInfo> {
    let bytes = B64
        .decode(data.as_bytes())
        .map_err(|_| "the picture arrived damaged".to_string())?;
    with_ws(&state, |ws| ws.set_production_wallpaper(&bytes))
}

#[tauri::command]
fn set_production_photo(
    state: State<AppState>,
    data: String,
) -> CmdResult<prepro_core::ProductionInfo> {
    let bytes = B64
        .decode(data.as_bytes())
        .map_err(|_| "the picture arrived damaged".to_string())?;
    with_ws(&state, |ws| ws.set_production_photo(&bytes))
}

#[tauri::command]
fn set_synopsis(state: State<AppState>, sid: String, text: String) -> CmdResult<()> {
    with_ws(&state, |ws| ws.set_synopsis(&sid, &text))
}

#[tauri::command]
fn set_estimate(state: State<AppState>, sid: String, minutes: Option<u32>) -> CmdResult<()> {
    with_ws(&state, |ws| ws.set_estimate(&sid, minutes))
}

/// Saves everyone's phone and email as a PDF.
#[tauri::command]
fn export_contacts_pdf(state: State<AppState>, path: String, paper: Paper) -> CmdResult<()> {
    let sheet = with_ws(&state, |ws| ws.contact_sheet())?;
    let pdf = marked(&state, || prepro_pdf::contact_sheet(&sheet, paper))?;
    write_pdf(&path, &pdf)
}

#[tauri::command]
fn call_sheet(state: State<AppState>, day: String) -> CmdResult<CallSheet> {
    let day = parse_id(&day)?;
    with_ws(&state, |ws| ws.call_sheet(day))
}

#[tauri::command]
fn update_call_times(
    state: State<AppState>,
    day: String,
    patch: CallTimesPatch,
) -> CmdResult<CallSheet> {
    let day = parse_id(&day)?;
    with_ws(&state, |ws| ws.update_call_times(day, &patch))
}

#[tauri::command]
fn update_cast_call(
    state: State<AppState>,
    day: String,
    element: Option<String>,
    character: String,
    patch: CastCallPatch,
) -> CmdResult<CallSheet> {
    let day = parse_id(&day)?;
    let element = element.as_deref().map(parse_id).transpose()?;
    with_ws(&state, |ws| {
        ws.update_cast_call(day, element, &character, &patch)
    })
}

#[tauri::command]
fn update_crew_call(
    state: State<AppState>,
    day: String,
    crew: String,
    call: String,
) -> CmdResult<CallSheet> {
    let day = parse_id(&day)?;
    let crew = parse_id(&crew)?;
    with_ws(&state, |ws| ws.update_crew_call(day, crew, &call))
}

/// Saves one day's call sheet as a PDF.
#[tauri::command]
fn export_call_sheet_pdf(
    state: State<AppState>,
    day: String,
    path: String,
    paper: Paper,
) -> CmdResult<()> {
    let day = parse_id(&day)?;
    let sheet = with_ws(&state, |ws| ws.call_sheet(day))?;
    let pdf = marked(&state, || prepro_pdf::call_sheet(&sheet, paper))?;
    write_pdf(&path, &pdf)
}

#[tauri::command]
fn publish_call_sheet(
    state: State<AppState>,
    day: String,
    by: String,
) -> CmdResult<prepro_core::Publishing> {
    let day = parse_id(&day)?;
    with_ws(&state, |ws| ws.publish_call_sheet(day, &by))
}

#[tauri::command]
fn sent_call_sheets(state: State<AppState>) -> CmdResult<Vec<String>> {
    with_ws(&state, |ws| {
        Ok(ws
            .sent_call_sheets()
            .iter()
            .map(|d| d.to_string())
            .collect())
    })
}

#[tauri::command]
fn call_sheet_publishing(
    state: State<AppState>,
    day: String,
) -> CmdResult<prepro_core::Publishing> {
    let day = parse_id(&day)?;
    with_ws(&state, |ws| ws.call_sheet_publishing(day))
}

#[tauri::command]
fn export_published_call_sheet_pdf(
    state: State<AppState>,
    day: String,
    version: u32,
    path: String,
    paper: Paper,
) -> CmdResult<()> {
    let day = parse_id(&day)?;
    let mut sheet = with_ws(&state, |ws| ws.published_call_sheet(day, version))?.sheet;
    sheet.production = format!("{} (version {version})", sheet.production);
    let pdf = marked(&state, || prepro_pdf::call_sheet(&sheet, paper))?;
    write_pdf(&path, &pdf)
}

#[tauri::command]
fn daily_report(state: State<AppState>, day: String) -> CmdResult<prepro_core::DailyReport> {
    let day = parse_id(&day)?;
    with_ws(&state, |ws| ws.daily_report(day))
}

#[tauri::command]
fn update_daily_report(
    state: State<AppState>,
    day: String,
    patch: prepro_core::DailyReportPatch,
) -> CmdResult<prepro_core::DailyReport> {
    let day = parse_id(&day)?;
    with_ws(&state, |ws| ws.update_daily_report(day, &patch))
}

#[tauri::command]
fn set_report_scene(
    state: State<AppState>,
    day: String,
    sid: String,
    status: prepro_core::SceneStatus,
) -> CmdResult<prepro_core::DailyReport> {
    let day = parse_id(&day)?;
    with_ws(&state, |ws| ws.set_report_scene(day, &sid, status))
}

#[tauri::command]
fn set_report_cast(
    state: State<AppState>,
    day: String,
    element: Option<String>,
    character: String,
    arrived: Option<String>,
    wrapped: Option<String>,
) -> CmdResult<prepro_core::DailyReport> {
    let day = parse_id(&day)?;
    let element = element.as_deref().map(parse_id).transpose()?;
    with_ws(&state, |ws| {
        ws.set_report_cast(day, element, &character, arrived, wrapped)
    })
}

#[tauri::command]
fn export_daily_report_pdf(
    state: State<AppState>,
    day: String,
    path: String,
    paper: Paper,
) -> CmdResult<()> {
    let day = parse_id(&day)?;
    let report = with_ws(&state, |ws| ws.daily_report(day))?;
    let pdf = marked(&state, || prepro_pdf::daily_report(&report, paper))?;
    write_pdf(&path, &pdf)
}

#[tauri::command]
fn exhibit_g(state: State<AppState>, day: String) -> CmdResult<prepro_core::ExhibitG> {
    let day = parse_id(&day)?;
    with_ws(&state, |ws| ws.exhibit_g(day))
}

#[tauri::command]
fn set_actor_times(
    state: State<AppState>,
    day: String,
    element: Option<String>,
    character: String,
    patch: prepro_core::ActorTimesPatch,
) -> CmdResult<prepro_core::ExhibitG> {
    let day = parse_id(&day)?;
    let element = element.as_deref().map(parse_id).transpose()?;
    with_ws(&state, |ws| {
        ws.set_actor_times(day, element, &character, &patch)
    })
}

#[tauri::command]
fn export_exhibit_g_pdf(
    state: State<AppState>,
    day: String,
    path: String,
    paper: Paper,
) -> CmdResult<()> {
    let day = parse_id(&day)?;
    let sheet = with_ws(&state, |ws| ws.exhibit_g(day))?;
    let pdf = marked(&state, || prepro_pdf::exhibit_g(&sheet, paper))?;
    write_pdf(&path, &pdf)
}

#[tauri::command]
fn reference_images(
    state: State<AppState>,
    target: Option<String>,
) -> CmdResult<Vec<prepro_core::RefImage>> {
    with_ws(&state, |ws| Ok(ws.reference_images(target.as_deref())))
}

#[tauri::command]
fn reference_image_counts(
    state: State<AppState>,
) -> CmdResult<std::collections::BTreeMap<String, usize>> {
    with_ws(&state, |ws| Ok(ws.reference_image_counts()))
}

#[tauri::command]
fn add_reference_image(
    state: State<AppState>,
    target: String,
    data: String,
    name: String,
    by: String,
) -> CmdResult<Vec<prepro_core::RefImage>> {
    let bytes = B64
        .decode(data.as_bytes())
        .map_err(|_| "the picture arrived damaged".to_string())?;
    with_ws(&state, |ws| {
        ws.add_reference_image(&target, &bytes, &name, &by)
    })
}

#[tauri::command]
fn set_reference_caption(
    state: State<AppState>,
    id: String,
    caption: String,
) -> CmdResult<Vec<prepro_core::RefImage>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.set_reference_caption(id, &caption))
}

#[tauri::command]
fn remove_reference_image(
    state: State<AppState>,
    id: String,
) -> CmdResult<Vec<prepro_core::RefImage>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.remove_reference_image(id))
}

/// A picture as a data URL the page can show.
#[tauri::command]
fn image_data(state: State<AppState>, blob: String) -> CmdResult<String> {
    let (bytes, mime) = with_ws(&state, |ws| ws.image(&blob))?;
    Ok(format!("data:{mime};base64,{}", B64.encode(bytes)))
}

#[tauri::command]
fn export_location_packets_pdf(
    state: State<AppState>,
    set: Option<String>,
    path: String,
    paper: Paper,
) -> CmdResult<()> {
    let (production, packets, photos) = with_ws(&state, |ws| {
        let packets = ws.location_packets(set.as_deref());
        let photos: std::collections::HashMap<String, Vec<u8>> = packets
            .iter()
            .flat_map(|p| p.photos.iter())
            .filter_map(|i| Some((i.blob.clone(), ws.blob_bytes(&i.blob).ok()?)))
            .collect();
        Ok((ws.project().manifest().title.clone(), packets, photos))
    })?;
    let pdf = marked(&state, || {
        prepro_pdf::location_packets(&production, &packets, |b| photos.get(b).cloned(), paper)
    })?;
    write_pdf(&path, &pdf)
}

/// Installed through Flatpak (Flathub), which updates the app itself, so
/// the built-in updater stays out of the way.
#[tauri::command]
fn store_managed() -> bool {
    std::env::var_os("FLATPAK_ID").is_some()
}

fn picture_bytes(data: &str) -> CmdResult<Vec<u8>> {
    B64.decode(data.as_bytes())
        .map_err(|_| "the picture arrived damaged".to_string())
}

#[tauri::command]
fn review_stats(state: State<AppState>) -> CmdResult<Vec<prepro_core::ReviewStat>> {
    with_ws(&state, |ws| Ok(ws.review_stats()))
}

#[tauri::command]
fn storyboard_frames(state: State<AppState>) -> CmdResult<Vec<prepro_core::Frame>> {
    with_ws(&state, |ws| Ok(ws.frames(None)))
}

#[tauri::command]
fn add_frame(
    state: State<AppState>,
    shot: String,
    data: String,
    drawn: bool,
) -> CmdResult<Vec<prepro_core::Frame>> {
    let shot = parse_id(&shot)?;
    let bytes = picture_bytes(&data)?;
    with_ws(&state, |ws| ws.add_frame(shot, &bytes, drawn))
}

#[tauri::command]
fn replace_frame(
    state: State<AppState>,
    id: String,
    data: String,
    drawn: bool,
) -> CmdResult<Vec<prepro_core::Frame>> {
    let id = parse_id(&id)?;
    let bytes = picture_bytes(&data)?;
    with_ws(&state, |ws| ws.replace_frame(id, &bytes, drawn))
}

#[tauri::command]
fn set_frame_caption(
    state: State<AppState>,
    id: String,
    caption: String,
) -> CmdResult<Vec<prepro_core::Frame>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.set_frame_caption(id, &caption))
}

#[tauri::command]
fn set_frame_stage(
    state: State<AppState>,
    id: String,
    stage: String,
) -> CmdResult<Vec<prepro_core::Frame>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.set_frame_stage(id, &stage))
}

#[tauri::command]
fn move_frame(
    state: State<AppState>,
    id: String,
    index: usize,
) -> CmdResult<Vec<prepro_core::Frame>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.move_frame(id, index))
}

#[tauri::command]
fn remove_frame(state: State<AppState>, id: String) -> CmdResult<Vec<prepro_core::Frame>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.remove_frame(id))
}

/// Saves the storyboards as a PDF, three panels across.
#[tauri::command]
fn export_storyboard_pdf(state: State<AppState>, path: String, paper: Paper) -> CmdResult<()> {
    let (production, list, frames, pictures) = with_ws(&state, |ws| {
        let frames = ws.frames(None);
        let pictures: std::collections::HashMap<String, Vec<u8>> = frames
            .iter()
            .filter_map(|f| Some((f.blob.clone(), ws.blob_bytes(&f.blob).ok()?)))
            .collect();
        Ok((
            ws.project().manifest().title.clone(),
            ws.shot_list(),
            frames,
            pictures,
        ))
    })?;
    let pdf = marked(&state, || {
        prepro_pdf::storyboard(
            &production,
            &list,
            &frames,
            |b| pictures.get(b).cloned(),
            paper,
        )
    })?;
    write_pdf(&path, &pdf)
}

#[tauri::command]
fn overheads(state: State<AppState>, sid: Option<String>) -> CmdResult<Vec<prepro_core::Overhead>> {
    with_ws(&state, |ws| Ok(ws.overheads(sid.as_deref())))
}

#[tauri::command]
fn my_gear_departments(state: State<AppState>) -> CmdResult<Option<Vec<String>>> {
    with_ws(&state, |ws| Ok(ws.my_gear_departments()))
}

#[tauri::command]
fn add_overhead(
    state: State<AppState>,
    sid: String,
    patch: prepro_core::OverheadPatch,
) -> CmdResult<prepro_core::Overhead> {
    with_ws(&state, |ws| ws.add_overhead(&sid, &patch))
}

#[tauri::command]
fn update_overhead(
    state: State<AppState>,
    id: String,
    patch: prepro_core::OverheadPatch,
) -> CmdResult<prepro_core::Overhead> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.update_overhead(id, &patch))
}

#[tauri::command]
fn remove_overhead(state: State<AppState>, id: String) -> CmdResult<()> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.remove_overhead(id))
}

#[tauri::command]
fn export_overheads_pdf(
    state: State<AppState>,
    sid: Option<String>,
    path: String,
    paper: Paper,
) -> CmdResult<()> {
    let (production, pages) = with_ws(&state, |ws| {
        let list = ws.shot_list();
        let strips: Vec<&prepro_core::SceneStrip> = list.iter().map(|s| &s.scene).collect();
        let shots: Vec<&prepro_core::Shot> = list.iter().flat_map(|s| &s.shots).collect();
        let pages = ws
            .overheads(sid.as_deref())
            .into_iter()
            .filter_map(|o| {
                let scene = strips.iter().find(|s| s.sid == o.sid)?;
                let shot = o
                    .shot
                    .and_then(|id| shots.iter().find(|s| s.id == id))
                    .map(|s| format!("{} {}", s.number, s.size).trim().to_owned())
                    .unwrap_or_default();
                Some(prepro_pdf::OverheadPage {
                    scene_number: scene.shown_number(),
                    heading: scene.heading.clone(),
                    int_ext: scene.int_ext.clone(),
                    time: scene.time.clone(),
                    title: o.title.clone(),
                    shot,
                    gear: ws.overhead_gear(&o),
                    picture: o.picture,
                })
            })
            .collect::<Vec<_>>();
        Ok((ws.project().manifest().title.clone(), pages))
    })?;
    let pdf = marked(&state, || prepro_pdf::overheads(&production, &pages, paper))?;
    write_pdf(&path, &pdf)
}

#[tauri::command]
fn shot_list(state: State<AppState>) -> CmdResult<Vec<SceneShots>> {
    with_ws(&state, |ws| Ok(ws.shot_list()))
}

#[tauri::command]
fn orphan_shots(state: State<AppState>) -> CmdResult<Vec<prepro_core::Shot>> {
    with_ws(&state, |ws| Ok(ws.orphan_shots()))
}

#[tauri::command]
fn add_shot(state: State<AppState>, sid: String, patch: ShotPatch) -> CmdResult<Vec<SceneShots>> {
    with_ws(&state, |ws| ws.add_shot(&sid, &patch))
}

#[tauri::command]
fn update_shot(state: State<AppState>, id: String, patch: ShotPatch) -> CmdResult<Vec<SceneShots>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.update_shot(id, &patch))
}

#[tauri::command]
fn remove_shot(state: State<AppState>, id: String) -> CmdResult<Vec<SceneShots>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.remove_shot(id))
}

#[tauri::command]
fn move_shot(state: State<AppState>, id: String, to: u32) -> CmdResult<Vec<SceneShots>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.move_shot(id, to))
}

#[tauri::command]
fn export_shot_list_pdf(state: State<AppState>, path: String, paper: Paper) -> CmdResult<()> {
    let (production, list) = with_ws(&state, |ws| {
        Ok((ws.project().manifest().title.clone(), ws.shot_list()))
    })?;
    let pdf = marked(&state, || prepro_pdf::shot_list(&production, &list, paper))?;
    write_pdf(&path, &pdf)
}

#[tauri::command]
fn pages_info(state: State<AppState>, script: String) -> CmdResult<prepro_core::paging::PagesInfo> {
    let id = parse_id(&script)?;
    with_ws(&state, |ws| ws.pages_info(id))
}

#[tauri::command]
fn lock_pages(
    state: State<AppState>,
    script: String,
    lock: bool,
) -> CmdResult<prepro_core::paging::PagesInfo> {
    let id = parse_id(&script)?;
    with_ws(&state, |ws| ws.lock_pages(id, lock))
}

/// The script as printed pages: "plain", "actor" (one character's lines
/// highlighted), or "lined" (the script supervisor's lined script).
#[tauri::command]
fn export_script_pdf(
    state: State<AppState>,
    script: String,
    kind: String,
    actor: Option<String>,
    filmed_only: Option<bool>,
    path: String,
    paper: Paper,
) -> CmdResult<()> {
    let id = parse_id(&script)?;
    let (printed, note) = with_ws(&state, |ws| {
        Ok(match kind.as_str() {
            "lined" => (
                ws.lined_script(id, filmed_only.unwrap_or(false))?,
                "Lined script".to_owned(),
            ),
            "actor" => {
                let a = actor.clone().unwrap_or_default();
                (
                    ws.printed_script(id, Some(&a))?,
                    format!("Lines for {}", a.trim().to_uppercase()),
                )
            }
            _ => (ws.printed_script(id, None)?, String::new()),
        })
    })?;
    let pdf = marked(&state, || prepro_pdf::script_pages(&printed, &note, paper))?;
    write_pdf(&path, &pdf)
}

/// Sides: the shoot day's script pages, other scenes crossed out.
#[tauri::command]
fn export_sides_pdf(
    state: State<AppState>,
    day: String,
    path: String,
    paper: Paper,
) -> CmdResult<()> {
    let day = parse_id(&day)?;
    let (mut sets, label) = with_ws(&state, |ws| {
        let sheet = ws.call_sheet(day)?;
        let label = format!(
            "Sides · {} {}",
            if sheet.second_unit {
                "2nd unit day"
            } else {
                "Day"
            },
            sheet.day_number
        );
        Ok((ws.sides(day)?, label))
    })?;
    if sets.is_empty() {
        return Err("This day has no scenes yet.".into());
    }
    // Several scripts (TV episodes) print one after another.
    let mut all = sets.remove(0);
    for s in sets {
        all.pages.extend(s.pages);
        if let (Some(k), Some(more)) = (all.keep.as_mut(), s.keep) {
            k.extend(more);
        }
    }
    let pdf = marked(&state, || prepro_pdf::script_pages(&all, &label, paper))?;
    write_pdf(&path, &pdf)
}

#[tauri::command]
fn equipment(state: State<AppState>) -> CmdResult<Vec<EquipmentItem>> {
    with_ws(&state, |ws| Ok(ws.equipment()))
}

#[tauri::command]
fn add_equipment(state: State<AppState>, patch: EquipmentPatch) -> CmdResult<Vec<EquipmentItem>> {
    with_ws(&state, |ws| ws.add_equipment(&patch))
}

#[tauri::command]
fn update_equipment(
    state: State<AppState>,
    id: String,
    patch: EquipmentPatch,
) -> CmdResult<Vec<EquipmentItem>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.update_equipment(id, &patch))
}

#[tauri::command]
fn remove_equipment(state: State<AppState>, id: String) -> CmdResult<Vec<EquipmentItem>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.remove_equipment(id))
}

/// Adds a row for each element of a breakdown category not on the list yet.
#[tauri::command]
fn equipment_from_breakdown(
    state: State<AppState>,
    category: String,
    department: String,
) -> CmdResult<EquipmentImport> {
    with_ws(&state, |ws| {
        ws.equipment_from_breakdown(&category, &department)
    })
    .map(|(items, added)| EquipmentImport { items, added })
}

#[derive(serde::Serialize)]
struct EquipmentImport {
    items: Vec<EquipmentItem>,
    added: usize,
}

#[tauri::command]
fn export_equipment_pdf(state: State<AppState>, path: String, paper: Paper) -> CmdResult<()> {
    let (production, list, costs) = with_ws(&state, |ws| {
        Ok((
            ws.project().manifest().title.clone(),
            ws.equipment(),
            ws.pro_on("costs"),
        ))
    })?;
    let pdf = marked(&state, || {
        prepro_pdf::equipment(&production, &list, costs, paper)
    })?;
    write_pdf(&path, &pdf)
}

/// Saves lists as a spreadsheet: every list as an Excel workbook (`.xlsx`),
/// or one list (`table`) as CSV or a one-sheet workbook.
#[tauri::command]
fn export_spreadsheet(
    state: State<AppState>,
    path: String,
    table: Option<String>,
) -> CmdResult<()> {
    let mut tables = with_ws(&state, |ws| ws.export_tables())?;
    if let Some(key) = &table {
        tables.retain(|t| &t.key == key);
        if tables.is_empty() {
            return Err(format!("there's no list called {key}"));
        }
    }
    let bytes = if path.to_lowercase().ends_with(".csv") {
        if tables.len() != 1 {
            return Err("a CSV file holds one list; pick a list or save as Excel".into());
        }
        prepro_core::sheets::to_csv(&tables[0]).into_bytes()
    } else {
        prepro_core::sheets::to_xlsx(&tables).map_err(|e| e.to_string())?
    };
    std::fs::write(&path, bytes).map_err(|e| format!("couldn't save to {path}: {e}"))
}

/// Saves a script as a Final Draft file, accepted tags included.
#[tauri::command]
fn export_fdx(state: State<AppState>, id: String, path: String) -> CmdResult<()> {
    let id = parse_id(&id)?;
    let text = with_ws(&state, |ws| ws.export_fdx(id))?;
    std::fs::write(&path, text).map_err(|e| format!("couldn't save to {path}: {e}"))
}

/// Reads a spreadsheet and guesses its columns for a list, to check first.
#[tauri::command]
fn prepare_list_import(
    path: String,
    kind: prepro_core::sheet_import::ListKind,
) -> CmdResult<Vec<prepro_core::sheet_import::ImportSheet>> {
    let bytes = std::fs::read(&path).map_err(|e| format!("couldn't open {path}: {e}"))?;
    prepro_core::sheet_import::prepare_import(&bytes, &path, kind).map_err(|e| e.to_string())
}

/// A file the person just picked in the system's file chooser, as raw bytes
/// (script import: the web file picker on Linux hid PDFs and Word files).
#[tauri::command]
fn read_picked_file(path: String) -> CmdResult<tauri::ipc::Response> {
    let bytes = std::fs::read(&path).map_err(|e| format!("couldn't open {path}: {e}"))?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
fn import_list(
    state: State<AppState>,
    kind: prepro_core::sheet_import::ListKind,
    fields: Vec<prepro_core::sheet_import::ImportField>,
    rows: Vec<Vec<String>>,
) -> CmdResult<prepro_core::sheet_import::ImportReport> {
    with_ws(&state, |ws| ws.import_rows(kind, &fields, &rows))
}

fn write_pdf(path: &str, pdf: &[u8]) -> CmdResult<()> {
    std::fs::write(path, pdf).map_err(|e| format!("couldn't save the PDF to {path}: {e}"))
}

#[tauri::command]
fn comments(state: State<AppState>, target: Option<String>) -> CmdResult<Vec<Comment>> {
    with_ws(&state, |ws| Ok(ws.comments(target.as_deref())))
}

#[tauri::command]
fn comment_counts(state: State<AppState>) -> CmdResult<std::collections::BTreeMap<String, usize>> {
    with_ws(&state, |ws| Ok(ws.comment_counts()))
}

#[tauri::command]
fn add_comment(
    state: State<AppState>,
    comment: prepro_core::NewComment,
) -> CmdResult<Vec<Comment>> {
    with_ws(&state, |ws| ws.add_comment(&comment))
}

#[tauri::command]
fn avatars(state: State<AppState>) -> CmdResult<std::collections::BTreeMap<String, String>> {
    with_ws(&state, |ws| Ok(ws.avatars()))
}

/// Sets someone's profile picture (base64), or removes it with `None`.
#[tauri::command]
fn set_avatar(
    state: State<AppState>,
    name: String,
    data: Option<String>,
) -> CmdResult<std::collections::BTreeMap<String, String>> {
    let bytes = data
        .map(|d| B64.decode(d.as_bytes()))
        .transpose()
        .map_err(|_| "the picture arrived damaged".to_string())?;
    with_ws(&state, |ws| ws.set_avatar(&name, bytes.as_deref()))
}

#[tauri::command]
fn mention_names(state: State<AppState>) -> CmdResult<Vec<String>> {
    with_ws(&state, |ws| Ok(ws.mentionable()))
}

#[tauri::command]
fn person_colors(state: State<AppState>) -> CmdResult<std::collections::BTreeMap<String, String>> {
    with_ws(&state, |ws| Ok(ws.person_colors()))
}

/// Sets someone's color ("#rrggbb"), or back to the automatic one.
#[tauri::command]
fn set_person_color(
    state: State<AppState>,
    name: String,
    color: Option<String>,
) -> CmdResult<std::collections::BTreeMap<String, String>> {
    with_ws(&state, |ws| ws.set_person_color(&name, color.as_deref()))
}

#[tauri::command]
fn resolve_comment(state: State<AppState>, id: String, resolved: bool) -> CmdResult<Vec<Comment>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.resolve_comment(id, resolved))
}

#[tauri::command]
fn remove_comment(state: State<AppState>, id: String) -> CmdResult<Vec<Comment>> {
    let id = parse_id(&id)?;
    with_ws(&state, |ws| ws.remove_comment(id))
}

fn parse_id(id: &str) -> CmdResult<Uuid> {
    Uuid::parse_str(id).map_err(|_| format!("not a valid id: {id}"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Wayland finds a window's icon through the desktop file named after the
    // window's app id, which GTK takes from the program name. Our packages
    // install "Pre-Pro Suite.desktop" (Flatpak: its own id), so match that.
    #[cfg(target_os = "linux")]
    glib::set_prgname(Some(
        std::env::var("FLATPAK_ID")
            .unwrap_or_else(|_| "Pre-Pro Suite".to_owned())
            .as_str(),
    ));
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(AppState::default())
        .setup(|app| {
            sync::start_loop(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            read_picked_file,
            pages_info,
            lock_pages,
            export_script_pdf,
            export_sides_pdf,
            sent_call_sheets,
            reorder_cast,
            reorder_crew,
            reorder_locations,
            lookups::lookup_address,
            lookups::find_hospitals,
            lookups::fetch_forecast,
            default_palette,
            set_pro_tools,
            rest_rules,
            set_rest_rules,
            schedule_warnings,
            list_clashes,
            set_clash_ok,
            undo,
            redo,
            set_undo_paused,
            schedule_versions,
            save_schedule_version,
            switch_schedule_version,
            rename_schedule_version,
            delete_schedule_version,
            compare_schedule_version,
            set_pdf_watermark,
            script_revisions,
            start_revision,
            cancel_revision,
            revision_before,
            unused_elements,
            orphan_shots,
            import_draft,
            import_draft_file,
            set_estimate,
            list_episodes,
            set_episode,
            day_out_of_days,
            set_dood_mark,
            export_dood_pdf,
            create_project,
            open_project,
            open_sample,
            package::export_package,
            close_project,
            project_summary,
            list_elements,
            search_elements,
            add_element,
            update_element,
            remove_element,
            add_document,
            set_palette,
            resolve_element,
            import_script,
            new_script,
            remove_script,
            doc_state,
            apply_update,
            suggest_tags,
            list_scenes,
            search_script,
            department,
            export_breakdown_pdf,
            export_department_pdf,
            board,
            add_shoot_day,
            update_shoot_day,
            remove_shoot_day,
            move_shoot_day,
            move_strip,
            add_banner,
            remove_banner,
            move_banner,
            export_schedule_pdf,
            cast_list,
            update_cast,
            locations,
            update_location,
            crew,
            add_crew,
            update_crew,
            production_info,
            update_production_info,
            set_production_banner,
            set_production_wallpaper,
            set_production_photo,
            me,
            set_me,
            set_synopsis,
            export_contacts_pdf,
            remove_crew,
            call_sheet,
            update_call_times,
            update_cast_call,
            update_crew_call,
            export_call_sheet_pdf,
            publish_call_sheet,
            call_sheet_publishing,
            export_published_call_sheet_pdf,
            daily_report,
            update_daily_report,
            set_report_scene,
            set_report_cast,
            export_daily_report_pdf,
            exhibit_g,
            set_actor_times,
            export_exhibit_g_pdf,
            reference_images,
            store_managed,
            tagging::tagging_model_status,
            tagging::download_tagging_model,
            tagging::cancel_tagging_model,
            tagging::remove_tagging_model,
            tagging::run_tagging_model,
            storyboard_frames,
            add_frame,
            replace_frame,
            set_frame_caption,
            set_frame_stage,
            overheads,
            my_gear_departments,
            add_overhead,
            update_overhead,
            remove_overhead,
            export_overheads_pdf,
            review_stats,
            move_frame,
            remove_frame,
            export_storyboard_pdf,
            reference_image_counts,
            add_reference_image,
            set_reference_caption,
            remove_reference_image,
            image_data,
            export_location_packets_pdf,
            shot_list,
            add_shot,
            update_shot,
            remove_shot,
            move_shot,
            export_shot_list_pdf,
            equipment,
            add_equipment,
            update_equipment,
            remove_equipment,
            equipment_from_breakdown,
            export_equipment_pdf,
            export_spreadsheet,
            export_fdx,
            list_versions,
            save_version,
            rename_version,
            delete_version,
            open_version_as_copy,
            import_script_file,
            prepare_list_import,
            import_list,
            sync::sync_status,
            sync::share_to_folder,
            sync::stop_folder_sync,
            sync::find_shared_projects,
            sync::join_shared_project,
            remote::server_status,
            remote::host_here,
            lan::lan_productions,
            lan::lan_knock,
            lan::lan_knock_status,
            lan::answer_knock,
            lan::lan_names,
            remote::connect_server,
            remote::stop_server_sync,
            remote::reconnect_server,
            remote::send_invite,
            remote::leave_production,
            remote::check_invite,
            remote::join_with_link,
            remote::set_place,
            remote::send_cursor,
            remote::members,
            remote::invite,
            remote::update_member,
            remote::remove_member,
            remote::new_link,
            remote::get_mail,
            remote::set_mail,
            remote::test_mail,
            comments,
            comment_counts,
            add_comment,
            avatars,
            set_avatar,
            person_colors,
            mention_names,
            set_person_color,
            resolve_comment,
            remove_comment,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
