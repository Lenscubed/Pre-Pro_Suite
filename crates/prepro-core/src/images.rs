//! Reference images (pro tool): photos, sketches and storyboard frames that
//! people made, attached to a shot, an element or a location.
//!
//! The list lives in the comments document, so anyone on a shared
//! production can add references, like comments. The pictures themselves
//! are blobs (stored once by their hash) and travel separately: the sync
//! server and shared folders copy any blob a computer is missing.

use std::collections::{BTreeMap, BTreeSet};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use yrs::{Map, Transact};

use crate::blobs;
use crate::comments::valid_target;
use crate::error::{Error, Result};
use crate::people::{get, read, write};
use crate::workspace::Workspace;

const IMAGES: &str = "images";
/// Large enough for a phone photo; the app shrinks pictures before adding.
pub const MAX_IMAGE_BYTES: usize = 12 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefImage {
    pub id: Uuid,
    /// What it's for: `shot:<id>`, `element:<id>` or `location:<SET>`.
    pub target: String,
    /// The picture's blob hash.
    pub blob: String,
    /// "image/jpeg", "image/png", "image/webp" or "image/gif".
    pub mime: String,
    pub name: String,
    pub caption: String,
    pub added_by: String,
    /// RFC 3339.
    pub at: String,
    /// The picture is on this computer (it may still be copying).
    pub available: bool,
}

/// The kind of picture, from its first bytes; `None` when it isn't one.
pub fn image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else {
        None
    }
}

fn valid_image_target(t: &str) -> bool {
    valid_target(t)
        && matches!(
            t.split_once(':').map(|(k, _)| k),
            Some("shot" | "element" | "location")
        )
}

/// Checks a picture and stores it once by its hash. Returns the hash.
pub(crate) fn store_image(project: &crate::project::Project, bytes: &[u8]) -> Result<String> {
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(Error::Invalid(
            "that picture is too big (over 12 MB)".into(),
        ));
    }
    image_mime(bytes).ok_or_else(|| {
        Error::Invalid(
            "that file isn't a picture the app can show (use JPEG, PNG, WebP, or GIF)".into(),
        )
    })?;
    blobs::put(project, bytes)
}

impl Workspace {
    /// Reference images, oldest first; only those for `target` when given.
    pub fn reference_images(&self, target: Option<&str>) -> Vec<RefImage> {
        let Some((_, doc)) = &self.comments else {
            return Vec::new();
        };
        let map = doc.get_or_insert_map(IMAGES);
        let txn = doc.transact();
        let mut out: Vec<RefImage> = map
            .keys(&txn)
            .filter_map(|k| {
                let id = Uuid::parse_str(k).ok()?;
                let f = read(&txn, &map, k);
                let blob = get(&f, "blob");
                if blob.is_empty() {
                    return None;
                }
                Some(RefImage {
                    id,
                    target: get(&f, "target"),
                    available: self.has_blob(&blob),
                    blob,
                    mime: get(&f, "mime"),
                    name: get(&f, "name"),
                    caption: get(&f, "caption"),
                    added_by: get(&f, "added_by"),
                    at: get(&f, "at"),
                })
            })
            .filter(|i| target.is_none_or(|t| i.target == t))
            .collect();
        out.sort_by(|a, b| a.at.cmp(&b.at).then(a.id.cmp(&b.id)));
        out
    }

    /// How many references each target has, for badges.
    pub fn reference_image_counts(&self) -> BTreeMap<String, usize> {
        let mut out = BTreeMap::new();
        for i in self.reference_images(None) {
            *out.entry(i.target).or_insert(0) += 1;
        }
        out
    }

    pub fn add_reference_image(
        &mut self,
        target: &str,
        bytes: &[u8],
        name: &str,
        added_by: &str,
    ) -> Result<Vec<RefImage>> {
        if !valid_image_target(target) {
            return Err(Error::Invalid(format!(
                "can't attach a picture to \"{target}\""
            )));
        }
        let mime = image_mime(bytes).unwrap_or_default();
        let blob = store_image(&self.project, bytes)?;
        let doc = self.comments_doc()?.clone();
        let map = doc.get_or_insert_map(IMAGES);
        let by = added_by.trim();
        write(
            &doc,
            &map,
            &Uuid::new_v4().to_string(),
            &[
                ("target", &Some(target.to_owned())),
                ("blob", &Some(blob)),
                ("mime", &Some(mime.to_owned())),
                ("name", &Some(name.trim().chars().take(120).collect())),
                (
                    "added_by",
                    &Some(if by.is_empty() { "Someone" } else { by }.to_owned()),
                ),
                ("at", &Some(Utc::now().to_rfc3339())),
            ],
        );
        self.save_comments()?;
        Ok(self.reference_images(Some(target)))
    }

    pub fn set_reference_caption(&mut self, id: Uuid, caption: &str) -> Result<Vec<RefImage>> {
        let target = self.image_target(id)?;
        let doc = self.comments_doc()?.clone();
        let map = doc.get_or_insert_map(IMAGES);
        let c = Some(caption.trim().chars().take(500).collect::<String>());
        write(&doc, &map, &id.to_string(), &[("caption", &c)]);
        self.save_comments()?;
        Ok(self.reference_images(Some(&target)))
    }

    /// Takes a picture off its target. The blob stays, in case another
    /// reference or an undo still uses it.
    pub fn remove_reference_image(&mut self, id: Uuid) -> Result<Vec<RefImage>> {
        let target = self.image_target(id)?;
        let doc = self.comments_doc()?.clone();
        let map = doc.get_or_insert_map(IMAGES);
        map.remove(&mut doc.transact_mut(), &id.to_string());
        self.save_comments()?;
        Ok(self.reference_images(Some(&target)))
    }

    fn image_target(&self, id: Uuid) -> Result<String> {
        self.reference_images(None)
            .into_iter()
            .find(|i| i.id == id)
            .map(|i| i.target)
            .ok_or_else(|| Error::Invalid("that picture is gone".into()))
    }

    /// A picture's bytes and kind.
    pub fn image(&self, blob: &str) -> Result<(Vec<u8>, &'static str)> {
        let bytes = blobs::get(&self.project, blob)?;
        let mime = image_mime(&bytes).ok_or_else(|| Error::Invalid("not a picture".into()))?;
        Ok((bytes, mime))
    }

    pub fn has_blob(&self, hash: &str) -> bool {
        blobs::exists(&self.project, hash)
    }

    /// Blobs that pictures here point at, whether or not they're here yet.
    pub fn referenced_blobs(&self) -> BTreeSet<String> {
        self.reference_images(None)
            .into_iter()
            .map(|i| i.blob)
            .chain(self.frames(None).into_iter().map(|f| f.blob))
            .chain(Some(self.production_info().banner).filter(|b| !b.is_empty()))
            .chain(Some(self.production_info().photo).filter(|b| !b.is_empty()))
            .chain(Some(self.production_info().wallpaper).filter(|b| !b.is_empty()))
            .chain(self.avatars().into_values())
            .collect()
    }

    /// Referenced blobs this computer doesn't have yet.
    pub fn missing_blobs(&self) -> Vec<String> {
        self.referenced_blobs()
            .into_iter()
            .filter(|h| !self.has_blob(h))
            .collect()
    }

    /// Keeps a blob that arrived from another computer, if its bytes match
    /// its name. Returns whether it was kept.
    pub fn receive_blob(&mut self, hash: &str, bytes: &[u8]) -> Result<bool> {
        if bytes.len() > MAX_IMAGE_BYTES || hex::encode(Sha256::digest(bytes)) != hash {
            return Ok(false);
        }
        blobs::put(&self.project, bytes)?;
        Ok(true)
    }

    pub fn blob_bytes(&self, hash: &str) -> Result<Vec<u8>> {
        blobs::get(&self.project, hash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    #[test]
    fn attach_caption_and_remove() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "T").unwrap();
        assert!(
            ws.add_reference_image("scene:x", PNG, "a.png", "Jo")
                .is_err()
        );
        assert!(
            ws.add_reference_image("shot:1", b"hello", "a.txt", "Jo")
                .is_err()
        );
        let list = ws
            .add_reference_image("location:BUS", PNG, " bus.png ", "Jo")
            .unwrap();
        assert_eq!(list.len(), 1);
        let i = &list[0];
        assert_eq!(
            (i.mime.as_str(), i.name.as_str(), i.available),
            ("image/png", "bus.png", true)
        );
        assert_eq!(ws.image(&i.blob).unwrap().0, PNG);
        assert!(ws.missing_blobs().is_empty());
        let list = ws.set_reference_caption(i.id, "Night look").unwrap();
        assert_eq!(list[0].caption, "Night look");
        assert_eq!(ws.reference_image_counts()["location:BUS"], 1);

        // A second computer gets the list first, then the picture.
        let dir2 = tempfile::tempdir().unwrap();
        let mut other =
            Workspace::create_from_manifest(dir2.path().join("q"), ws.project().manifest())
                .unwrap();
        let comments = ws.project().comments_id();
        other
            .apply_remote(&[(comments, ws.full_state(comments).unwrap())])
            .unwrap();
        let theirs = other.reference_images(None);
        assert!(!theirs[0].available);
        assert_eq!(other.missing_blobs(), std::slice::from_ref(&i.blob));
        assert!(!other.receive_blob(&i.blob, b"tampered").unwrap());
        assert!(other.receive_blob(&i.blob, PNG).unwrap());
        assert!(other.missing_blobs().is_empty());

        assert!(ws.remove_reference_image(i.id).unwrap().is_empty());
    }
}
