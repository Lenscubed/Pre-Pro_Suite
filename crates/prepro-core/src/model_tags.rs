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

use std::collections::HashSet;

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
    /// The scene's action paragraphs, where the model's own finds can land.
    #[serde(default)]
    pub blocks: Vec<usize>,
    /// Words already tagged in the scene, so reading it skips them.
    #[serde(default)]
    pub known: Vec<String>,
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

/// Last words that make a quote part of the set or a person, never
/// something a department supplies on its own.
const SET_WORDS: [&str; 26] = [
    "room", "rooms", "door", "doors", "doorway", "window", "windows", "wall", "walls", "floor",
    "corner", "house", "flat", "garden", "hall", "steps", "stairs", "ceiling", "street", "yard",
    "side", "back", "front", "middle", "right", "left",
];
/// Last words too vague to name something a department supplies.
const VAGUE_WORDS: [&str; 16] = [
    "bit",
    "bits",
    "piece",
    "number",
    "lot",
    "sort",
    "kind",
    "sound",
    "presence",
    "way",
    "heap",
    "appearance",
    "confusion",
    "instructions",
    "speech",
    "gable",
];
const BODY_WORDS: [&str; 10] = [
    "hand",
    "hands",
    "head",
    "face",
    "eyes",
    "arm",
    "arms",
    "lip",
    "shoulders",
    "feet",
];

/// A quote the model read as a thing that is really a place, part of the
/// set, a body part, or a character's name.
fn not_a_thing(quote: &str, names: &HashSet<String>) -> bool {
    let words: Vec<String> = quote
        .split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '\'' || c == '’'))
        .filter(|w| !w.is_empty())
        .map(|w| {
            w.to_lowercase()
                .trim_end_matches("’s")
                .trim_end_matches("'s")
                .to_owned()
        })
        .collect();
    let Some(last) = words.last() else {
        return true;
    };
    // "drawing-room" ends in "room".
    let last = last.rsplit('-').next().unwrap_or(last).to_owned();
    SET_WORDS.contains(&last.as_str())
        || BODY_WORDS.contains(&last.as_str())
        || VAGUE_WORDS.contains(&last.as_str())
        || (quote.chars().any(char::is_alphabetic)
            && !quote.chars().any(char::is_lowercase)
            && names.contains(&last))
        || words.iter().all(|w| names.contains(w))
}

/// Words of the script's character names, to skip a name read as a thing.
fn name_words(blocks: &[script::Block]) -> HashSet<String> {
    blocks
        .iter()
        .filter(|b| b.kind == ElementKind::Character)
        .flat_map(|b| {
            script::cue_name(&b.text)
                .split_whitespace()
                .map(str::to_lowercase)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Where `quote` first appears in `text` as whole words, ignoring case (byte offset).
fn find_words(text: &str, quote: &str) -> Option<usize> {
    let lower = text.to_lowercase();
    let q = quote.to_lowercase();
    // Lowercasing that changes lengths would break offsets: match exactly then.
    let (hay, needle) = if lower.len() == text.len() && q.len() == quote.len() {
        (lower.as_str(), q.as_str())
    } else {
        (text, quote)
    };
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric());
    let mut from = 0;
    while let Some(i) = hay[from..].find(needle) {
        let at = from + i;
        let before = hay[..at].chars().next_back();
        let after = hay[at + needle.len()..].chars().next();
        if !word(before) && !word(after) {
            return Some(at);
        }
        from = at + needle.len().max(1);
        while !hay.is_char_boundary(from) {
            from += 1;
        }
    }
    None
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
        let names = name_words(&blocks);
        let mut out: Vec<ModelScene> = Vec::new();
        for (i, b) in blocks.iter().enumerate() {
            if b.kind == ElementKind::SceneHeading || out.is_empty() {
                out.push(ModelScene {
                    sid: b.sid.clone().unwrap_or_default(),
                    text: String::new(),
                    phrases: Vec::new(),
                    blocks: Vec::new(),
                    known: Vec::new(),
                });
            }
            let scene = out.last_mut().expect("pushed above");
            if !scene.text.is_empty() {
                scene.text.push('\n');
            }
            scene.text.push_str(&b.text);
            for s in b.spans.iter().filter(|s| s.tag.is_some()) {
                let name = s.text.trim();
                if !name.is_empty() && !scene.known.iter().any(|k| k.eq_ignore_ascii_case(name)) {
                    scene.known.push(name.to_owned());
                }
            }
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
            scene.blocks.push(i);
            let tagged: Vec<(u32, u32)> = b
                .spans
                .iter()
                .filter(|s| s.tag.is_some())
                .map(|s| (s.start, s.start + utf16_len(&s.text)))
                .collect();
            for p in lexicon::phrases(&b.text) {
                let start = utf16_len(&b.text[..p.start]);
                let len = utf16_len(&p.name);
                if tagged.iter().any(|t| start < t.1 && t.0 < start + len)
                    || not_a_thing(&p.name, &names)
                {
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
        out.retain(|s| !s.phrases.is_empty() || !s.blocks.is_empty());
        Ok(out)
    }

    /// Places the model's own finds for a scene (quotes with a category) on
    /// the script: each quote where it first appears word for word, ignoring
    /// case, in the scene's action. Quotes that aren't in the text, or that
    /// the scene's phrases already cover, are left out.
    pub fn locate_finds(
        &self,
        id: Uuid,
        scene: &ModelScene,
        finds: &[(String, String)],
    ) -> Result<Vec<ModelLabel>> {
        let blocks = script::blocks(self.script(id)?);
        let names = name_words(&blocks);
        let mut out: Vec<ModelLabel> = Vec::new();
        for (quote, category) in finds {
            let quote = quote.trim();
            if quote.is_empty() || not_a_thing(quote, &names) {
                continue;
            }
            let found = scene.blocks.iter().find_map(|&i| {
                let text = &blocks.get(i)?.text;
                find_words(text, quote).map(|at| (i, at))
            });
            let Some((block, at)) = found else { continue };
            let text = &blocks[block].text;
            // "computer" in "the computer chair" means the chair.
            let end = lexicon::compound_end(text, at, at + quote.len()).unwrap_or(at + quote.len());
            let name = text[at..end].to_owned();
            let start = utf16_len(&text[..at]);
            let len = utf16_len(&name);
            let covered = |b: usize, s: u32, l: u32| b == block && start < s + l && s < start + len;
            if scene
                .phrases
                .iter()
                .any(|p| covered(p.block, p.start, p.len))
                || out
                    .iter()
                    .any(|o| covered(o.phrase.block, o.phrase.start, o.phrase.len))
            {
                continue;
            }
            out.push(ModelLabel {
                phrase: ModelPhrase {
                    block,
                    start,
                    len,
                    name,
                    current: None,
                },
                category: Some(category.clone()),
            });
        }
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
        assert_eq!(work.len(), 2, "every scene with action gets read");
        assert!(work[1].phrases.is_empty() && !work[1].blocks.is_empty());
        assert_eq!(work[0].known, ["old revolver"]);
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
    fn rooms_bodies_and_names_are_not_things() {
        let names: HashSet<String> = ["mara", "hale"].iter().map(|s| s.to_string()).collect();
        for q in [
            "glass door",
            "Room",
            "hands",
            "MARA",
            "Mara",
            "Hale's",
            "bit",
            "sound",
            "drawing-room",
        ] {
            assert!(not_a_thing(q, &names), "{q}");
        }
        for q in [
            "REVOLVER",
            "red coat",
            "Mara's coat",
            "door key",
            "pistol-case",
        ] {
            assert!(!not_a_thing(q, &names), "{q}");
        }
    }

    #[test]
    fn places_the_models_own_finds_word_for_word() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "Night").unwrap();
        let id = ws
            .import_script(
                "INT. GARAGE - NIGHT\n\nMara lights a Road Flare. The flare-gun sits by it.\n",
                "Draft",
            )
            .unwrap()
            .document
            .id;
        let work = ws.model_work(id).unwrap();
        let finds = [
            ("road flare".to_string(), "special_effects".to_string()),
            ("flare".to_string(), "props".to_string()),
            ("motorbike".to_string(), "vehicles_animals".to_string()),
            ("a road".to_string(), "props".to_string()),
        ];
        let got = ws.locate_finds(id, &work[0], &finds).unwrap();
        let names: Vec<_> = got
            .iter()
            .map(|l| (l.phrase.name.as_str(), l.category.as_deref()))
            .collect();
        assert_eq!(
            names[0],
            ("Road Flare", Some("special_effects")),
            "kept as written"
        );
        assert!(
            !names.iter().any(|(n, _)| *n == "motorbike"),
            "not in the text"
        );
        assert!(
            !names.iter().any(|(n, _)| n.eq_ignore_ascii_case("a road")),
            "overlaps a find"
        );
        let out = ws.apply_model_labels(id, &got).unwrap();
        assert!(out.added >= 1);
        assert!(
            ws.scenes(id).unwrap()[0]
                .tags
                .iter()
                .any(|t| t.name == "Road Flare")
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
