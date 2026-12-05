//! Sync commands and the background loop that runs a sync round every
//! couple of seconds. The work itself is in `prepro_core::folder`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use prepro_core::{FolderStatus, FolderSync, ProjectSummary, SharedProject, Workspace, device};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{AppState, CmdResult, UNAVAILABLE, with_ws};

const ROUND: Duration = Duration::from_secs(2);

/// Shared-folder sync for the open project.
#[derive(Default)]
pub(crate) struct FolderState {
    sync: Option<FolderSync>,
    /// The folder this project is set to sync through, even while it can't
    /// be reached (a drive that isn't plugged in yet).
    wanted: Option<PathBuf>,
    /// Why connecting failed, if it did.
    problem: Option<String>,
}

impl FolderState {
    pub(crate) fn stop(&mut self) {
        *self = Self::default();
    }

    /// Picks up the open project's saved sync settings.
    pub(crate) fn resume(&mut self, ws: &mut Workspace) {
        self.stop();
        match device::load(ws.project().root()) {
            Ok(settings) => {
                self.wanted = settings.shared_folder.map(PathBuf::from);
                self.try_connect(ws, settings.id);
            }
            Err(e) => self.problem = Some(e.to_string()),
        }
    }

    fn try_connect(&mut self, ws: &mut Workspace, device: prepro_core::Uuid) {
        let Some(folder) = self.wanted.clone() else {
            return;
        };
        match FolderSync::connect(ws, &folder, device) {
            Ok(s) => {
                self.sync = Some(s);
                self.problem = None;
            }
            Err(e) => self.problem = Some(e.to_string()),
        }
    }

    fn status(&self) -> Option<FolderStatus> {
        if let Some(s) = &self.sync {
            return Some(s.status());
        }
        self.wanted.as_ref().map(|w| FolderStatus {
            folder: w.to_string_lossy().into_owned(),
            others: 0,
            last_sync: None,
            problem: self.problem.clone(),
        })
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct SyncStatus {
    pub folder: Option<FolderStatus>,
}

/// Sent to the window when changes from another computer arrive.
#[derive(Debug, Clone, Serialize)]
struct RemoteChange {
    docs: Vec<String>,
    manifest: bool,
}

/// Runs a sync round every couple of seconds for as long as the app runs.
pub(crate) fn start_loop(app: AppHandle) {
    std::thread::spawn(move || {
        let mut tick: u32 = 0;
        loop {
            std::thread::sleep(ROUND);
            tick = tick.wrapping_add(1);
            let state = app.state::<AppState>();
            let Ok(mut folder) = state.folder.lock() else {
                continue;
            };
            let Ok(mut guard) = state.ws.lock() else {
                continue;
            };
            let Some(ws) = guard.as_mut() else { continue };
            if folder.sync.is_none() {
                // Retry an unreachable folder every 15 seconds or so.
                if folder.wanted.is_some()
                    && tick.is_multiple_of(8)
                    && let Ok(settings) = device::load(ws.project().root())
                {
                    folder.try_connect(ws, settings.id);
                }
                continue;
            }
            let Some(sync) = folder.sync.as_mut() else {
                continue;
            };
            if let Ok(applied) = sync.poll(ws)
                && applied.any()
            {
                let _ = app.emit(
                    "remote-change",
                    RemoteChange {
                        docs: applied.changed.iter().map(|d| d.to_string()).collect(),
                        manifest: applied.manifest,
                    },
                );
            }
        }
    });
}

#[tauri::command]
pub(crate) fn sync_status(state: State<AppState>) -> CmdResult<SyncStatus> {
    let folder = state.folder.lock().map_err(|_| UNAVAILABLE)?;
    Ok(SyncStatus {
        folder: folder.status(),
    })
}

/// Starts syncing the open project through a shared folder.
#[tauri::command]
pub(crate) fn share_to_folder(state: State<AppState>, folder: String) -> CmdResult<SyncStatus> {
    // One way of syncing at a time: a shared folder replaces a server.
    state.remote.stop();
    let mut fs = state.folder.lock().map_err(|_| UNAVAILABLE)?;
    let mut guard = state.ws.lock().map_err(|_| UNAVAILABLE)?;
    let ws = guard.as_mut().ok_or("no project is open")?;
    let root = ws.project().root().to_path_buf();
    let mut settings = device::load(&root).map_err(|e| e.to_string())?;
    let mut sync =
        FolderSync::connect(ws, Path::new(&folder), settings.id).map_err(|e| e.to_string())?;
    sync.poll(ws).map_err(|e| e.to_string())?;
    settings.shared_folder = Some(folder.clone());
    settings.server = None;
    settings.hosting = false;
    device::save(&root, &settings).map_err(|e| e.to_string())?;
    fs.sync = Some(sync);
    fs.wanted = Some(PathBuf::from(folder));
    fs.problem = None;
    Ok(SyncStatus {
        folder: fs.status(),
    })
}

/// Stops syncing. Nothing is deleted: the shared folder keeps its copy and
/// other computers keep working.
#[tauri::command]
pub(crate) fn stop_folder_sync(state: State<AppState>) -> CmdResult<SyncStatus> {
    let mut fs = state.folder.lock().map_err(|_| UNAVAILABLE)?;
    let mut guard = state.ws.lock().map_err(|_| UNAVAILABLE)?;
    if let Some(ws) = guard.as_mut() {
        let root = ws.project().root().to_path_buf();
        let mut settings = device::load(&root).map_err(|e| e.to_string())?;
        settings.shared_folder = None;
        device::save(&root, &settings).map_err(|e| e.to_string())?;
        ws.set_sync_enabled(false);
    }
    fs.stop();
    Ok(SyncStatus { folder: None })
}

#[tauri::command]
pub(crate) fn find_shared_projects(folder: String) -> CmdResult<Vec<SharedProject>> {
    prepro_core::folder::find_shared_projects(Path::new(&folder)).map_err(|e| e.to_string())
}

/// Makes a local copy of a shared project at `path` and starts syncing it.
#[tauri::command]
pub(crate) fn join_shared_project(
    app: AppHandle,
    state: State<AppState>,
    shared: String,
    path: String,
) -> CmdResult<ProjectSummary> {
    let project_dir = PathBuf::from(&shared);
    let folder = project_dir
        .parent()
        .ok_or("that shared project has no parent folder")?
        .to_path_buf();
    let manifest =
        prepro_core::folder::read_shared_manifest(&project_dir).map_err(|e| e.to_string())?;
    let ws = Workspace::create_from_manifest(&path, &manifest).map_err(|e| e.to_string())?;
    let root = ws.project().root().to_path_buf();
    let mut settings = device::load(&root).map_err(|e| e.to_string())?;
    settings.shared_folder = Some(folder.to_string_lossy().into_owned());
    device::save(&root, &settings).map_err(|e| e.to_string())?;
    crate::set_open(&app, &state, Some(ws))?;
    {
        let mut fs = state.folder.lock().map_err(|_| UNAVAILABLE)?;
        let mut guard = state.ws.lock().map_err(|_| UNAVAILABLE)?;
        if let (Some(sync), Some(ws)) = (fs.sync.as_mut(), guard.as_mut()) {
            sync.poll(ws).map_err(|e| e.to_string())?;
        }
    }
    with_ws(&state, |ws| ws.summary())
}
