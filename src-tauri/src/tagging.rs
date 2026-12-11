//! The optional tagging model: download it once, then use it to find more
//! breakdown suggestions in a script. The model file lives in the app's data
//! folder, not in any production, and is checked against a pinned checksum
//! before it's ever loaded.

use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use prepro_core::{ModelLabel, ModelPhrase, Uuid};
use prepro_model::{Choice, MODEL, Tagger};
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{AppState, CmdResult, UNAVAILABLE, with_ws};

/// Download sources, tried in order. The first is pinned to one upload; the
/// checksum guards both.
const URLS: [&str; 2] = [
    "https://huggingface.co/unsloth/granite-4.1-3b-GGUF/resolve/2a1d477796614869e2912712b07c6929290ae83b/granite-4.1-3b-Q4_K_M.gguf",
    MODEL.url,
];

#[derive(Default)]
pub(crate) struct TaggingState {
    tagger: Mutex<Option<Arc<Tagger>>>,
    busy: AtomicBool,
    cancel: AtomicBool,
}

#[derive(Serialize)]
pub(crate) struct ModelStatus {
    name: &'static str,
    license: &'static str,
    /// Approximate download size in bytes.
    bytes: u64,
    installed: bool,
    /// A download or a run is going on.
    busy: bool,
}

#[derive(Clone, Serialize)]
struct Progress {
    /// "download" or "tagging".
    stage: &'static str,
    done: u64,
    total: u64,
}

#[derive(Serialize)]
pub(crate) struct TaggingResult {
    /// Yjs update for the open editor, base64.
    update: String,
    /// New suggestions for phrases nothing tagged.
    count: usize,
    /// Word-list suggestions the model agreed with, moved, or dropped.
    kept: usize,
    moved: usize,
    dropped: usize,
    /// Scenes the model looked at.
    scenes: usize,
}

fn dir(app: &AppHandle) -> CmdResult<PathBuf> {
    let d = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("models");
    std::fs::create_dir_all(&d).map_err(|e| format!("couldn't make the models folder: {e}"))?;
    Ok(d)
}

fn model_path(app: &AppHandle) -> CmdResult<PathBuf> {
    Ok(dir(app)?.join(MODEL.file))
}

/// Clears the busy flag however a task ends.
struct Busy<'a>(&'a AtomicBool);
impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

fn start(state: &TaggingState) -> CmdResult<Busy<'_>> {
    if state.busy.swap(true, Ordering::SeqCst) {
        return Err("the tagging model is already busy".into());
    }
    state.cancel.store(false, Ordering::SeqCst);
    Ok(Busy(&state.busy))
}

#[tauri::command]
pub(crate) fn tagging_model_status(
    app: AppHandle,
    state: State<AppState>,
) -> CmdResult<ModelStatus> {
    Ok(ModelStatus {
        name: MODEL.name,
        license: MODEL.license,
        bytes: MODEL.bytes,
        installed: model_path(&app)?.is_file(),
        busy: state.tagging.busy.load(Ordering::SeqCst),
    })
}

#[tauri::command]
pub(crate) fn cancel_tagging_model(state: State<AppState>) {
    state.tagging.cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub(crate) fn remove_tagging_model(app: AppHandle, state: State<AppState>) -> CmdResult<()> {
    let _busy = start(&state.tagging)?;
    if let Ok(mut t) = state.tagging.tagger.lock() {
        *t = None;
    }
    let path = model_path(&app)?;
    if path.exists() {
        std::fs::remove_file(path).map_err(|e| format!("couldn't delete the model: {e}"))?;
    }
    Ok(())
}

/// Downloads the model, checking it against the pinned checksum.
#[tauri::command]
pub(crate) async fn download_tagging_model(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CmdResult<()> {
    let _busy = start(&state.tagging)?;
    let path = model_path(&app)?;
    if path.is_file() {
        return Ok(());
    }
    // The same TLS provider as sync (ring keeps the license check clean).
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let client = reqwest::Client::builder()
        .user_agent("Pre-Pro Suite")
        .build()
        .map_err(|e| e.to_string())?;
    let part = path.with_extension("part");
    let mut last_error = String::new();
    for url in URLS {
        match fetch(&app, &state.tagging.cancel, &client, url, &part).await {
            Ok(()) => {
                std::fs::rename(&part, &path)
                    .map_err(|e| format!("couldn't save the model: {e}"))?;
                return Ok(());
            }
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                if state.tagging.cancel.load(Ordering::SeqCst) {
                    return Err("download stopped".into());
                }
                last_error = e;
            }
        }
    }
    Err(last_error)
}

async fn fetch(
    app: &AppHandle,
    cancel: &AtomicBool,
    client: &reqwest::Client,
    url: &str,
    part: &PathBuf,
) -> CmdResult<()> {
    let offline = "couldn't download the model. Check your internet and try again.";
    let mut res = client
        .get(url)
        .send()
        .await
        .map_err(|_| offline.to_string())?;
    if !res.status().is_success() {
        return Err(format!("the download server said {}", res.status()));
    }
    let total = res.content_length().unwrap_or(MODEL.bytes);
    let mut file =
        std::fs::File::create(part).map_err(|e| format!("couldn't save the model: {e}"))?;
    let mut hash = Sha256::new();
    let mut done = 0u64;
    let mut last_emit = 0u64;
    while let Some(chunk) = res.chunk().await.map_err(|_| offline.to_string())? {
        if cancel.load(Ordering::SeqCst) {
            return Err("download stopped".into());
        }
        file.write_all(&chunk)
            .map_err(|e| format!("couldn't save the model: {e}"))?;
        hash.update(&chunk);
        done += chunk.len() as u64;
        if done - last_emit > 8 * 1024 * 1024 || done == total {
            last_emit = done;
            let _ = app.emit(
                "tagging-progress",
                Progress {
                    stage: "download",
                    done,
                    total,
                },
            );
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if got != MODEL.sha256 {
        return Err(
            "the downloaded model didn't match the expected file, so it wasn't kept".into(),
        );
    }
    Ok(())
}

/// Goes through the whole script scene by scene: double-checks the word
/// list's suggestions, asks about every untagged phrase, then has the model
/// read the scene for anything else, quoting its words. Picks land as
/// suggestions.
#[tauri::command]
pub(crate) async fn run_tagging_model(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> CmdResult<TaggingResult> {
    let id = Uuid::parse_str(&id).map_err(|_| "that script id isn't valid".to_string())?;
    let _busy = start(&state.tagging)?;
    let path = model_path(&app)?;
    if !path.is_file() {
        return Err("download the tagging model first".into());
    }
    let (work, categories) = with_ws(&state, |ws| Ok((ws.model_work(id)?, ws.model_categories())))?;
    let choices: Vec<Choice> = categories
        .iter()
        .map(|c| Choice {
            id: c.id.clone(),
            hint: prepro_model::hint_for(&c.id, &c.label),
        })
        .collect();

    let cached = state
        .tagging
        .tagger
        .lock()
        .map_err(|_| UNAVAILABLE)?
        .clone();
    let tagger = match cached {
        Some(t) => t,
        None => {
            let t = Arc::new(
                tauri::async_runtime::spawn_blocking(move || Tagger::load(&path))
                    .await
                    .map_err(|e| e.to_string())?
                    .map_err(|e| e.to_string())?,
            );
            *state.tagging.tagger.lock().map_err(|_| UNAVAILABLE)? = Some(t.clone());
            t
        }
    };

    // One blocking thread holds a model session for the whole run, so each
    // scene is read once for all three questions.
    let scenes = work.len();
    let handle = app.clone();
    let labels = tauri::async_runtime::spawn_blocking(move || -> CmdResult<Vec<ModelLabel>> {
        let state = handle.state::<AppState>();
        let mut session = tagger.session().map_err(|e| e.to_string())?;
        let total = work.len() as u64;
        let mut labels: Vec<ModelLabel> = Vec::new();
        for (i, scene) in work.iter().enumerate() {
            if state.tagging.cancel.load(Ordering::SeqCst) {
                break;
            }
            let _ = handle.emit(
                "tagging-progress",
                Progress {
                    stage: "tagging",
                    done: i as u64,
                    total,
                },
            );
            // Word-list suggestions get double-checked; untagged phrases get a
            // pick. Every phrase is asked about, a batch at a time: a busy
            // scene used to lose everything past the first batch.
            let (checks, fresh): (Vec<_>, Vec<_>) =
                scene.phrases.iter().partition(|p| p.current.is_some());
            let checks: Vec<ModelPhrase> = checks.into_iter().cloned().collect();
            let fresh: Vec<ModelPhrase> = fresh.into_iter().cloned().collect();
            let e = |e: prepro_model::Error| e.to_string();
            let mut checked = Vec::with_capacity(checks.len());
            for batch in checks.chunks(prepro_model::MAX_PHRASES) {
                let flagged: Vec<(String, String)> = batch
                    .iter()
                    .map(|p| (p.name.clone(), p.current.clone().unwrap_or_default()))
                    .collect();
                checked.extend(session.check(&scene.text, &flagged, &choices).map_err(e)?);
            }
            let mut picked = Vec::with_capacity(fresh.len());
            for batch in fresh.chunks(prepro_model::MAX_PHRASES) {
                let names: Vec<String> = batch.iter().map(|p| p.name.clone()).collect();
                picked.extend(session.label(&scene.text, &names, &choices).map_err(e)?);
            }
            // Then it reads the scene for anything neither pass asked about,
            // a few paragraphs at a time: a small model misses less that way.
            let mut known = scene.known.clone();
            known.extend(scene.phrases.iter().map(|p| p.name.clone()));
            let mut finds = Vec::new();
            if !scene.blocks.is_empty() {
                for piece in pieces(&scene.text, PIECE_WORDS) {
                    finds.extend(session.find(&piece, &known, &choices).map_err(e)?);
                    known.extend(finds.iter().map(|(q, _): &(String, String)| q.clone()));
                }
            }
            let found = with_ws(&state, |ws| ws.locate_finds(id, scene, &finds))?;
            for (phrase, category) in checks.into_iter().zip(checked) {
                labels.push(ModelLabel { phrase, category });
            }
            for (phrase, pick) in fresh.into_iter().zip(picked) {
                if pick.is_some() {
                    labels.push(ModelLabel {
                        phrase,
                        category: pick,
                    });
                }
            }
            labels.extend(found);
        }
        Ok(labels)
    })
    .await
    .map_err(|e| e.to_string())??;
    let out = with_ws(&state, |ws| ws.apply_model_labels(id, &labels))?;
    Ok(TaggingResult {
        update: B64.encode(out.update),
        count: out.added,
        kept: out.kept,
        moved: out.moved,
        dropped: out.dropped,
        scenes,
    })
}

/// About how many words the model reads at once when it looks for things.
const PIECE_WORDS: usize = 140;

/// Splits a scene into pieces of whole paragraphs, each about `words` long
/// (a longer paragraph is its own piece).
fn pieces(text: &str, words: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut count = 0;
    for para in text.split('\n').filter(|p| !p.trim().is_empty()) {
        let n = para.split_whitespace().count();
        match out.last_mut() {
            Some(last) if count + n <= words => {
                last.push('\n');
                last.push_str(para);
                count += n;
            }
            _ => {
                out.push(para.to_owned());
                count = n;
            }
        }
    }
    out
}

#[cfg(test)]
mod piece_tests {
    use super::pieces;

    #[test]
    fn pieces_keep_whole_paragraphs() {
        let text = "INT. ROOM - DAY\nOne two three.\nFour five.\n\nSix seven eight nine.";
        assert_eq!(
            pieces(text, 6),
            [
                "INT. ROOM - DAY",
                "One two three.\nFour five.",
                "Six seven eight nine."
            ]
        );
        assert_eq!(pieces(text, 100).len(), 1);
    }
}
