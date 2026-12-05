//! Tauri shell: a thin layer of commands over `prepro_core::Workspace`.
//! No paperwork logic lives here, so it can be tested without a window.

use std::sync::Mutex;

use prepro_core::Uuid;
use prepro_core::catalog::ElementPatch;
use prepro_core::{CategoryStyle, DocumentKind, DocumentMeta, Element, ProjectSummary, Workspace};
use tauri::State;

/// The open project, if any. One project per window for now.
#[derive(Default)]
struct AppState(Mutex<Option<Workspace>>);

type CmdResult<T> = Result<T, String>;

fn with_ws<T>(
    state: &State<AppState>,
    f: impl FnOnce(&mut Workspace) -> prepro_core::Result<T>,
) -> CmdResult<T> {
    let mut guard = state
        .0
        .lock()
        .map_err(|_| "the app state is unavailable".to_string())?;
    let ws = guard.as_mut().ok_or("no project is open")?;
    f(ws).map_err(|e| e.to_string())
}

#[tauri::command]
fn default_palette() -> Vec<CategoryStyle> {
    prepro_core::default_palette()
}

#[tauri::command]
fn create_project(
    state: State<AppState>,
    path: String,
    title: String,
) -> CmdResult<ProjectSummary> {
    let ws = Workspace::create(&path, &title).map_err(|e| e.to_string())?;
    let summary = ws.summary().map_err(|e| e.to_string())?;
    *state.0.lock().map_err(|_| "the app state is unavailable")? = Some(ws);
    Ok(summary)
}

#[tauri::command]
fn open_project(state: State<AppState>, path: String) -> CmdResult<ProjectSummary> {
    let ws = Workspace::open(&path).map_err(|e| e.to_string())?;
    let summary = ws.summary().map_err(|e| e.to_string())?;
    *state.0.lock().map_err(|_| "the app state is unavailable")? = Some(ws);
    Ok(summary)
}

#[tauri::command]
fn close_project(state: State<AppState>) -> CmdResult<()> {
    *state.0.lock().map_err(|_| "the app state is unavailable")? = None;
    Ok(())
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

fn parse_id(id: &str) -> CmdResult<Uuid> {
    Uuid::parse_str(id).map_err(|_| format!("not a valid id: {id}"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            default_palette,
            create_project,
            open_project,
            close_project,
            project_summary,
            list_elements,
            search_elements,
            add_element,
            update_element,
            remove_element,
            add_document,
            set_palette,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
