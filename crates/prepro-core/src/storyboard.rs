//! Storyboards: pictures of what each planned shot should look like, drawn
//! in the app or added from a file (a sketch, a photo, a phone snap of a
//! paper drawing). Every frame belongs to one shot on the shot list.
//!
//! People make every frame; the app never draws or suggests one. Frames live
//! in the catalog document next to the shots (so they need breakdown
//! access), and the pictures are blobs, copied between computers like
//! reference images.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::{Map, ReadTxn, Transact};

use crate::blobs;
use crate::error::{Error, Result};
use crate::images::{MAX_IMAGE_BYTES, image_mime};
use crate::people::{get, read, write};
use crate::workspace::Workspace;

const FRAMES: &str = "frames";
pub const CAPTION_MAX: usize = 300;
/// A blocking setup is a short list of things and a camera; this is plenty.
pub const STAGE_MAX: usize = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Frame {
    pub id: Uuid,
    /// The shot it shows.
    pub shot: Uuid,
    /// The picture's blob hash.
    pub blob: String,
    pub mime: String,
    /// Drawn on the app's sketch pad, so it can be opened there again.
    pub drawn: bool,
    /// What happens in the frame, typed by a person.
    pub caption: String,
    /// The picture is on this computer (it may still be copying).
    pub available: bool,
    /// Set up on the 3D blocking stage: the placed people, props, and
    /// camera as JSON, so it can be opened there again. Empty otherwise.
    #[serde(default)]
    pub stage: String,
}

fn picture(bytes: &[u8]) -> Result<&'static str> {
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(Error::Invalid(
            "that picture is too big (over 12 MB)".into(),
        ));
    }
    image_mime(bytes).ok_or_else(|| {
        Error::Invalid(
            "that file isn't a picture the app can show (use JPEG, PNG, WebP, or GIF)".into(),
        )
    })
}

impl Workspace {
    /// Storyboard frames in order, each shot's frames together; only one
    /// shot's when given.
    pub fn frames(&self, shot: Option<Uuid>) -> Vec<Frame> {
        let doc = self.catalog.doc();
        // Read-only, so it is safe while a caller holds a transaction.
        let txn = doc.transact();
        let Some(map) = txn.get_map(FRAMES) else {
            return Vec::new();
        };
        let mut out: Vec<(f64, Frame)> = map
            .keys(&txn)
            .filter_map(|k| {
                let id = Uuid::parse_str(k).ok()?;
                let f = read(&txn, &map, k);
                let blob = get(&f, "blob");
                let shot_id = Uuid::parse_str(&get(&f, "shot")).ok()?;
                if blob.is_empty() || shot.is_some_and(|s| s != shot_id) {
                    return None;
                }
                Some((
                    get(&f, "pos").parse().unwrap_or(0.0),
                    Frame {
                        id,
                        shot: shot_id,
                        available: blobs::exists(&self.project, &blob),
                        blob,
                        mime: get(&f, "mime"),
                        drawn: get(&f, "drawn") == "yes",
                        caption: get(&f, "caption"),
                        stage: get(&f, "stage"),
                    },
                ))
            })
            .collect();
        out.sort_by(|a, b| {
            a.1.shot
                .cmp(&b.1.shot)
                .then(a.0.total_cmp(&b.0))
                .then(a.1.id.cmp(&b.1.id))
        });
        out.into_iter().map(|(_, f)| f).collect()
    }

    fn frame(&self, id: Uuid) -> Result<Frame> {
        self.frames(None)
            .into_iter()
            .find(|f| f.id == id)
            .ok_or_else(|| Error::Invalid("that frame is gone".into()))
    }

    /// Adds a frame at the end of a shot's frames.
    pub fn add_frame(&mut self, shot: Uuid, bytes: &[u8], drawn: bool) -> Result<Vec<Frame>> {
        let shots: HashSet<Uuid> = self
            .shot_list()
            .into_iter()
            .flat_map(|s| s.shots)
            .map(|s| s.id)
            .collect();
        if !shots.contains(&shot) {
            return Err(Error::Invalid(
                "that shot is no longer on the shot list".into(),
            ));
        }
        let mime = picture(bytes)?;
        let blob = blobs::put(&self.project, bytes)?;
        let pos = self.frames(Some(shot)).len().to_string();
        let doc = self.catalog.doc();
        let map = doc.get_or_insert_map(FRAMES);
        write(
            doc,
            &map,
            &Uuid::new_v4().to_string(),
            &[
                ("shot", &Some(shot.to_string())),
                ("blob", &Some(blob)),
                ("mime", &Some(mime.to_owned())),
                ("drawn", &Some(if drawn { "yes" } else { "" }.to_owned())),
                ("pos", &Some(pos)),
            ],
        );
        self.persist_catalog()?;
        Ok(self.frames(Some(shot)))
    }

    /// Swaps a frame's picture, as after redrawing it.
    pub fn replace_frame(&mut self, id: Uuid, bytes: &[u8], drawn: bool) -> Result<Vec<Frame>> {
        let frame = self.frame(id)?;
        let mime = picture(bytes)?;
        let blob = blobs::put(&self.project, bytes)?;
        let doc = self.catalog.doc();
        let map = doc.get_or_insert_map(FRAMES);
        write(
            doc,
            &map,
            &id.to_string(),
            &[
                ("blob", &Some(blob)),
                ("mime", &Some(mime.to_owned())),
                ("drawn", &Some(if drawn { "yes" } else { "" }.to_owned())),
                // A new picture no longer matches an old blocking setup.
                ("stage", &Some(String::new())),
            ],
        );
        self.persist_catalog()?;
        Ok(self.frames(Some(frame.shot)))
    }

    /// Keeps the 3D blocking setup a frame was made from, so it can be
    /// opened and changed later. `stage` is the app's own JSON; "" clears it.
    pub fn set_frame_stage(&mut self, id: Uuid, stage: &str) -> Result<Vec<Frame>> {
        let frame = self.frame(id)?;
        if stage.len() > STAGE_MAX {
            return Err(Error::Invalid("that blocking setup is too big".into()));
        }
        if !stage.is_empty()
            && !matches!(
                serde_json::from_str::<serde_json::Value>(stage),
                Ok(serde_json::Value::Object(_))
            )
        {
            return Err(Error::Invalid(
                "that blocking setup couldn't be read".into(),
            ));
        }
        let doc = self.catalog.doc();
        let map = doc.get_or_insert_map(FRAMES);
        write(
            doc,
            &map,
            &id.to_string(),
            &[("stage", &Some(stage.to_owned()))],
        );
        self.persist_catalog()?;
        Ok(self.frames(Some(frame.shot)))
    }

    pub fn set_frame_caption(&mut self, id: Uuid, caption: &str) -> Result<Vec<Frame>> {
        let frame = self.frame(id)?;
        let caption = caption.trim();
        if caption.chars().count() > CAPTION_MAX {
            return Err(Error::Invalid(format!(
                "keep the caption short ({CAPTION_MAX} characters at most)"
            )));
        }
        let doc = self.catalog.doc();
        let map = doc.get_or_insert_map(FRAMES);
        write(
            doc,
            &map,
            &id.to_string(),
            &[("caption", &Some(caption.to_owned()))],
        );
        self.persist_catalog()?;
        Ok(self.frames(Some(frame.shot)))
    }

    /// Moves a frame to a new place among its shot's frames.
    pub fn move_frame(&mut self, id: Uuid, index: usize) -> Result<Vec<Frame>> {
        let frame = self.frame(id)?;
        let mut order: Vec<Uuid> = self
            .frames(Some(frame.shot))
            .into_iter()
            .map(|f| f.id)
            .filter(|f| *f != id)
            .collect();
        order.insert(index.min(order.len()), id);
        let doc = self.catalog.doc();
        let map = doc.get_or_insert_map(FRAMES);
        for (i, f) in order.iter().enumerate() {
            write(doc, &map, &f.to_string(), &[("pos", &Some(i.to_string()))]);
        }
        self.persist_catalog()?;
        Ok(self.frames(Some(frame.shot)))
    }

    /// Takes a frame off the storyboard. The picture's blob stays, in case
    /// an undo or another computer still points at it.
    pub fn remove_frame(&mut self, id: Uuid) -> Result<Vec<Frame>> {
        let frame = self.frame(id)?;
        let doc = self.catalog.doc();
        let map = doc.get_or_insert_map(FRAMES);
        map.remove(&mut doc.transact_mut(), &id.to_string());
        self.persist_catalog()?;
        Ok(self.frames(Some(frame.shot)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shots::ShotPatch;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n-not-a-real-picture-but-the-header-is";

    #[test]
    fn frames_belong_to_shots_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = crate::workspace::Workspace::create(dir.path().join("p"), "Night").unwrap();
        ws.import_script("INT. KITCHEN - NIGHT\n\nMara waits.\n", "Draft")
            .unwrap();
        let sid = ws.board().unscheduled[0].sid.clone();
        let shot = ws
            .add_shot(&sid, &ShotPatch::default())
            .unwrap()
            .into_iter()
            .flat_map(|s| s.shots)
            .next()
            .unwrap()
            .id;

        assert!(
            ws.add_frame(Uuid::new_v4(), PNG, false).is_err(),
            "needs a real shot"
        );
        assert!(
            ws.add_frame(shot, b"plain text", false).is_err(),
            "needs a picture"
        );
        let a = ws.add_frame(shot, PNG, true).unwrap()[0].id;
        let frames = ws.add_frame(shot, b"\xFF\xD8\xFFjpeg", false).unwrap();
        let b = frames[1].id;
        assert!(frames[0].drawn && !frames[1].drawn);
        assert_eq!(frames[1].mime, "image/jpeg");
        assert!(frames.iter().all(|f| f.available));
        assert!(
            ws.referenced_blobs().contains(&frames[1].blob),
            "blobs sync"
        );

        let moved = ws.move_frame(b, 0).unwrap();
        assert_eq!(moved.iter().map(|f| f.id).collect::<Vec<_>>(), [b, a]);
        let staged = ws.set_frame_stage(a, r#"{"v":1,"things":[]}"#).unwrap();
        assert_eq!(staged[1].stage, r#"{"v":1,"things":[]}"#);
        assert!(ws.set_frame_stage(a, "not json").is_err());
        assert!(ws.set_frame_stage(a, "[1]").is_err());
        let captioned = ws.set_frame_caption(a, " Mara turns. ").unwrap();
        assert_eq!(captioned[1].caption, "Mara turns.");
        assert!(
            ws.set_frame_caption(a, &"x".repeat(CAPTION_MAX + 1))
                .is_err()
        );
        let redrawn = ws.replace_frame(a, b"GIF89a....", true).unwrap();
        assert_eq!(redrawn[1].mime, "image/gif");
        assert_eq!(ws.remove_frame(b).unwrap().len(), 1);
        assert_eq!(ws.frames(None).len(), 1);
    }
}
