//! The core's side of the optional tagging model: which phrases to ask
//! about, scene by scene, and turning the model's picks into suggestions.
//!
//! It works in two ways. Word-list suggestions get double-checked in their
//! scene: the model keeps them, moves them to another category, or drops
//! them (a "glass" of water is a prop; "glass" in "a glass-smooth lake" isn't).
//! Dropped suggestions stay in the text, hidden until a person asks to see
//! them. And phrases nothing tagged yet get a category, or none.
//!
//! The model itself runs elsewhere (crate `prepro-model`); the core never
//! depends on it. Only phrases the writer wrote are asked about, and every
//! pick lands as a suggestion a person accepts or rejects, like the
//! rule-based ones.

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::{ReadTxn, Transact};

use crate::error::Result;
use crate::fountain::ElementKind;
use crate::lexicon;
use crate::script::{self, Placement, Tag, TagCheck, TagStatus, utf16_len};
use crate::suggest::catalog_match;
use crate::workspace::Workspace;

/// Categories the model never picks: cast comes from character cues, and
/// production notes are for people.
const NOT_FOR_MODEL: [&str; 2] = ["cast", "production_notes"];

/// A phrase to ask the model about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelPhrase {
    /// Paragraph index in the script, and UTF-16 offset and length in it.
    pub block: usize,
    pub start: u32,
    pub len: u32,
    pub name: String,
    /// The category the word list suggested, when this asks the model to
    /// double-check a suggestion; `None` for an untagged phrase.
    #[serde(default)]
    pub current: Option<String>,
}

/// One scene's text and the untagged phrases in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelScene {
    pub sid: String,
    pub text: String,
    pub phrases: Vec<ModelPhrase>,
}

/// A category the model may pick, with its label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelCategory {
    pub id: String,
    pub label: String,
}

/// The model's pick for one phrase: a category, or `None` for nothing to
/// supply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelLabel {
    pub phrase: ModelPhrase,
    pub category: Option<String>,
}

/// What a model run changed: the Yjs update for the editor and the counts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelOutcome {
    #[serde(skip)]
    pub update: Vec<u8>,
    /// New suggestions for phrases nothing tagged.
    pub added: usize,
    /// Word-list suggestions the model agreed with, moved, or dropped.
    pub kept: usize,
    pub moved: usize,
    pub dropped: usize,
}

impl Workspace {
    /// The production's categories the model may answer with.
    pub fn model_categories(&self) -> Vec<ModelCategory> {
        self.project()
            .palette()
            .iter()
            .filter(|c| !NOT_FOR_MODEL.contains(&c.id.as_str()))
            .map(|c| ModelCategory {
                id: c.id.clone(),
                label: c.label.clone(),
            })
            .collect()
    }

    /// Every scene with something to ask: word-list suggestions the model
    /// hasn't checked yet (in any paragraph), and phrases in action lines
    /// that nothing tags yet.
    pub fn model_work(&self, id: Uuid) -> Result<Vec<ModelScene>> {
        let allowed: Vec<String> = self.model_categories().into_iter().map(|c| c.id).collect();
        let blocks = script::blocks(self.script(id)?);
        let mut out: Vec<ModelScene> = Vec::new();
        for (i, b) in blocks.iter().enumerate() {
            if b.kind == ElementKind::SceneHeading || out.is_empty() {
                out.push(ModelScene {
                    sid: b.sid.clone().unwrap_or_default(),
                    text: String::new(),
                    phrases: Vec::new(),
                });
            }
            let scene = out.last_mut().expect("pushed above");
            if !scene.text.is_empty() {
                scene.text.push('\n');
            }
            scene.text.push_str(&b.text);
            // Word-list suggestions to double-check, joining pieces of one tag.
            let mut last: Option<(&Tag, u32)> = None;
            for s in &b.spans {
                let len = utf16_len(&s.text);
                match (&s.tag, last) {
                    (Some(t), Some((prev, end))) if prev == t && end == s.start => {
                        let p = scene.phrases.last_mut().expect("pushed below");
                        p.len += len;
                        p.name.push_str(&s.text);
                    }
                    (Some(t), _)
                        if t.status == TagStatus::Suggested
                            && t.check.is_none()
                            && allowed.contains(&t.category) =>
                    {
                        scene.phrases.push(ModelPhrase {
                            block: i,
                            start: s.start,
                            len,
                            name: s.text.clone(),
                            current: Some(t.category.clone()),
                        });
                    }
                    _ => {
                        last = None;
                        continue;
                    }
                }
                last = s.tag.as_ref().map(|t| (t, s.start + len));
            }
            if b.kind != ElementKind::Action {
                continue;
            }
            let tagged: Vec<(u32, u32)> = b
                .spans
                .iter()
                .filter(|s| s.tag.is_some())
                .map(|s| (s.start, s.start + utf16_len(&s.text)))
                .collect();
            for p in lexicon::phrases(&b.text) {
                let start = utf16_len(&b.text[..p.start]);
                let len = utf16_len(&p.name);
                if tagged.iter().any(|t| start < t.1 && t.0 < start + len) {
                    continue;
                }
                scene.phrases.push(ModelPhrase {
                    block: i,
                    start,
                    len,
                    name: p.name,
                    current: None,
                });
            }
        }
        out.retain(|s| !s.phrases.is_empty());
        Ok(out)
    }

    /// Applies the model's answers and returns the change as a Yjs update for
    /// the editor. New picks become suggestions; checked word-list
    /// suggestions are marked kept, moved, or dropped. Answers for text that
    /// changed meanwhile, that something else tagged or a person accepted, or
    /// that a person rejected before are skipped.
    pub fn apply_model_labels(&mut self, id: Uuid, labels: &[ModelLabel]) -> Result<ModelOutcome> {
        let allowed: Vec<String> = self.model_categories().into_iter().map(|c| c.id).collect();
        let catalog = self.catalog.elements();
        let doc = self.script(id)?;
        let blocks = script::blocks(doc);
        let rejected = script::rejected_names(&script::rejected(doc));
        let mut placements: Vec<Placement> = Vec::new();
        let mut out = ModelOutcome::default();
        for l in labels {
            let p = &l.phrase;
            let Some(b) = blocks.get(p.block) else {
                continue;
            };
            if l.category.as_ref().is_some_and(|c| !allowed.contains(c)) {
                continue;
            }
            let units: Vec<u16> = b.text.encode_utf16().collect();
            let still = units
                .get(p.start as usize..(p.start + p.len) as usize)
                .is_some_and(|slice| String::from_utf16_lossy(slice) == p.name);
            // The tags over these words now.
            let mut at = 0u32;
            let mut over: Vec<&Tag> = Vec::new();
            for s in &b.spans {
                let len = utf16_len(&s.text);
                if let Some(t) = &s.tag
                    && p.start < at + len
                    && at < p.start + p.len
                {
                    over.push(t);
                }
                at += len;
            }
            let overlaps_new = placements.iter().any(|q| {
                q.block == p.block && p.start < q.start + q.len && q.start < p.start + p.len
            });
            if !still || overlaps_new {
                continue;
            }
            let tag = match &p.current {
                // A word-list suggestion: it must still be the same, unchecked one.
                Some(was) => {
                    let Some(&t) = over.first() else { continue };
                    if over.iter().any(|o| *o != t)
                        || t.status != TagStatus::Suggested
                        || t.check.is_some()
                        || &t.category != was
                    {
                        continue;
                    }
                    let mut t = t.clone();
                    match &l.category {
                        None => {
                            t.check = Some(TagCheck::Dropped);
                            out.dropped += 1;
                        }
                        Some(c) if c == was => {
                            t.check = Some(TagCheck::Kept);
                            out.kept += 1;
                        }
                        Some(c) => {
                            t.element = catalog_match(&catalog, c, &t.name);
                            t.category = c.clone();
                            t.check = Some(TagCheck::Moved);
                            out.moved += 1;
                        }
                    }
                    t
                }
                None => {
                    let Some(category) = &l.category else {
                        continue;
                    };
                    if !over.is_empty() || rejected.contains(&p.name.trim().to_lowercase()) {
                        continue;
                    }
                    out.added += 1;
                    Tag {
                        category: category.clone(),
                        name: p.name.clone(),
                        element: catalog_match(&catalog, category, &p.name),
                        status: TagStatus::Suggested,
                        // The model's own pick needs no second look.
                        check: Some(TagCheck::Kept),
                    }
                }
            };
            placements.push(Placement {
                block: p.block,
                start: p.start,
                len: p.len,
                tag,
            });
        }
        let before = doc.transact().state_vector();
        script::place_tags(doc, &placements);
        out.update = doc.transact().encode_state_as_update_v1(&before);
        self.save_script_pub(id)?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(phrase: &ModelPhrase, category: Option<&str>) -> ModelLabel {
        ModelLabel {
            phrase: phrase.clone(),
            category: category.map(Into::into),
        }
    }

    #[test]
    fn asks_about_untagged_phrases_and_places_picks() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "Night").unwrap();
        let id = ws
            .import_script(
                "EXT. ALLEY - NIGHT\n\nMara checks the glock and her old revolver.\n\nINT. BAR - NIGHT\n\nNothing here.\n",
                "Draft",
            )
            .unwrap()
            .document
            .id;
        // The word list already knows "revolver"; the rule suggester tags it.
        ws.suggest_tags(id).unwrap();
        let work = ws.model_work(id).unwrap();
        assert_eq!(work.len(), 1, "only scenes with something to ask");
        let asked: Vec<_> = work[0]
            .phrases
            .iter()
            .map(|p| (p.name.as_str(), p.current.as_deref()))
            .collect();
        assert_eq!(asked, [("old revolver", Some("props")), ("glock", None)]);
        assert!(work[0].text.starts_with("EXT. ALLEY - NIGHT\nMara"));
        assert!(ws.model_categories().iter().all(|c| c.id != "cast"));

        let glock = work[0].phrases[1].clone();
        let labels = [
            label(&glock, Some("props")),
            label(&glock, Some("wardrobe")),
            label(&glock, Some("cast")),
            label(&glock, None),
        ];
        let out = ws.apply_model_labels(id, &labels).unwrap();
        assert_eq!(out.added, 1, "one pick per phrase, never cast");
        assert!(!out.update.is_empty());
        let scene = &ws.scenes(id).unwrap()[0];
        assert!(scene.tags.iter().any(|t| t.name == "glock"
            && t.category == "props"
            && t.status == TagStatus::Suggested));
        let left: Vec<_> = ws.model_work(id).unwrap()[0]
            .phrases
            .iter()
            .map(|p| p.name.clone())
            .collect();
        assert_eq!(left, ["old revolver"], "tagged phrases aren't asked again");

        // Text that changed since is skipped.
        let stale = ModelPhrase {
            name: "pistol".into(),
            ..glock
        };
        assert_eq!(
            ws.apply_model_labels(id, &[label(&stale, Some("props"))])
                .unwrap()
                .added,
            0
        );
    }

    #[test]
    fn double_checks_word_list_suggestions() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "Night").unwrap();
        let id = ws
            .import_script(
                "EXT. ALLEY - NIGHT\n\nMara checks her revolver. A dog barks. She fixes her coat.\n",
                "Draft",
            )
            .unwrap()
            .document
            .id;
        ws.suggest_tags(id).unwrap();
        let work = ws.model_work(id).unwrap();
        let checks: Vec<ModelPhrase> = work[0]
            .phrases
            .iter()
            .filter(|p| p.current.is_some())
            .cloned()
            .collect();
        let by = |n: &str| {
            checks
                .iter()
                .find(|p| p.name.eq_ignore_ascii_case(n))
                .unwrap()
        };
        let (revolver, dog, coat) = (by("revolver"), by("dog"), by("coat"));
        let out = ws
            .apply_model_labels(
                id,
                &[
                    label(revolver, revolver.current.as_deref()),
                    label(dog, Some("sound_music")),
                    label(coat, None),
                ],
            )
            .unwrap();
        assert_eq!((out.kept, out.moved, out.dropped), (1, 1, 1));

        let tags = &ws.scenes(id).unwrap()[0].tags;
        assert!(tags.iter().any(|t| t.name.eq_ignore_ascii_case("revolver")));
        assert!(
            tags.iter()
                .any(|t| t.name.eq_ignore_ascii_case("dog") && t.category == "sound_music")
        );
        assert!(
            !tags.iter().any(|t| t.name.eq_ignore_ascii_case("coat")),
            "dropped suggestions stay out of the breakdown"
        );
        // The dropped one stays in the text, marked.
        let doc = ws.script(id).unwrap();
        let dropped = script::blocks(doc)
            .iter()
            .flat_map(|b| b.spans.clone())
            .filter_map(|s| s.tag)
            .filter(|t| t.dropped())
            .count();
        assert_eq!(dropped, 1);
        assert!(
            ws.model_work(id)
                .unwrap()
                .iter()
                .all(|s| s.phrases.iter().all(|p| p.current.is_none())),
            "checked suggestions aren't asked again"
        );
        // Asking twice doesn't count twice.
        let again = ws.apply_model_labels(id, &[label(coat, None)]).unwrap();
        assert_eq!(again.dropped, 0);
    }
}
