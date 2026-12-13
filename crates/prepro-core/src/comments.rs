//! Comments: short notes people leave on a scene, a shoot day, a shot or an
//! element ("Can we get the red coat in a second size?"). They live in their
//! own document so that everyone on a shared production can comment, even
//! people who may only view the paperwork itself.
//!
//! A comment points at its subject with a target key such as `scene:<sid>`,
//! `day:<id>`, `shot:<id>` or `element:<id>`, or `pin:<spot>` for a pin
//! dropped on any spot of a page. A spot is `<surface>@<x>,<y>`: what it's
//! on (`page:stripboard`, `frame:<id>`) and where, as shares of its width
//! and height (the app's `src/lib/pins.ts`). Older pins name a thing on the
//! page instead (`pin:strip:<id>`). `@Name` in the text mentions someone; the
//! app highlights it. Replies hang under the first comment of a thread.
//!
//! Small profile pictures live here too (map `avatars`, name → picture), so
//! anyone who can comment can set their own.

use std::collections::BTreeMap;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::{Doc, Map, Transact, types::ToJson};

use crate::error::{Error, Result};
use crate::people::{get, read, write};
use crate::project::DocumentKind;
use crate::workspace::Workspace;

const COMMENTS: &str = "comments";
const AVATARS: &str = "avatars";
/// Each person's color (name, lowercased → "#rrggbb"), the same everywhere.
const COLORS: &str = "colors";
/// Profile pictures are small; the app shrinks them before saving.
const MAX_AVATAR_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comment {
    pub id: Uuid,
    /// What it's about, e.g. `scene:3f…` or `day:9a…`.
    pub target: String,
    /// Who wrote it, as they gave their name.
    pub author: String,
    pub text: String,
    /// When, as an RFC 3339 time.
    pub at: String,
    pub resolved: bool,
    /// Names mentioned with `@`, matched against the text as written.
    pub mentions: Vec<String>,
    /// The first comment of the thread, for a reply.
    #[serde(default)]
    pub parent: Option<Uuid>,
    /// Where it was left, in words ("Scene 3: Kitchen"), for the
    /// all-comments view.
    #[serde(default)]
    pub place: String,
    /// The app's own link back to that page (opaque to the core).
    #[serde(default)]
    pub link: String,
}

/// A new comment or reply.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewComment {
    pub target: String,
    pub author: String,
    pub text: String,
    /// Any comment in the thread being answered.
    #[serde(default)]
    pub parent: Option<Uuid>,
    #[serde(default)]
    pub place: String,
    #[serde(default)]
    pub link: String,
}

impl NewComment {
    /// A new comment about `target`, with no reply, place or link.
    pub fn on(target: &str, author: &str, text: &str) -> Self {
        Self {
            target: target.into(),
            author: author.into(),
            text: text.into(),
            ..Default::default()
        }
    }
}

pub(crate) fn valid_target(t: &str) -> bool {
    let Some((kind, id)) = t.split_once(':') else {
        return false;
    };
    matches!(
        kind,
        "scene" | "day" | "shot" | "element" | "location" | "general" | "pin"
    ) && !id.is_empty()
        && id.len() <= 300
}

/// `@Ana` or `@Ana Ruiz` when that's a known name; the longest known name wins.
fn mentions(text: &str, names: &[String]) -> Vec<String> {
    let lower = text.to_lowercase();
    let mut out: Vec<String> = Vec::new();
    let mut sorted: Vec<&String> = names.iter().collect();
    sorted.sort_by_key(|n| std::cmp::Reverse(n.len()));
    for n in sorted {
        let needle = format!("@{}", n.to_lowercase());
        if !n.trim().is_empty()
            && lower.contains(&needle)
            && !out
                .iter()
                .any(|o| o.to_lowercase().starts_with(&n.to_lowercase()))
        {
            out.push(n.clone());
        }
    }
    out
}

fn all(doc: &Doc, names: &[String]) -> Vec<Comment> {
    let map = doc.get_or_insert_map(COMMENTS);
    let txn = doc.transact();
    let mut out: Vec<Comment> = map
        .keys(&txn)
        .filter_map(|k| {
            let id = Uuid::parse_str(k).ok()?;
            let f = read(&txn, &map, k);
            let text = get(&f, "text");
            Some(Comment {
                id,
                target: get(&f, "target"),
                author: get(&f, "author"),
                mentions: mentions(&text, names),
                text,
                at: get(&f, "at"),
                resolved: get(&f, "resolved") == "yes",
                parent: Uuid::parse_str(&get(&f, "parent")).ok(),
                place: get(&f, "place"),
                link: get(&f, "link"),
            })
        })
        .collect();
    out.sort_by(|a, b| a.at.cmp(&b.at).then(a.id.cmp(&b.id)));
    out
}

impl Workspace {
    /// The comments document, made the first time someone comments. Its id
    /// comes from the project id, so two computers commenting offline share it.
    pub(crate) fn comments_doc(&mut self) -> Result<&Doc> {
        if self.comments.is_none() {
            let id = self.project.comments_id();
            let meta = self
                .project
                .add_document_with_id(DocumentKind::Comments, "Comments", id)?;
            let doc = crate::script::new_doc();
            self.outbox.watch(meta.id, &doc);
            self.project.save_doc(meta.id, &doc)?;
            self.comments = Some((meta.id, doc));
        }
        Ok(&self.comments.as_ref().expect("just made").1)
    }

    /// Names people might @mention: crew, actors, and anyone who has written
    /// in the chat (people invited but not on the crew list yet).
    pub fn mentionable(&self) -> Vec<String> {
        let mut names: Vec<String> = self.crew().into_iter().map(|c| c.name).collect();
        if let Ok(cast) = self.cast_list() {
            names.extend(cast.into_iter().map(|c| c.actor));
        }
        if let Some((_, doc)) = &self.comments {
            let map = doc.get_or_insert_map(COMMENTS);
            let txn = doc.transact();
            let keys: Vec<String> = map.keys(&txn).map(str::to_owned).collect();
            names.extend(keys.iter().map(|k| get(&read(&txn, &map, k), "author")));
        }
        names = names.into_iter().map(|n| n.trim().to_owned()).collect();
        names.retain(|n| !n.trim().is_empty());
        names.sort();
        names.dedup();
        names
    }

    /// Comments, oldest first; only those about `target` when given.
    pub fn comments(&self, target: Option<&str>) -> Vec<Comment> {
        let Some((_, doc)) = &self.comments else {
            return Vec::new();
        };
        all(doc, &self.mentionable())
            .into_iter()
            .filter(|c| target.is_none_or(|t| c.target == t))
            .collect()
    }

    /// How many open threads each target has, for the little badges.
    pub fn comment_counts(&self) -> BTreeMap<String, usize> {
        let mut out = BTreeMap::new();
        for c in self
            .comments(None)
            .into_iter()
            .filter(|c| !c.resolved && c.parent.is_none())
        {
            *out.entry(c.target).or_insert(0) += 1;
        }
        out
    }

    /// Adds a comment, or a reply when `parent` names one in the thread.
    pub fn add_comment(&mut self, new: &NewComment) -> Result<Vec<Comment>> {
        let (author, text) = (new.author.as_str(), new.text.trim());
        // A reply joins its thread's first comment and target.
        let (target, parent) = match new.parent {
            Some(p) => {
                let all = self.comments(None);
                let c = all
                    .iter()
                    .find(|c| c.id == p)
                    .ok_or_else(|| Error::Invalid("that comment is gone".into()))?;
                (c.target.clone(), Some(c.parent.unwrap_or(c.id)))
            }
            None => (new.target.clone(), None),
        };
        let target = target.as_str();
        if text.is_empty() {
            return Err(Error::Invalid("the comment is empty".into()));
        }
        if text.chars().count() > 4000 {
            return Err(Error::Invalid(
                "keep comments under 4,000 characters".into(),
            ));
        }
        if !valid_target(target) {
            return Err(Error::Invalid(format!("can't comment on \"{target}\"")));
        }
        let author = author.trim();
        let author = if author.is_empty() { "Someone" } else { author };
        let doc = self.comments_doc()?.clone();
        let map = doc.get_or_insert_map(COMMENTS);
        let id = Uuid::new_v4().to_string();
        write(
            &doc,
            &map,
            &id,
            &[
                ("target", &Some(target.to_owned())),
                ("author", &Some(author.to_owned())),
                ("text", &Some(text.to_owned())),
                ("at", &Some(Utc::now().to_rfc3339())),
                ("parent", &parent.map(|p| p.to_string())),
                ("place", &Some(new.place.trim().chars().take(200).collect())),
                ("link", &Some(new.link.chars().take(2000).collect())),
            ],
        );
        self.save_comments()?;
        Ok(self.comments(Some(target)))
    }

    pub fn resolve_comment(&mut self, id: Uuid, resolved: bool) -> Result<Vec<Comment>> {
        let target = self.comment_target(id)?;
        let doc = self.comments_doc()?.clone();
        let map = doc.get_or_insert_map(COMMENTS);
        let v = Some(if resolved { "yes" } else { "" }.to_owned());
        write(&doc, &map, &id.to_string(), &[("resolved", &v)]);
        self.save_comments()?;
        Ok(self.comments(Some(&target)))
    }

    /// Deletes a comment; deleting a thread's first comment deletes its replies.
    pub fn remove_comment(&mut self, id: Uuid) -> Result<Vec<Comment>> {
        let target = self.comment_target(id)?;
        let replies: Vec<Uuid> = self
            .comments(None)
            .into_iter()
            .filter(|c| c.parent == Some(id))
            .map(|c| c.id)
            .collect();
        let doc = self.comments_doc()?.clone();
        let map = doc.get_or_insert_map(COMMENTS);
        {
            let mut txn = doc.transact_mut();
            for r in std::iter::once(id).chain(replies) {
                map.remove(&mut txn, &r.to_string());
            }
        }
        self.save_comments()?;
        Ok(self.comments(Some(&target)))
    }

    /// Profile pictures by name (lowercased): name → picture blob.
    pub fn avatars(&self) -> BTreeMap<String, String> {
        let Some((_, doc)) = &self.comments else {
            return BTreeMap::new();
        };
        let map = doc.get_or_insert_map(AVATARS);
        let txn = doc.transact();
        map.iter(&txn)
            .filter_map(|(k, v)| match v.to_json(&txn) {
                yrs::Any::String(s) if !s.is_empty() => Some((k.to_owned(), s.to_string())),
                _ => None,
            })
            .collect()
    }

    /// Sets (or with `None`, removes) the picture for `name`.
    pub fn set_avatar(
        &mut self,
        name: &str,
        bytes: Option<&[u8]>,
    ) -> Result<BTreeMap<String, String>> {
        let key = name.trim().to_lowercase();
        if key.is_empty() {
            return Err(Error::Invalid("type your name first".into()));
        }
        let blob = match bytes {
            Some(b) if b.len() > MAX_AVATAR_BYTES => {
                return Err(Error::Invalid(
                    "that picture is too big for a profile picture".into(),
                ));
            }
            Some(b) => Some(crate::images::store_image(&self.project, b)?),
            None => None,
        };
        let doc = self.comments_doc()?.clone();
        let map = doc.get_or_insert_map(AVATARS);
        {
            let mut txn = doc.transact_mut();
            match blob {
                Some(b) => {
                    map.insert(&mut txn, key, b);
                }
                None => {
                    map.remove(&mut txn, &key);
                }
            }
        }
        self.save_comments()?;
        Ok(self.avatars())
    }

    /// Colors people picked for themselves, by name (lowercased).
    pub fn person_colors(&self) -> BTreeMap<String, String> {
        let Some((_, doc)) = &self.comments else {
            return BTreeMap::new();
        };
        let map = doc.get_or_insert_map(COLORS);
        let txn = doc.transact();
        map.iter(&txn)
            .filter_map(|(k, v)| match v.to_json(&txn) {
                yrs::Any::String(s) if is_hex_color(&s) => Some((k.to_owned(), s.to_string())),
                _ => None,
            })
            .collect()
    }

    /// Sets (or with `None`, goes back to the automatic one) `name`'s color.
    pub fn set_person_color(
        &mut self,
        name: &str,
        color: Option<&str>,
    ) -> Result<BTreeMap<String, String>> {
        let key = name.trim().to_lowercase();
        if key.is_empty() {
            return Err(Error::Invalid("type your name first".into()));
        }
        let color = color.map(|c| c.trim().to_lowercase());
        if color.as_deref().is_some_and(|c| !is_hex_color(c)) {
            return Err(Error::Invalid("pick a color from the list".into()));
        }
        let doc = self.comments_doc()?.clone();
        let map = doc.get_or_insert_map(COLORS);
        {
            let mut txn = doc.transact_mut();
            match color {
                Some(c) => {
                    map.insert(&mut txn, key, c);
                }
                None => {
                    map.remove(&mut txn, &key);
                }
            }
        }
        self.save_comments()?;
        Ok(self.person_colors())
    }

    /// Someone changed their name (added a last name, say): their messages,
    /// picture, and color follow them, so they stay one person.
    pub fn rename_person(&mut self, old: &str, new: &str) -> Result<()> {
        let (old_key, new_key) = (old.trim().to_lowercase(), new.trim().to_lowercase());
        if self.comments.is_none()
            || old_key.is_empty()
            || new_key.is_empty()
            || old.trim() == new.trim()
        {
            return Ok(());
        }
        let doc = self.comments_doc()?.clone();
        let comments = doc.get_or_insert_map(COMMENTS);
        let mine: Vec<String> = {
            let txn = doc.transact();
            comments
                .keys(&txn)
                .filter(|k| {
                    get(&read(&txn, &comments, k), "author")
                        .trim()
                        .eq_ignore_ascii_case(old.trim())
                })
                .map(str::to_owned)
                .collect()
        };
        let name = Some(new.trim().to_owned());
        for k in &mine {
            write(&doc, &comments, k, &[("author", &name)]);
        }
        if old_key != new_key {
            // (Maps first: getting one opens its own transaction.)
            let maps = [
                doc.get_or_insert_map(AVATARS),
                doc.get_or_insert_map(COLORS),
            ];
            let mut txn = doc.transact_mut();
            for map in maps {
                let had = map.get(&txn, &old_key).map(|v| v.to_json(&txn));
                if let Some(yrs::Any::String(v)) = had
                    && map.get(&txn, &new_key).is_none()
                {
                    map.insert(&mut txn, new_key.clone(), v.to_string());
                    map.remove(&mut txn, &old_key);
                }
            }
        }
        self.save_comments()
    }

    fn comment_target(&self, id: Uuid) -> Result<String> {
        self.comments(None)
            .into_iter()
            .find(|c| c.id == id)
            .map(|c| c.target)
            .ok_or_else(|| Error::Invalid("that comment is gone".into()))
    }

    pub(crate) fn save_comments(&mut self) -> Result<()> {
        let id = self
            .comments
            .as_ref()
            .map(|(id, _)| *id)
            .expect("made first");
        self.commit(id, DocumentKind::Comments)
    }
}

fn is_hex_color(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|ch| ch.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::people::CrewPatch;

    #[test]
    fn renaming_keeps_your_messages_picture_and_color() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "P").unwrap();
        ws.add_comment(&NewComment::on("general:production", "Jo", "Hi"))
            .unwrap();
        ws.set_person_color("Jo", Some("#3366cc")).unwrap();
        ws.rename_person("Jo", "Jo Park").unwrap();
        assert_eq!(ws.comments(None)[0].author, "Jo Park");
        assert_eq!(
            ws.person_colors().get("jo park").map(String::as_str),
            Some("#3366cc")
        );
        assert!(!ws.person_colors().contains_key("jo"));
    }

    #[test]
    fn comment_resolve_and_remove() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "X").unwrap();
        assert!(ws.comments(None).is_empty());
        ws.add_crew(&CrewPatch {
            name: Some("Ana Ruiz".into()),
            ..Default::default()
        })
        .unwrap();
        let list = ws
            .add_comment(&NewComment::on(
                "scene:abc",
                "Jo",
                "  @ana ruiz can we light this warmer?  ",
            ))
            .unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].text, "@ana ruiz can we light this warmer?");
        assert_eq!(list[0].mentions, vec!["Ana Ruiz"]);
        ws.add_comment(&NewComment::on("day:1", "", "Rain plan?"))
            .unwrap();
        assert_eq!(ws.comments(None)[1].author, "Someone");
        assert_eq!(ws.comment_counts().get("scene:abc"), Some(&1));
        let id = list[0].id;
        ws.resolve_comment(id, true).unwrap();
        assert_eq!(ws.comment_counts().get("scene:abc"), None);
        assert!(ws.comments(Some("scene:abc"))[0].resolved);
        ws.remove_comment(id).unwrap();
        assert!(ws.comments(Some("scene:abc")).is_empty());
        assert!(
            ws.add_comment(&NewComment::on("nonsense", "Jo", "x"))
                .is_err()
        );
        assert!(
            ws.add_comment(&NewComment::on("scene:abc", "Jo", "   "))
                .is_err()
        );

        // Kept on disk.
        let root = ws.project().root().to_path_buf();
        drop(ws);
        let ws = Workspace::open(&root).unwrap();
        assert_eq!(ws.comments(None).len(), 1);
    }

    #[test]
    fn view_only_people_can_still_comment() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "X").unwrap();
        ws.set_access(Some(crate::Access::default()));
        assert!(ws.add_element("props", "Hat", "").is_err());
        ws.add_comment(&NewComment::on("general:all", "Sam", "Looks good"))
            .unwrap();
    }

    #[test]
    fn position_pins_are_valid_targets() {
        let spot = format!("pin:page:script:{}@0.6200,0.4000", Uuid::new_v4());
        assert!(valid_target(&spot));
        assert!(valid_target("pin:frame:abc:3d@1.0000,0.0000"));
    }

    #[test]
    fn replies_and_profile_pictures() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "X").unwrap();
        let first = ws
            .add_comment(&NewComment {
                place: "Scene 3: Kitchen".into(),
                link: "{\"kind\":\"breakdown\"}".into(),
                ..NewComment::on("scene:abc", "Jo", "Warmer light?")
            })
            .unwrap()[0]
            .clone();
        assert_eq!(first.place, "Scene 3: Kitchen");
        let reply = NewComment {
            parent: Some(first.id),
            ..NewComment::on("", "Ana", "Yes, a 2K.")
        };
        let list = ws.add_comment(&reply).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[1].parent, Some(first.id));
        assert_eq!(list[1].target, "scene:abc", "a reply joins its thread");
        // Replying to a reply stays in the same thread.
        let list = ws
            .add_comment(&NewComment {
                parent: Some(list[1].id),
                ..NewComment::on("", "Jo", "Thanks")
            })
            .unwrap();
        assert_eq!(list[2].parent, Some(first.id));
        assert_eq!(
            ws.comment_counts().get("scene:abc"),
            Some(&1),
            "threads, not replies"
        );
        ws.remove_comment(first.id).unwrap();
        assert!(ws.comments(None).is_empty(), "replies go with their thread");
        assert!(
            ws.add_comment(&NewComment::on("pin:strip:abc", "Jo", "Move?"))
                .is_ok()
        );

        // A tiny PNG as a profile picture.
        let png = [
            0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, b'I', b'H', b'D', b'R',
        ];
        let pics = ws.set_avatar("Ana Ruiz", Some(&png)).unwrap();
        let blob = pics.get("ana ruiz").unwrap().clone();
        assert!(ws.referenced_blobs().contains(&blob));
        assert!(ws.set_avatar("Ana Ruiz", None).unwrap().is_empty());
        assert!(ws.set_avatar(" ", None).is_err());
        let colors = ws.set_person_color("Ana Ruiz", Some("#E5484D")).unwrap();
        assert_eq!(colors.get("ana ruiz").map(String::as_str), Some("#e5484d"));
        assert!(ws.set_person_color("Ana Ruiz", Some("red")).is_err());
        assert!(ws.set_person_color("ana ruiz", None).unwrap().is_empty());
    }
}
