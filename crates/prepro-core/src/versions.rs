//! Saved versions ("named snapshots"): a frozen copy of the whole
//! production at a moment someone names, such as "Locked for table read".
//!
//! ```text
//! My Film/versions/<id>/version.json         name, when, who
//! My Film/versions/<id>/project.prepro.json  the manifest then
//! My Film/versions/<id>/docs/<uuid>.yjs      every document then
//! ```
//!
//! A version is never restored over the live production, which other
//! computers may be editing. It opens as a separate copy instead, so
//! nothing anyone did since is lost. Pictures stay in the shared `blobs/`
//! folder (they are stored by content and never change), so a version is
//! small. Versions stay on the computer that saved them.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{Error, IoContext, Result};
use crate::project::{BLOBS_DIR, DOCS_DIR, MANIFEST_FILE, Manifest, write_atomic};
use crate::workspace::Workspace;

pub const VERSIONS_DIR: &str = "versions";
const INFO_FILE: &str = "version.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub id: Uuid,
    pub name: String,
    pub saved_at: DateTime<Utc>,
    /// Who saved it, when the app knows a name.
    #[serde(default)]
    pub by: String,
    /// How many documents it holds.
    #[serde(default)]
    pub documents: usize,
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to).at(to)?;
    for entry in fs::read_dir(from).at(from)? {
        let entry = entry.at(from)?;
        let path = entry.path();
        let name = entry.file_name();
        // Skip half-written temp files.
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        if path.is_dir() {
            copy_dir(&path, &to.join(&name))?;
        } else {
            let dest = to.join(&name);
            fs::copy(&path, &dest).at(&dest)?;
        }
    }
    Ok(())
}

impl Workspace {
    fn versions_dir(&self) -> PathBuf {
        self.project.root().join(VERSIONS_DIR)
    }

    fn version_dir(&self, id: Uuid) -> Result<PathBuf> {
        let dir = self.versions_dir().join(id.to_string());
        if dir.join(INFO_FILE).is_file() {
            Ok(dir)
        } else {
            Err(Error::Invalid(
                "that saved version isn't on this computer".into(),
            ))
        }
    }

    /// Saves the whole production as it is now under a name.
    pub fn save_version(&mut self, name: &str, by: &str) -> Result<Version> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Invalid(
                "give the version a name, like \"Table read draft\"".into(),
            ));
        }
        if name.chars().count() > 80 {
            return Err(Error::Invalid(
                "keep the version name under 80 characters".into(),
            ));
        }
        let version = Version {
            id: Uuid::new_v4(),
            name: name.to_owned(),
            saved_at: Utc::now(),
            by: by.trim().to_owned(),
            documents: self.project.manifest().documents.len(),
        };
        let dir = self.versions_dir().join(version.id.to_string());
        let root = self.project.root().to_path_buf();
        copy_dir(&root.join(DOCS_DIR), &dir.join(DOCS_DIR))?;
        fs::copy(root.join(MANIFEST_FILE), dir.join(MANIFEST_FILE)).at(&dir)?;
        // The info file goes last: a version without it is unfinished and
        // never listed.
        write_atomic(&dir.join(INFO_FILE), &serde_json::to_vec_pretty(&version)?)?;
        Ok(version)
    }

    /// Saved versions, newest first.
    pub fn versions(&self) -> Result<Vec<Version>> {
        let dir = self.versions_dir();
        let mut out = Vec::new();
        let Ok(entries) = fs::read_dir(&dir) else {
            return Ok(out);
        };
        for entry in entries.flatten() {
            let info = entry.path().join(INFO_FILE);
            if let Some(v) = fs::read(&info)
                .ok()
                .and_then(|b| serde_json::from_slice::<Version>(&b).ok())
            {
                out.push(v);
            }
        }
        out.sort_by_key(|v| std::cmp::Reverse(v.saved_at));
        Ok(out)
    }

    pub fn rename_version(&mut self, id: Uuid, name: &str) -> Result<Version> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("the version needs a name".into()));
        }
        let info = self.version_dir(id)?.join(INFO_FILE);
        let mut v: Version = serde_json::from_slice(&fs::read(&info).at(&info)?)?;
        v.name = name.to_owned();
        write_atomic(&info, &serde_json::to_vec_pretty(&v)?)?;
        Ok(v)
    }

    pub fn delete_version(&mut self, id: Uuid) -> Result<()> {
        let dir = self.version_dir(id)?;
        fs::remove_dir_all(&dir).at(&dir)
    }

    /// Makes a separate production at `dest` from a saved version and
    /// returns its folder. The copy gets its own identity, so it never
    /// syncs with the original.
    pub fn open_version_as_copy(&self, id: Uuid, dest: impl AsRef<Path>) -> Result<PathBuf> {
        let dest = dest.as_ref().to_path_buf();
        if dest.exists() && fs::read_dir(&dest).at(&dest)?.next().is_some() {
            return Err(Error::FolderNotEmpty(dest));
        }
        let dir = self.version_dir(id)?;
        let info: Version = serde_json::from_slice(&fs::read(dir.join(INFO_FILE)).at(&dir)?)?;
        let mut manifest: Manifest =
            serde_json::from_slice(&fs::read(dir.join(MANIFEST_FILE)).at(&dir)?)?;

        // A new identity; the stripboard and comments ids follow it.
        let old = manifest.id;
        let new = Uuid::new_v4();
        let renames: Vec<(Uuid, Uuid)> = [b"stripboard".as_slice(), b"comments".as_slice()]
            .iter()
            .map(|seed| (Uuid::new_v5(&old, seed), Uuid::new_v5(&new, seed)))
            .collect();
        manifest.id = new;
        manifest.title = format!("{} ({})", manifest.title, info.name);
        manifest.updated_at = Some(Utc::now());

        copy_dir(&dir.join(DOCS_DIR), &dest.join(DOCS_DIR))?;
        for (from, to) in &renames {
            let a = dest.join(DOCS_DIR).join(format!("{from}.yjs"));
            if a.is_file() {
                let b = dest.join(DOCS_DIR).join(format!("{to}.yjs"));
                fs::rename(&a, &b).at(&b)?;
            }
            for d in manifest.documents.iter_mut().filter(|d| d.id == *from) {
                d.id = *to;
            }
        }
        copy_dir(&self.project.root().join(BLOBS_DIR), &dest.join(BLOBS_DIR))?;
        write_atomic(
            &dest.join(MANIFEST_FILE),
            &serde_json::to_vec_pretty(&manifest)?,
        )?;
        Ok(dest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = "Title: Short\n\nINT. KITCHEN - NIGHT\n\nMARA lifts the REVOLVER.\n";

    #[test]
    fn save_list_and_open_a_copy() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Short");
        let mut ws = Workspace::create(&root, "Short").unwrap();
        ws.import_script(SCRIPT, "x").unwrap();
        ws.add_shoot_day("2027-03-01").unwrap();
        assert!(ws.save_version("  ", "").is_err());
        let v = ws.save_version("Table read", "Ana").unwrap();

        // Later changes don't touch the version.
        ws.add_element("props", "Lantern", "").unwrap();
        let list = ws.versions().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Table read");
        assert_eq!(list[0].by, "Ana");

        let copy = ws
            .open_version_as_copy(v.id, dir.path().join("Copy"))
            .unwrap();
        let other = Workspace::open(&copy).unwrap();
        let s = other.summary().unwrap();
        assert_eq!(s.title, "Short (Table read)");
        assert_ne!(other.project.manifest().id, ws.project.manifest().id);
        assert!(other.search_elements("lantern").unwrap().is_empty());
        assert_eq!(other.board().days.len(), 1, "the schedule came along");

        ws.rename_version(v.id, "Locked").unwrap();
        assert_eq!(ws.versions().unwrap()[0].name, "Locked");
        ws.delete_version(v.id).unwrap();
        assert!(ws.versions().unwrap().is_empty());
        assert!(
            ws.open_version_as_copy(v.id, dir.path().join("Again"))
                .is_err()
        );
    }
}
