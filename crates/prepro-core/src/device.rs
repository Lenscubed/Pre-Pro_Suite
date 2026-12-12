//! This computer's identity and sync settings for one project.
//!
//! Kept in `<project>/.device/`, which never leaves this computer: sync
//! sends documents and the manifest, not this folder. If the project folder
//! is copied to another place (or another computer), the copy notices the
//! path changed and takes a new identity, so two copies never pose as one.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::access::Access;
use crate::error::{IoContext, Result};
use crate::project::write_atomic;

pub const DEVICE_DIR: &str = ".device";
const FILE: &str = "device.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceSettings {
    pub id: Uuid,
    /// Where the project was when this identity was made.
    pub root: String,
    /// The shared folder this project syncs through, if any.
    #[serde(default)]
    pub shared_folder: Option<String>,
    /// The sync server this project syncs through, if any.
    #[serde(default)]
    pub server: Option<ServerLink>,
    /// This computer hosts the sync server itself ("Host from this computer").
    #[serde(default)]
    pub hosting: bool,
    /// Which crew line is the person using this computer ("You").
    #[serde(default)]
    pub me: Option<Uuid>,
    /// What this computer may change, as the server last said. Kept so a
    /// crew copy stays within its limits while offline or disconnected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<Access>,
    /// The person chose Disconnect: keep the link, but don't sign in until
    /// they choose Reconnect.
    #[serde(default)]
    pub paused: bool,
}

/// How this computer signs in to a sync server. The token is a secret: it
/// stays in this computer's own settings and never syncs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerLink {
    pub url: String,
    pub token: String,
}

/// Loads this computer's settings, making a fresh identity when there is
/// none or the folder moved.
pub fn load(project_root: &Path) -> Result<DeviceSettings> {
    let root = project_root.to_string_lossy().into_owned();
    let path = project_root.join(DEVICE_DIR).join(FILE);
    let old = fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str::<DeviceSettings>(&t).ok());
    if let Some(s) = &old
        && s.root == root
    {
        return Ok(s.clone());
    }
    // Moved or copied: a new identity, but keep the settings.
    let fresh = DeviceSettings {
        id: Uuid::new_v4(),
        root,
        shared_folder: old.as_ref().and_then(|s| s.shared_folder.clone()),
        server: old.as_ref().and_then(|s| s.server.clone()),
        hosting: false,
        me: old.as_ref().and_then(|s| s.me),
        access: old.as_ref().and_then(|s| s.access),
        paused: old.as_ref().is_some_and(|s| s.paused),
    };
    save(project_root, &fresh)?;
    Ok(fresh)
}

pub fn save(project_root: &Path, settings: &DeviceSettings) -> Result<()> {
    let dir = project_root.join(DEVICE_DIR);
    fs::create_dir_all(&dir).at(&dir)?;
    let ignore = dir.join(".gitignore");
    if !ignore.is_file() {
        fs::write(&ignore, "*\n").at(&ignore)?;
    }
    write_atomic(&dir.join(FILE), &serde_json::to_vec_pretty(settings)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_is_kept_until_the_folder_moves() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        fs::create_dir_all(&a).unwrap();
        let first = load(&a).unwrap();
        assert_eq!(load(&a).unwrap().id, first.id);
        let mut s = first.clone();
        s.shared_folder = Some("/x".into());
        save(&a, &s).unwrap();
        assert_eq!(load(&a).unwrap().shared_folder.as_deref(), Some("/x"));

        let b = dir.path().join("b");
        fs::rename(&a, &b).unwrap();
        let moved = load(&b).unwrap();
        assert_ne!(moved.id, first.id);
        assert_eq!(moved.shared_folder.as_deref(), Some("/x"));
    }
}
