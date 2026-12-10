//! The project folder: the whole production lives in one folder on disk.
//!
//! ```text
//! My Film/
//!   project.prepro.json   manifest: title, palette, list of documents
//!   docs/<uuid>.yjs       one Yjs document per piece of paperwork
//!   blobs/<sha256>        images and PDFs, stored by content hash
//!   .index/index.sqlite   query index, rebuilt from docs/ whenever needed
//! ```
//!
//! Copying the folder copies the production. The index is disposable.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::updates::decoder::Decode;
use yrs::{Doc, ReadTxn, StateVector, Transact, Update};

use crate::categories::{CategoryStyle, default_palette, validate_palette};
use crate::error::{Error, IoContext, Result};

pub const MANIFEST_FILE: &str = "project.prepro.json";
pub const DOCS_DIR: &str = "docs";
pub const BLOBS_DIR: &str = "blobs";
pub const INDEX_DIR: &str = ".index";
/// Bump when the folder layout or manifest changes in a way older apps can't read.
pub const FORMAT_VERSION: u32 = 1;

/// The kinds of paperwork. Each document is its own Yjs doc so that access
/// can later be granted per document (the 1st AD owns the schedule, and so on).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentKind {
    /// Shared records every sheet links to: elements, cast, locations. One per project.
    Catalog,
    Script,
    Stripboard,
    ShotList,
    Storyboard,
    EquipmentList,
    CallSheet,
    /// Everyone's comments. Anyone on a shared production may add to it.
    Comments,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentMeta {
    pub id: Uuid,
    pub kind: DocumentKind,
    pub title: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub format_version: u32,
    pub id: Uuid,
    pub title: String,
    pub created_at: DateTime<Utc>,
    pub palette: Vec<CategoryStyle>,
    pub documents: Vec<DocumentMeta>,
    /// When the title or palette last changed. When two computers merge their
    /// manifests, the later change wins; documents are merged by id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<DateTime<Utc>>,
    /// Pro tools this production turned on. Saved in the project, so
    /// everyone it syncs with gets the same tools.
    #[serde(default, skip_serializing_if = "ProTools::is_off")]
    pub pro: ProTools,
    /// Which default categories added in later versions this project has
    /// been offered, so one a production deleted doesn't come back.
    /// 1 = Visual effects (0.4).
    #[serde(default)]
    pub palette_level: u32,
    /// Documents deleted on purpose (a script someone removed). Merges keep
    /// every computer's list, so a sync never brings one back. The file
    /// itself stays in `docs/`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<Uuid>,
}

/// The latest `palette_level`.
const PALETTE_LEVEL: u32 = 1;

/// Adds default categories that came after this project was made, each
/// placed after the category it sits beside in the default palette.
fn upgrade_palette(m: &mut Manifest) -> bool {
    if m.palette_level >= PALETTE_LEVEL {
        return false;
    }
    if m.palette_level < 1
        && !m.palette.iter().any(|c| c.id == "visual_effects")
        && let Some(vfx) = default_palette()
            .into_iter()
            .find(|c| c.id == "visual_effects")
    {
        let at = m
            .palette
            .iter()
            .position(|c| c.id == "special_effects")
            .map_or(m.palette.len(), |i| i + 1);
        m.palette.insert(at, vfx);
    }
    m.palette_level = PALETTE_LEVEL;
    true
}

/// Features most student crews won't need, hidden until a production turns
/// them on. Nothing here is paid; "pro" only means "out of the way".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProTools {
    /// The master switch. Off hides every pro feature, keeping the choices.
    #[serde(default)]
    pub enabled: bool,
    /// Keys from `pro_features.json` that are turned on.
    #[serde(default)]
    pub features: Vec<String>,
    /// Paperwork (Production Home card keys) this production doesn't use,
    /// hidden from Home and the jump list. Nothing in them is deleted.
    #[serde(default)]
    pub hidden: Vec<String>,
    /// The kind of production picked at setup ("student_short",
    /// "indie_feature", "union_shoot", "custom"), or empty. Only a starting point:
    /// `features` and `hidden` are what count.
    #[serde(default)]
    pub kind: String,
}

/// Production types offered at setup.
/// "custom" means the person picked the paperwork and tools by hand.
pub const PRODUCTION_KINDS: [&str; 4] = ["student_short", "indie_feature", "union_shoot", "custom"];

/// One pro feature, for the settings screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProFeature {
    pub key: String,
    pub title: String,
    pub explains: String,
    /// Which heading it sits under in the list: "Scheduling" and so on.
    #[serde(default)]
    pub group: String,
    /// The section it changes (a Production Home card key), for its color.
    #[serde(default)]
    pub section: String,
    /// Where it shows up, in plain words.
    #[serde(default, rename = "where")]
    pub where_: String,
}

/// Advanced tools that became standard features (sending call sheets, 0.4).
pub const RETIRED_PRO: [&str; 1] = ["publish_call_sheets"];

const PRO_FEATURES_JSON: &str = include_str!("pro_features.json");

/// Every pro feature, in the order they're offered. Shared with the UI.
pub fn pro_features() -> Vec<ProFeature> {
    serde_json::from_str(PRO_FEATURES_JSON).expect("pro_features.json is valid")
}

impl ProTools {
    pub fn is_off(&self) -> bool {
        !self.enabled && self.features.is_empty()
    }

    /// Whether a feature is usable: the master switch and its own toggle.
    pub fn on(&self, key: &str) -> bool {
        self.enabled && self.features.iter().any(|f| f == key)
    }
}

/// An open project folder.
#[derive(Debug)]
pub struct Project {
    root: PathBuf,
    manifest: Manifest,
}

impl Project {
    /// Makes a new project in `root`, which must be missing or empty.
    pub fn create(root: impl AsRef<Path>, title: &str) -> Result<Self> {
        let root = root.as_ref().to_path_buf();
        let title = title.trim();
        if title.is_empty() {
            return Err(Error::Invalid("the project needs a title".into()));
        }
        if root.exists() {
            let mut entries = fs::read_dir(&root).at(&root)?;
            if entries.next().is_some() {
                return Err(Error::FolderNotEmpty(root));
            }
        }
        for dir in [DOCS_DIR, BLOBS_DIR] {
            let p = root.join(dir);
            fs::create_dir_all(&p).at(&p)?;
        }
        let now = Utc::now();
        let catalog = DocumentMeta {
            id: Uuid::new_v4(),
            kind: DocumentKind::Catalog,
            title: "Catalog".into(),
            created_at: now,
        };
        let project = Self {
            manifest: Manifest {
                format_version: FORMAT_VERSION,
                id: Uuid::new_v4(),
                title: title.to_owned(),
                created_at: now,
                palette: default_palette(),
                documents: vec![catalog.clone()],
                updated_at: None,
                pro: ProTools::default(),
                palette_level: PALETTE_LEVEL,
                removed: Vec::new(),
            },
            root,
        };
        project.save_doc(catalog.id, &Doc::new())?;
        project.write_manifest()?;
        // Keep the index out of sync tools and version control.
        let index_dir = project.root.join(INDEX_DIR);
        fs::create_dir_all(&index_dir).at(&index_dir)?;
        let ignore = index_dir.join(".gitignore");
        fs::write(&ignore, "*\n").at(&ignore)?;
        Ok(project)
    }

    /// Makes a local copy of a project that lives on other computers, from
    /// their manifest. Every document starts empty and fills in as it syncs.
    pub fn create_from_manifest(root: impl AsRef<Path>, manifest: &Manifest) -> Result<Self> {
        let root = root.as_ref().to_path_buf();
        if manifest.format_version > FORMAT_VERSION {
            return Err(Error::NewerFormat {
                found: manifest.format_version,
                supported: FORMAT_VERSION,
            });
        }
        validate_palette(&manifest.palette).map_err(Error::Invalid)?;
        let mut project = Self::create(&root, &manifest.title)?;
        // Throw away the fresh catalog and take on the shared identity.
        fs::remove_file(project.doc_path(project.catalog_id())).at(&root)?;
        project.manifest = manifest.clone();
        for d in &project.manifest.documents {
            project.save_doc(d.id, &Doc::new())?;
        }
        project.write_manifest()?;
        Ok(project)
    }

    /// Opens an existing project folder.
    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        let root = root.as_ref().to_path_buf();
        let path = root.join(MANIFEST_FILE);
        if !path.is_file() {
            return Err(Error::NotAProject(root));
        }
        let text = fs::read_to_string(&path).at(&path)?;
        let manifest: Manifest = serde_json::from_str(&text)?;
        if manifest.format_version > FORMAT_VERSION {
            return Err(Error::NewerFormat {
                found: manifest.format_version,
                supported: FORMAT_VERSION,
            });
        }
        if manifest
            .documents
            .iter()
            .filter(|d| d.kind == DocumentKind::Catalog)
            .count()
            != 1
        {
            return Err(Error::Invalid(
                "the project must have exactly one catalog".into(),
            ));
        }
        validate_palette(&manifest.palette).map_err(Error::Invalid)?;
        let mut manifest = manifest;
        let upgraded = upgrade_palette(&mut manifest);
        let project = Self { root, manifest };
        if upgraded {
            project.write_manifest()?;
        }
        Ok(project)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    pub fn palette(&self) -> &[CategoryStyle] {
        &self.manifest.palette
    }

    pub fn catalog_id(&self) -> Uuid {
        self.manifest
            .documents
            .iter()
            .find(|d| d.kind == DocumentKind::Catalog)
            .map(|d| d.id)
            .expect("open() and create() guarantee one catalog")
    }

    /// Adds a new, empty document of `kind` and saves the manifest.
    pub fn add_document(&mut self, kind: DocumentKind, title: &str) -> Result<DocumentMeta> {
        self.add_document_with_id(kind, title, Uuid::new_v4())
    }

    /// The id the stripboard gets when it is first made. It is derived from
    /// the project id so that two computers that each start a schedule while
    /// offline end up editing the same document.
    pub fn stripboard_id(&self) -> Uuid {
        Uuid::new_v5(&self.manifest.id, b"stripboard")
    }

    /// The id the comments document gets, derived like the stripboard's.
    pub fn comments_id(&self) -> Uuid {
        Uuid::new_v5(&self.manifest.id, b"comments")
    }

    pub(crate) fn add_document_with_id(
        &mut self,
        kind: DocumentKind,
        title: &str,
        id: Uuid,
    ) -> Result<DocumentMeta> {
        if kind == DocumentKind::Catalog {
            return Err(Error::Invalid("a project has exactly one catalog".into()));
        }
        let title = title.trim();
        if title.is_empty() {
            return Err(Error::Invalid("the document needs a title".into()));
        }
        if self.manifest.documents.iter().any(|d| d.id == id) {
            return Err(Error::Invalid("that document already exists".into()));
        }
        let meta = DocumentMeta {
            id,
            kind,
            title: title.to_owned(),
            created_at: Utc::now(),
        };
        self.save_doc(meta.id, &Doc::new())?;
        self.manifest.documents.push(meta.clone());
        self.write_manifest()?;
        Ok(meta)
    }

    /// Takes a document out of the project for good (on every computer it
    /// syncs with). The catalog can't go.
    pub fn remove_document(&mut self, id: Uuid) -> Result<DocumentMeta> {
        let at = self
            .manifest
            .documents
            .iter()
            .position(|d| d.id == id)
            .ok_or_else(|| Error::Invalid("that document is already gone".into()))?;
        if self.manifest.documents[at].kind == DocumentKind::Catalog {
            return Err(Error::Invalid(
                "the breakdown lists can't be deleted".into(),
            ));
        }
        let meta = self.manifest.documents.remove(at);
        if !self.manifest.removed.contains(&id) {
            self.manifest.removed.push(id);
        }
        self.write_manifest()?;
        Ok(meta)
    }

    /// Replaces the palette after checking it.
    pub fn set_palette(&mut self, palette: Vec<CategoryStyle>) -> Result<()> {
        validate_palette(&palette).map_err(Error::Invalid)?;
        self.manifest.palette = palette;
        self.manifest.updated_at = Some(Utc::now());
        self.write_manifest()
    }

    pub fn set_pro(&mut self, pro: ProTools) -> Result<()> {
        let known = pro_features();
        let mut features = Vec::new();
        // Tools that became standard: an older copy may still list them.
        for f in pro
            .features
            .into_iter()
            .filter(|f| !RETIRED_PRO.contains(&f.as_str()))
        {
            if !known.iter().any(|k| k.key == f) {
                return Err(Error::Invalid(format!(
                    "there's no advanced production tool called \"{f}\""
                )));
            }
            if !features.contains(&f) {
                features.push(f);
            }
        }
        let mut hidden: Vec<String> = Vec::new();
        for h in pro.hidden {
            // The script is where everything starts, so it can't be hidden.
            if h != "script" && !h.is_empty() && !hidden.contains(&h) {
                hidden.push(h);
            }
        }
        let kind = if PRODUCTION_KINDS.contains(&pro.kind.as_str()) {
            pro.kind
        } else {
            String::new()
        };
        self.manifest.pro = ProTools {
            enabled: pro.enabled,
            features,
            hidden,
            kind,
        };
        self.manifest.updated_at = Some(Utc::now());
        self.write_manifest()
    }

    /// Merges another computer's manifest into this one: documents it has
    /// that we lack are added (empty, ready to sync), and its title and
    /// palette win if they were changed later. Returns the added documents.
    pub fn merge_manifest(&mut self, other: &Manifest) -> Result<Vec<DocumentMeta>> {
        if other.id != self.manifest.id {
            return Err(Error::Invalid(
                "those changes belong to a different project".into(),
            ));
        }
        let mut changed = false;
        let mut added = Vec::new();
        for id in &other.removed {
            if !self.manifest.removed.contains(id) {
                self.manifest.removed.push(*id);
                changed = true;
            }
        }
        let removed = self.manifest.removed.clone();
        let before = self.manifest.documents.len();
        self.manifest
            .documents
            .retain(|d| d.kind == DocumentKind::Catalog || !removed.contains(&d.id));
        changed |= self.manifest.documents.len() != before;
        for d in &other.documents {
            if d.kind == DocumentKind::Catalog
                || removed.contains(&d.id)
                || self.manifest.documents.iter().any(|m| m.id == d.id)
            {
                continue;
            }
            if !self.doc_path(d.id).is_file() {
                self.save_doc(d.id, &Doc::new())?;
            }
            self.manifest.documents.push(d.clone());
            added.push(d.clone());
            changed = true;
        }
        if other.updated_at > self.manifest.updated_at
            && validate_palette(&other.palette).is_ok()
            && !other.title.trim().is_empty()
        {
            self.manifest.title = other.title.clone();
            self.manifest.palette = other.palette.clone();
            self.manifest.pro = other.pro.clone();
            self.manifest.updated_at = other.updated_at;
            changed = true;
        }
        if changed {
            self.write_manifest()?;
        }
        Ok(added)
    }

    pub fn doc_path(&self, id: Uuid) -> PathBuf {
        self.root.join(DOCS_DIR).join(format!("{id}.yjs"))
    }

    pub fn index_path(&self) -> PathBuf {
        self.root.join(INDEX_DIR).join("index.sqlite")
    }

    fn known(&self, id: Uuid) -> Result<()> {
        if self.manifest.documents.iter().any(|d| d.id == id) {
            Ok(())
        } else {
            Err(Error::UnknownDocument(id.to_string()))
        }
    }

    /// Loads a document's full state.
    pub fn load_doc(&self, id: Uuid) -> Result<Doc> {
        self.known(id)?;
        let path = self.doc_path(id);
        let bytes = fs::read(&path).at(&path)?;
        let doc = crate::script::new_doc();
        {
            let update =
                Update::decode_v1(&bytes).map_err(|_| Error::BadDocument(id.to_string()))?;
            let mut txn = doc.transact_mut();
            txn.apply_update(update)
                .map_err(|_| Error::BadDocument(id.to_string()))?;
        }
        Ok(doc)
    }

    /// Saves a document's full state, atomically.
    ///
    /// Live sync (Phase 3) adds per-device update logs next to this snapshot;
    /// the snapshot stays the format other tools and backups read.
    pub fn save_doc(&self, id: Uuid, doc: &Doc) -> Result<()> {
        let bytes = doc
            .transact()
            .encode_state_as_update_v1(&StateVector::default());
        write_atomic(&self.doc_path(id), &bytes)
    }

    fn write_manifest(&self) -> Result<()> {
        let json = serde_json::to_vec_pretty(&self.manifest)?;
        write_atomic(&self.root.join(MANIFEST_FILE), &json)
    }
}

/// Writes to a temp file in the same folder, then renames over the target,
/// so a crash never leaves half a file.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir).at(dir)?;
    let tmp = dir.join(format!(
        ".{}.tmp-{}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("file"),
        Uuid::new_v4()
    ));
    fs::write(&tmp, bytes).at(&tmp)?;
    fs::rename(&tmp, path).at(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use yrs::{GetString, Text};

    #[test]
    fn older_projects_get_visual_effects_once() {
        let dir = tempfile::tempdir().unwrap();
        let p = Project::create(dir.path().join("p"), "Short").unwrap();
        // Make it look like a 0.3 project: no Visual effects, no level.
        let mut m = p.manifest().clone();
        m.palette.retain(|c| c.id != "visual_effects");
        m.palette_level = 0;
        std::fs::write(
            dir.path().join("p").join(MANIFEST_FILE),
            serde_json::to_string(&m).unwrap(),
        )
        .unwrap();
        let p = Project::open(dir.path().join("p")).unwrap();
        let ids: Vec<_> = p.palette().iter().map(|c| c.id.as_str()).collect();
        let at = ids.iter().position(|i| *i == "visual_effects").unwrap();
        assert_eq!(ids[at - 1], "special_effects");
        // A production that deletes it doesn't get it back.
        let mut m = p.manifest().clone();
        m.palette.retain(|c| c.id != "visual_effects");
        std::fs::write(
            dir.path().join("p").join(MANIFEST_FILE),
            serde_json::to_string(&m).unwrap(),
        )
        .unwrap();
        let p = Project::open(dir.path().join("p")).unwrap();
        assert!(!p.palette().iter().any(|c| c.id == "visual_effects"));
    }

    #[test]
    fn create_then_open_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("My Film");
        let p = Project::create(&root, "  My Film ").unwrap();
        assert_eq!(p.manifest().title, "My Film");
        assert!(root.join(MANIFEST_FILE).is_file());
        assert!(root.join(BLOBS_DIR).is_dir());
        assert!(p.doc_path(p.catalog_id()).is_file());

        let again = Project::open(&root).unwrap();
        assert_eq!(again.manifest(), p.manifest());
    }

    #[test]
    fn refuses_non_empty_folder_and_non_projects() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("notes.txt"), "hi").unwrap();
        assert!(matches!(
            Project::create(dir.path(), "X"),
            Err(Error::FolderNotEmpty(_))
        ));
        assert!(matches!(
            Project::open(dir.path()),
            Err(Error::NotAProject(_))
        ));
    }

    #[test]
    fn refuses_newer_format() {
        let dir = tempfile::tempdir().unwrap();
        let p = Project::create(dir.path(), "X").unwrap();
        let mut m = p.manifest().clone();
        m.format_version = FORMAT_VERSION + 1;
        fs::write(
            dir.path().join(MANIFEST_FILE),
            serde_json::to_vec(&m).unwrap(),
        )
        .unwrap();
        assert!(matches!(
            Project::open(dir.path()),
            Err(Error::NewerFormat { .. })
        ));
    }

    #[test]
    fn pro_tools_are_saved_and_merged() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = Project::create(dir.path().join("a"), "X").unwrap();
        assert!(!a.manifest().pro.on("day_out_of_days"));
        assert!(
            a.set_pro(ProTools {
                enabled: true,
                features: vec!["teleporter".into()],
                ..Default::default()
            })
            .is_err()
        );
        let mut b = Project::create(dir.path().join("b"), "X").unwrap();
        b.manifest.id = a.manifest().id;
        a.set_pro(ProTools {
            enabled: true,
            features: vec!["day_out_of_days".into(), "day_out_of_days".into()],
            ..Default::default()
        })
        .unwrap();
        assert_eq!(a.manifest().pro.features.len(), 1);
        assert!(a.manifest().pro.on("day_out_of_days"));
        assert!(!a.manifest().pro.on("costs"));
        let reopened = Project::open(dir.path().join("a")).unwrap();
        assert!(reopened.manifest().pro.on("day_out_of_days"));
        b.merge_manifest(a.manifest()).unwrap();
        assert!(b.manifest().pro.on("day_out_of_days"));
        // Hidden paperwork rides along; the script can't be hidden.
        a.set_pro(ProTools {
            hidden: vec!["script".into(), "equipment".into(), "equipment".into()],
            ..a.manifest().pro.clone()
        })
        .unwrap();
        assert_eq!(a.manifest().pro.hidden, ["equipment"]);
        assert!(a.manifest().pro.on("day_out_of_days"));
        // Every feature has a title and explanation for the settings screen.
        assert!(
            pro_features()
                .iter()
                .all(|f| !f.title.is_empty() && !f.explains.is_empty())
        );
    }

    #[test]
    fn documents_persist_their_content() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Project::create(dir.path(), "X").unwrap();
        let meta = p
            .add_document(DocumentKind::Script, "Shooting script")
            .unwrap();

        let doc = p.load_doc(meta.id).unwrap();
        let text = doc.get_or_insert_text("t");
        text.insert(&mut doc.transact_mut(), 0, "INT. KITCHEN - NIGHT");
        p.save_doc(meta.id, &doc).unwrap();

        let reopened = Project::open(dir.path()).unwrap();
        let loaded = reopened.load_doc(meta.id).unwrap();
        let t = loaded.get_or_insert_text("t");
        assert_eq!(t.get_string(&loaded.transact()), "INT. KITCHEN - NIGHT");
        assert!(p.add_document(DocumentKind::Catalog, "Second").is_err());
        assert!(matches!(
            p.load_doc(Uuid::new_v4()),
            Err(Error::UnknownDocument(_))
        ));
    }

    #[test]
    fn damaged_document_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let p = Project::create(dir.path(), "X").unwrap();
        fs::write(p.doc_path(p.catalog_id()), b"\xff\xff\xff garbage").unwrap();
        assert!(matches!(
            p.load_doc(p.catalog_id()),
            Err(Error::BadDocument(_))
        ));
    }
}
