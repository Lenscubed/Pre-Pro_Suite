//! Shared-folder sync: no server, just a folder that Syncthing, Nextcloud,
//! Dropbox, Google Drive or a network drive keeps in step between computers.
//!
//! ```text
//! <shared folder>/
//!   Pre-Pro Suite - My Film - 1a2b3c4d/   one per project
//!     sync.json                           which project this is
//!     <device id>/                        one per computer; only it writes here
//!       manifest.json                     its copy of the project manifest
//!       <doc id>.log                      append-only Yjs updates
//! ```
//!
//! Each computer only ever writes inside its own folder, so the folder
//! service never sees two people editing one file and never makes a
//! "conflicted copy". Everyone reads everyone else's logs and Yjs merges them.
//! The project folder itself stays on each computer's own disk.

use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{Error, IoContext, Result};
use crate::project::{Manifest, write_atomic};
use crate::workspace::Workspace;

const MARKER: &str = "sync.json";
const BLOBS: &str = "blobs";
const MANIFEST: &str = "manifest.json";
/// Every log starts with this, so a stray file is never read as changes.
const LOG_MAGIC: &[u8; 8] = b"PPLOG001";
/// A log is rewritten as one snapshot once it grows past this.
const COMPACT_AT: u64 = 4 * 1024 * 1024;
/// The largest single record accepted, to stop a damaged length from
/// allocating gigabytes.
const MAX_RECORD: u32 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Marker {
    project_id: Uuid,
    title: String,
}

/// A project found in a shared folder, for "Open a shared project".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedProject {
    pub title: String,
    pub project_id: Uuid,
    /// The project's folder inside the shared folder.
    pub path: String,
    /// How many computers have written to it.
    pub computers: usize,
}

/// How the shared-folder sync is doing, for the status line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderStatus {
    /// The shared folder the person picked.
    pub folder: String,
    /// Other computers that have written to the project folder.
    pub others: usize,
    pub last_sync: Option<DateTime<Utc>>,
    /// The last problem, in plain words, if the latest round failed.
    pub problem: Option<String>,
}

/// One computer's connection to a shared folder.
pub struct FolderSync {
    shared: PathBuf,
    dir: PathBuf,
    me: Uuid,
    /// How far each (computer, document) log has been read.
    offsets: HashMap<(Uuid, Uuid), u64>,
    last_manifest: Vec<u8>,
    others: usize,
    last_sync: Option<DateTime<Utc>>,
    problem: Option<String>,
    /// Pictures already in both places, so they aren't checked again.
    blobs_done: HashSet<String>,
}

fn folder_name(m: &Manifest) -> String {
    let clean: String = m
        .title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_.()'".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim()
        .chars()
        .take(60)
        .collect();
    let short = &m.id.simple().to_string()[..8];
    format!("Pre-Pro Suite - {clean} - {short}")
}

/// Projects that have been shared into `shared`.
pub fn find_shared_projects(shared: &Path) -> Result<Vec<SharedProject>> {
    let mut out = Vec::new();
    let entries = fs::read_dir(shared).at(shared)?;
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(text) = fs::read_to_string(path.join(MARKER)) else {
            continue;
        };
        let Ok(marker) = serde_json::from_str::<Marker>(&text) else {
            continue;
        };
        let computers = device_dirs(&path).len();
        out.push(SharedProject {
            title: marker.title,
            project_id: marker.project_id,
            path: path.to_string_lossy().into_owned(),
            computers,
        });
    }
    out.sort_by_key(|p| p.title.to_lowercase());
    Ok(out)
}

fn device_dirs(dir: &Path) -> Vec<(Uuid, PathBuf)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let name = e.file_name();
            Uuid::parse_str(name.to_str()?)
                .ok()
                .map(|id| (id, e.path()))
        })
        .collect()
}

/// The newest manifest any computer has written to a shared project folder.
pub fn read_shared_manifest(project_dir: &Path) -> Result<Manifest> {
    let mut best: Option<Manifest> = None;
    for (_, dir) in device_dirs(project_dir) {
        let Ok(text) = fs::read_to_string(dir.join(MANIFEST)) else {
            continue;
        };
        let Ok(m) = serde_json::from_str::<Manifest>(&text) else {
            continue;
        };
        let better = match &best {
            None => true,
            Some(b) => m.documents.len() > b.documents.len() || m.updated_at > b.updated_at,
        };
        if better {
            best = Some(m);
        }
    }
    best.ok_or_else(|| {
        Error::Invalid(
            "that folder has no shared project in it yet; it may still be copying from the other computer".into(),
        )
    })
}

impl FolderSync {
    /// Starts syncing `ws` through the shared folder `shared`. Writes this
    /// computer's whole copy once, so others can catch up from it.
    pub fn connect(ws: &mut Workspace, shared: &Path, device: Uuid) -> Result<Self> {
        if !shared.is_dir() {
            return Err(Error::Invalid(format!(
                "the shared folder {} can't be found; is the drive or sync app running?",
                shared.display()
            )));
        }
        if ws.project().root().starts_with(shared) {
            return Err(Error::Invalid(
                "the project itself is inside that shared folder; keep the project on this computer and pick a different folder to share through".into(),
            ));
        }
        let manifest = ws.project().manifest().clone();
        let dir = find_shared_projects(shared)?
            .into_iter()
            .find(|p| p.project_id == manifest.id)
            .map(|p| PathBuf::from(p.path))
            .unwrap_or_else(|| shared.join(folder_name(&manifest)));
        fs::create_dir_all(dir.join(device.to_string())).at(&dir)?;
        let marker = Marker {
            project_id: manifest.id,
            title: manifest.title.clone(),
        };
        let marker_path = dir.join(MARKER);
        if !marker_path.is_file() {
            write_atomic(&marker_path, &serde_json::to_vec_pretty(&marker)?)?;
        }
        ws.set_sync_enabled(true);
        let mut me = Self {
            shared: shared.to_path_buf(),
            dir,
            me: device,
            offsets: HashMap::new(),
            last_manifest: Vec::new(),
            others: 0,
            last_sync: None,
            problem: None,
            blobs_done: HashSet::new(),
        };
        // Our whole state goes in first, compacted, so the log carries
        // everything even if earlier rounds were lost.
        for id in ws.synced_docs() {
            let full = ws.full_state(id)?;
            me.rewrite_log(id, &full)?;
        }
        ws.take_outgoing();
        me.write_manifest(ws)?;
        Ok(me)
    }

    pub fn shared_folder(&self) -> &Path {
        &self.shared
    }

    pub fn status(&self) -> FolderStatus {
        FolderStatus {
            folder: self.shared.to_string_lossy().into_owned(),
            others: self.others,
            last_sync: self.last_sync,
            problem: self.problem.clone(),
        }
    }

    fn own_dir(&self) -> PathBuf {
        self.dir.join(self.me.to_string())
    }

    fn log_path(&self, device: Uuid, doc: Uuid) -> PathBuf {
        self.dir.join(device.to_string()).join(format!("{doc}.log"))
    }

    fn write_manifest(&mut self, ws: &Workspace) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(ws.project().manifest())?;
        if bytes != self.last_manifest {
            write_atomic(&self.own_dir().join(MANIFEST), &bytes)?;
            self.last_manifest = bytes;
        }
        Ok(())
    }

    fn rewrite_log(&self, doc: Uuid, update: &[u8]) -> Result<()> {
        let mut bytes = Vec::with_capacity(update.len() + 12);
        bytes.extend_from_slice(LOG_MAGIC);
        push_record(&mut bytes, update);
        write_atomic(&self.log_path(self.me, doc), &bytes)
    }

    fn append(&self, ws: &Workspace, doc: Uuid, update: &[u8]) -> Result<()> {
        let path = self.log_path(self.me, doc);
        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        if size == 0 || size > COMPACT_AT {
            return self.rewrite_log(doc, &ws.full_state(doc)?);
        }
        let mut bytes = Vec::with_capacity(update.len() + 4);
        push_record(&mut bytes, update);
        let mut f = OpenOptions::new().append(true).open(&path).at(&path)?;
        f.write_all(&bytes).at(&path)?;
        f.sync_data().at(&path)?;
        Ok(())
    }

    /// One round: send local changes, then read everyone else's. Returns
    /// what changed here, so the app can refresh the screen.
    pub fn poll(&mut self, ws: &mut Workspace) -> Result<crate::sync::Applied> {
        let result = self.poll_inner(ws);
        match &result {
            Ok(_) => {
                self.problem = None;
                self.last_sync = Some(Utc::now());
            }
            Err(e) => self.problem = Some(e.to_string()),
        }
        result
    }

    fn poll_inner(&mut self, ws: &mut Workspace) -> Result<crate::sync::Applied> {
        if !self.dir.is_dir() {
            return Err(Error::Invalid(format!(
                "the shared folder {} can't be reached right now",
                self.shared.display()
            )));
        }
        for (doc, update) in ws.take_outgoing() {
            self.append(ws, doc, &update)?;
        }
        self.write_manifest(ws)?;

        let others: Vec<(Uuid, PathBuf)> = device_dirs(&self.dir)
            .into_iter()
            .filter(|(id, _)| *id != self.me)
            .collect();
        self.others = others.len();
        let mut manifest_changed = false;
        for (_, dir) in &others {
            if let Ok(text) = fs::read_to_string(dir.join(MANIFEST))
                && let Ok(m) = serde_json::from_str::<Manifest>(&text)
                && m.id == ws.project().manifest().id
            {
                manifest_changed |= ws.merge_manifest(&m)?;
            }
        }
        let docs = ws.synced_docs();
        let mut updates = Vec::new();
        for (device, _) in &others {
            for doc in &docs {
                let path = self.log_path(*device, *doc);
                let from = self.offsets.get(&(*device, *doc)).copied().unwrap_or(0);
                let (records, to) = read_log(&path, from);
                self.offsets.insert((*device, *doc), to);
                updates.extend(records.into_iter().map(|r| (*doc, r)));
            }
        }
        let mut applied = ws.apply_remote(&updates)?;
        if self.exchange_blobs(ws)? {
            // A picture arrived: screens showing it should reload.
            let comments = ws.project().comments_id();
            if !applied.changed.contains(&comments) {
                applied.changed.push(comments);
            }
        }
        applied.manifest = manifest_changed;
        if manifest_changed {
            self.write_manifest(ws)?;
        }
        Ok(applied)
    }
}

impl FolderSync {
    /// Copies pictures both ways through the shared folder's `blobs`
    /// folder. Returns whether any arrived here.
    fn exchange_blobs(&mut self, ws: &mut Workspace) -> Result<bool> {
        let dir = self.dir.join(BLOBS);
        let mut arrived = false;
        for hash in ws.referenced_blobs() {
            if self.blobs_done.contains(&hash) {
                continue;
            }
            let shared = dir.join(&hash);
            match (ws.has_blob(&hash), shared.is_file()) {
                (true, true) => {
                    self.blobs_done.insert(hash);
                }
                (true, false) => {
                    fs::create_dir_all(&dir).at(&dir)?;
                    write_atomic(&shared, &ws.blob_bytes(&hash)?)?;
                    self.blobs_done.insert(hash);
                }
                (false, true) => {
                    // A sync app may still be copying it; the hash check
                    // waits for the whole file.
                    if let Ok(bytes) = fs::read(&shared)
                        && ws.receive_blob(&hash, &bytes)?
                    {
                        arrived = true;
                        self.blobs_done.insert(hash);
                    }
                }
                (false, false) => {}
            }
        }
        Ok(arrived)
    }
}

fn push_record(out: &mut Vec<u8>, update: &[u8]) {
    out.extend_from_slice(&(update.len() as u32).to_le_bytes());
    out.extend_from_slice(update);
}

/// Reads whole records from `from` on. Stops quietly at a record that is
/// still being copied in. If the file got shorter (the other computer
/// compacted it), starts again from the top; Yjs ignores what it has seen.
fn read_log(path: &Path, from: u64) -> (Vec<Vec<u8>>, u64) {
    let Ok(mut f) = fs::File::open(path) else {
        return (Vec::new(), from);
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let mut pos = if from > len || from < LOG_MAGIC.len() as u64 {
        0
    } else {
        from
    };
    if pos == 0 {
        let mut magic = [0u8; 8];
        if f.read_exact(&mut magic).is_err() || &magic != LOG_MAGIC {
            return (Vec::new(), 0);
        }
        pos = LOG_MAGIC.len() as u64;
    } else if f.seek(SeekFrom::Start(pos)).is_err() {
        return (Vec::new(), from);
    }
    let mut out = Vec::new();
    loop {
        let mut head = [0u8; 4];
        if f.read_exact(&mut head).is_err() {
            break;
        }
        let n = u32::from_le_bytes(head);
        if n > MAX_RECORD || pos + 4 + n as u64 > len {
            break;
        }
        let mut buf = vec![0u8; n as usize];
        if f.read_exact(&mut buf).is_err() {
            break;
        }
        pos += 4 + n as u64;
        out.push(buf);
    }
    (out, pos)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, PathBuf, Workspace) {
        let dir = tempfile::tempdir().unwrap();
        let shared = dir.path().join("Dropbox");
        fs::create_dir_all(&shared).unwrap();
        let a = Workspace::create(dir.path().join("a"), "The Long Night").unwrap();
        (dir, shared, a)
    }

    #[test]
    fn two_computers_sync_through_a_folder() {
        let (dir, shared, mut a) = setup();
        a.add_element("props", "Revolver", "").unwrap();
        let mut fa = FolderSync::connect(&mut a, &shared, Uuid::new_v4()).unwrap();

        // The second computer finds the project and joins it.
        let found = find_shared_projects(&shared).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "The Long Night");
        let m = read_shared_manifest(Path::new(&found[0].path)).unwrap();
        let mut b = Workspace::create_from_manifest(dir.path().join("b"), &m).unwrap();
        let mut fb = FolderSync::connect(&mut b, &shared, Uuid::new_v4()).unwrap();
        let got = fb.poll(&mut b).unwrap();
        assert!(got.any());
        assert_eq!(b.elements()[0].name, "Revolver");
        assert_eq!(fb.status().others, 1);

        // Edits flow both ways, including new documents.
        b.add_shoot_day("2027-01-04").unwrap();
        a.add_element("props", "Pocket watch", "").unwrap();
        a.import_script("INT. KITCHEN - NIGHT\n\nMara waits.\n", "Draft")
            .unwrap();
        fb.poll(&mut b).unwrap();
        fa.poll(&mut a).unwrap();
        fb.poll(&mut b).unwrap();
        assert_eq!(a.board().days.len(), 1);
        assert_eq!(b.elements().len(), 2);
        assert_eq!(b.board().unscheduled.len(), 1);

        // Pictures travel too, after the list that points at them.
        let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
        a.add_reference_image("location:KITCHEN", png, "k.png", "Jo")
            .unwrap();
        fa.poll(&mut a).unwrap();
        fb.poll(&mut b).unwrap();
        let pics = b.reference_images(None);
        assert_eq!(pics.len(), 1);
        assert!(pics[0].available);
        assert_eq!(b.image(&pics[0].blob).unwrap().0, png);

        // A quiet round changes nothing.
        assert!(!fa.poll(&mut a).unwrap().any());
    }

    #[test]
    fn half_copied_records_wait_for_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.log");
        let mut bytes = LOG_MAGIC.to_vec();
        push_record(&mut bytes, b"one");
        push_record(&mut bytes, b"two");
        let cut = bytes.len() - 2;
        fs::write(&path, &bytes[..cut]).unwrap();
        let (got, at) = read_log(&path, 0);
        assert_eq!(got, vec![b"one".to_vec()]);
        fs::write(&path, &bytes).unwrap();
        let (got, end) = read_log(&path, at);
        assert_eq!(got, vec![b"two".to_vec()]);
        assert_eq!(end, bytes.len() as u64);
        // A compacted (shorter) file is read again from the top.
        let mut short = LOG_MAGIC.to_vec();
        push_record(&mut short, b"z");
        fs::write(&path, &short).unwrap();
        let (got, _) = read_log(&path, end);
        assert_eq!(got, vec![b"z".to_vec()]);
        // Garbage is ignored.
        fs::write(&path, b"hello world, not a log").unwrap();
        assert!(read_log(&path, 0).0.is_empty());
    }

    #[test]
    fn refuses_a_project_inside_the_shared_folder() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = Workspace::create(dir.path().join("p"), "X").unwrap();
        assert!(FolderSync::connect(&mut a, dir.path(), Uuid::new_v4()).is_err());
        assert!(FolderSync::connect(&mut a, &dir.path().join("missing"), Uuid::new_v4()).is_err());
    }
}
