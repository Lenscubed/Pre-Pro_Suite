//! The core's side of the optional tagging model: which phrases to ask
//! about, scene by scene, and turning the model's picks into suggestions.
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
use crate::script::{self, Placement, Tag, TagStatus, utf16_len};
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

/// The model's pick for one phrase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelLabel {
    pub phrase: ModelPhrase,
    pub category: String,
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

    /// Every scene with phrases in its action lines that nothing tags yet.
    pub fn model_work(&self, id: Uuid) -> Result<Vec<ModelScene>> {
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
                });
            }
        }
        out.retain(|s| !s.phrases.is_empty());
        Ok(out)
    }

    /// Adds the model's picks as suggestions and returns the change as a
    /// Yjs update for the editor. Picks for text that changed meanwhile, that
    /// something else tagged, or that a person rejected before are skipped.
    pub fn apply_model_labels(
        &mut self,
        id: Uuid,
        labels: &[ModelLabel],
    ) -> Result<(Vec<u8>, usize)> {
        let allowed: Vec<String> = self.model_categories().into_iter().map(|c| c.id).collect();
        let catalog = self.catalog.elements();
        let doc = self.script(id)?;
        let blocks = script::blocks(doc);
        let rejected = script::rejected_names(&script::rejected(doc));
        let mut placements: Vec<Placement> = Vec::new();
        for l in labels {
            let p = &l.phrase;
            let Some(b) = blocks.get(p.block) else {
                continue;
            };
            if !allowed.contains(&l.category)
                || rejected.contains(&p.name.trim().to_lowercase())
            {
                continue;
            }
            // The words must still be there, untagged.
            let mut at = 0u32;
            let mut still = false;
            let mut free = true;
            for s in &b.spans {
                let len = utf16_len(&s.text);
                if s.tag.is_some() && p.start < at + len && at < p.start + p.len {
                    free = false;
                }
                at += len;
            }
            let units: Vec<u16> = b.text.encode_utf16().collect();
            if let Some(slice) = units.get(p.start as usize..(p.start + p.len) as usize) {
                still = String::from_utf16_lossy(slice) == p.name;
            }
            let overlaps_new = placements.iter().any(|q| {
                q.block == p.block && p.start < q.start + q.len && q.start < p.start + p.len
            });
            if !(still && free) || overlaps_new {
                continue;
            }
            placements.push(Placement {
                block: p.block,
                start: p.start,
                len: p.len,
                tag: Tag {
                    category: l.category.clone(),
                    name: p.name.clone(),
                    element: catalog_match(&catalog, &l.category, &p.name),
                    status: TagStatus::Suggested,
                },
            });
        }
        let before = doc.transact().state_vector();
        let n = script::place_tags(doc, &placements);
        let update = doc.transact().encode_state_as_update_v1(&before);
        self.save_script_pub(id)?;
        Ok((update, n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let names: Vec<_> = work[0].phrases.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["glock"]);
        assert!(work[0].text.starts_with("EXT. ALLEY - NIGHT\nMara"));
        assert!(ws.model_categories().iter().all(|c| c.id != "cast"));

        let glock = work[0].phrases[0].clone();
        let labels = [
            ModelLabel {
                phrase: glock.clone(),
                category: "props".into(),
            },
            ModelLabel {
                phrase: glock.clone(),
                category: "wardrobe".into(),
            },
            ModelLabel {
                phrase: glock.clone(),
                category: "cast".into(),
            },
        ];
        let (update, n) = ws.apply_model_labels(id, &labels).unwrap();
        assert_eq!(n, 1, "one pick per phrase, never cast");
        assert!(!update.is_empty());
        let scene = &ws.scenes(id).unwrap()[0];
        assert!(scene.tags.iter().any(|t| t.name == "glock"
            && t.category == "props"
            && t.status == TagStatus::Suggested));
        assert!(
            ws.model_work(id).unwrap().is_empty(),
            "tagged phrases aren't asked again"
        );

        // Text that changed since is skipped.
        let stale = ModelLabel {
            phrase: ModelPhrase {
                name: "pistol".into(),
                ..glock
            },
            category: "props".into(),
        };
        assert_eq!(ws.apply_model_labels(id, &[stale]).unwrap().1, 0);
    }
}
