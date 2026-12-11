//! The script document: a screenplay stored as a Yjs XML fragment in the
//! same shape the editor (ProseMirror via y-prosemirror) reads and writes.
//!
//! ```text
//! fragment "script"
//!   <scene_heading sid="…" number="12">INT. KITCHEN - NIGHT</scene_heading>
//!   <action>MARA stands at the sink. A [REVOLVER]{tag} rests…</action>
//!   <character>MARA</character> <dialogue>…</dialogue> …
//! ```
//!
//! Breakdown tags are a `tag` mark (a Yjs formatting attribute) on the
//! words, so they move with the text as people edit. All offsets here are
//! UTF-16 code units, matching the editor.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::types::text::YChange;
use yrs::{
    Any, Doc, GetString, Map, Out, ReadTxn, Text, Transact, Xml, XmlElementPrelim, XmlElementRef,
    XmlFragment, XmlOut, XmlTextPrelim, XmlTextRef,
};

use crate::fountain::{ElementKind, ParsedScript};

pub const FRAGMENT: &str = "script";
pub const TAG_MARK: &str = "tag";
/// Y.Map of tags people rejected, keyed by `category|name`, so they aren't suggested again.
pub const REJECTED: &str = "rejected";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TagStatus {
    /// Proposed by the app; shown dotted until a person accepts it.
    Suggested,
    /// Confirmed by a person; flows into every sheet.
    Accepted,
}

/// What the tagging model said when it double-checked a word-list
/// suggestion in its scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TagCheck {
    /// The model agreed.
    Kept,
    /// The model picked another category.
    Moved,
    /// The model thinks it's nothing to supply here; hidden unless a person
    /// asks to see what the model dropped.
    Dropped,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tag {
    pub category: String,
    /// The element's name as tagged, such as "REVOLVER".
    pub name: String,
    /// Catalog element id once linked (always set when accepted).
    pub element: Option<String>,
    pub status: TagStatus,
    /// Set once the tagging model has double-checked a suggestion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<TagCheck>,
}

impl Tag {
    fn to_any(&self) -> Any {
        let mut m = HashMap::new();
        m.insert("category".to_owned(), Any::from(self.category.as_str()));
        m.insert("name".to_owned(), Any::from(self.name.as_str()));
        m.insert(
            "element".to_owned(),
            self.element.as_deref().map_or(Any::Null, Any::from),
        );
        m.insert(
            "status".to_owned(),
            Any::from(match self.status {
                TagStatus::Suggested => "suggested",
                TagStatus::Accepted => "accepted",
            }),
        );
        if let Some(c) = self.check {
            m.insert(
                "check".to_owned(),
                Any::from(match c {
                    TagCheck::Kept => "kept",
                    TagCheck::Moved => "moved",
                    TagCheck::Dropped => "dropped",
                }),
            );
        }
        Any::Map(Arc::new(m))
    }

    /// A suggestion the model dropped: kept in the text, left out everywhere else.
    pub fn dropped(&self) -> bool {
        self.status == TagStatus::Suggested && self.check == Some(TagCheck::Dropped)
    }

    fn from_any(v: &Any) -> Option<Self> {
        let Any::Map(m) = v else { return None };
        let s = |k: &str| match m.get(k) {
            Some(Any::String(s)) => Some(s.to_string()),
            _ => None,
        };
        Some(Tag {
            category: s("category")?,
            name: s("name").unwrap_or_default(),
            element: s("element").filter(|e| !e.is_empty()),
            status: match s("status").as_deref() {
                Some("accepted") => TagStatus::Accepted,
                _ => TagStatus::Suggested,
            },
            check: match s("check").as_deref() {
                Some("kept") => Some(TagCheck::Kept),
                Some("moved") => Some(TagCheck::Moved),
                Some("dropped") => Some(TagCheck::Dropped),
                _ => None,
            },
        })
    }
}

/// A run of text inside a block, with its tag if it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    /// UTF-16 offset within the block.
    pub start: u32,
    pub text: String,
    pub tag: Option<Tag>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub kind: ElementKind,
    pub text: String,
    pub spans: Vec<Span>,
    pub sid: Option<String>,
    pub number: Option<String>,
    /// The script revision that last changed this paragraph's words, set
    /// by the editor while a revision is in progress.
    pub rev: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneTag {
    pub category: String,
    /// The tag name: what the breakdown calls it ("John Smith").
    pub name: String,
    pub element: Option<String>,
    pub status: TagStatus,
    /// The script's own words for it, as written ("JOHN"), once per
    /// spelling. Matching goes by these; people read the tag name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scene {
    pub sid: String,
    pub number: String,
    pub heading: String,
    /// INT, EXT, INT./EXT. and so on, as written.
    pub int_ext: Option<String>,
    pub set: String,
    /// DAY, NIGHT, CONTINUOUS and so on, as written.
    pub time: Option<String>,
    /// Estimated length in eighths of a page (minimum 1).
    pub eighths: u32,
    /// Tags in reading order, without repeats of the same category and name.
    pub tags: Vec<SceneTag>,
    /// Characters with dialogue in the scene, from their cues.
    pub speaking: Vec<String>,
    /// Script revisions that changed this scene, oldest first.
    #[serde(default)]
    pub revised: Vec<String>,
    /// One line on what happens, typed by a person for breakdown sheets.
    #[serde(default)]
    pub synopsis: String,
}

pub fn utf16_len(s: &str) -> u32 {
    s.encode_utf16().count() as u32
}

/// Writes a parsed script into an empty document. Scene numbers from the
/// file are kept; the rest are numbered in order, skipping numbers in use.
pub fn write(doc: &Doc, parsed: &ParsedScript) {
    let frag = doc.get_or_insert_xml_fragment(FRAGMENT);
    let mut txn = doc.transact_mut();
    let mut used: HashSet<String> = parsed
        .elements
        .iter()
        .filter_map(|e| e.scene_number.clone())
        .collect();
    let mut next = 1u32;
    for e in &parsed.elements {
        let el: XmlElementRef = frag.push_back(&mut txn, XmlElementPrelim::empty(e.kind.tag()));
        if e.kind == ElementKind::SceneHeading {
            let number = e.scene_number.clone().unwrap_or_else(|| {
                while used.contains(&next.to_string()) {
                    next += 1;
                }
                used.insert(next.to_string());
                next.to_string()
            });
            el.insert_attribute(&mut txn, "sid", Uuid::new_v4().to_string());
            el.insert_attribute(&mut txn, "number", number);
        }
        if !e.text.is_empty() {
            el.push_back(&mut txn, XmlTextPrelim::new(e.text.as_str()));
        }
    }
}

/// What changed when a new draft replaced a script.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftChanges {
    /// Paragraphs whose words changed or are new.
    pub changed: usize,
    /// Tags carried over from paragraphs that didn't change.
    pub kept_tags: usize,
    pub new_scenes: usize,
    /// Scenes in the old draft with no match in the new one.
    pub removed_scenes: usize,
}

fn squash(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_uppercase()
}

/// Replaces the script's text with a new draft of it. Paragraphs whose words
/// didn't change keep their tags and revision star; scene headings that
/// match (by scene number, else by wording) keep their scene id and number,
/// so schedules, shot lists, and breakdowns stay linked. Changed paragraphs
/// get `rev` when a revision is in progress. Never writes words itself.
pub fn replace_draft(doc: &Doc, parsed: &ParsedScript, rev: Option<&str>) -> DraftChanges {
    let old = blocks(doc);
    let mut taken = vec![false; old.len()];
    let mut out = DraftChanges::default();
    // Match each new paragraph to an unused old one, searching forward from
    // the last match first so repeated lines ("MARA") pair up in order.
    let mut cursor = 0usize;
    let mut matches: Vec<Option<usize>> = Vec::with_capacity(parsed.elements.len());
    for e in &parsed.elements {
        let fits = |b: &Block| {
            b.kind == e.kind
                && if e.kind == ElementKind::SceneHeading {
                    (e.scene_number.is_some() && b.number == e.scene_number)
                        || squash(&b.text) == squash(&e.text)
                } else {
                    b.text == e.text
                }
        };
        let found = (cursor..old.len())
            .chain(0..cursor.min(old.len()))
            .find(|&j| !taken[j] && fits(&old[j]));
        if let Some(j) = found {
            taken[j] = true;
            cursor = j + 1;
        }
        matches.push(found);
    }
    out.removed_scenes = old
        .iter()
        .zip(&taken)
        .filter(|(b, t)| b.kind == ElementKind::SceneHeading && !**t)
        .count();

    let frag = doc.get_or_insert_xml_fragment(FRAGMENT);
    let mut placements = Vec::new();
    {
        let mut txn = doc.transact_mut();
        let len = frag.len(&txn);
        if len > 0 {
            frag.remove_range(&mut txn, 0, len);
        }
        // Every old number stays taken, even a cut scene's, so nothing
        // renumbers; a new scene goes after the one before it: 12A, 12B.
        let mut used: HashSet<String> = old
            .iter()
            .filter_map(|b| b.number.clone())
            .chain(
                parsed
                    .elements
                    .iter()
                    .filter_map(|e| e.scene_number.clone()),
            )
            .collect();
        let mut next = 1u32;
        let mut prev_number: Option<String> = None;
        for (i, (e, m)) in parsed.elements.iter().zip(&matches).enumerate() {
            let el: XmlElementRef = frag.push_back(&mut txn, XmlElementPrelim::empty(e.kind.tag()));
            let before = m.map(|j| &old[j]);
            if e.kind == ElementKind::SceneHeading {
                let (sid, number) = match before {
                    Some(b) => (
                        b.sid.clone().unwrap_or_else(|| Uuid::new_v4().to_string()),
                        e.scene_number
                            .clone()
                            .or_else(|| b.number.clone())
                            .unwrap_or_default(),
                    ),
                    None => {
                        out.new_scenes += 1;
                        let number = e.scene_number.clone().unwrap_or_else(|| {
                            let pick = match &prev_number {
                                Some(p) => (b'A'..=b'Z')
                                    .map(|c| format!("{p}{}", c as char))
                                    .find(|n| !used.contains(n)),
                                None => None,
                            };
                            let n = pick.unwrap_or_else(|| {
                                while used.contains(&next.to_string()) {
                                    next += 1;
                                }
                                next.to_string()
                            });
                            used.insert(n.clone());
                            n
                        });
                        (Uuid::new_v4().to_string(), number)
                    }
                };
                el.insert_attribute(&mut txn, "sid", sid);
                el.insert_attribute(&mut txn, "number", number.clone());
                prev_number = Some(number);
            }
            let same_words = before.is_some_and(|b| b.text == e.text);
            if let Some(r) = before.and_then(|b| b.rev.clone()).filter(|_| same_words) {
                el.insert_attribute(&mut txn, "rev", r);
            }
            if !same_words && !e.text.trim().is_empty() {
                out.changed += 1;
                if let Some(r) = rev {
                    el.insert_attribute(&mut txn, "rev", r.to_owned());
                }
            }
            if !e.text.is_empty() {
                el.push_back(&mut txn, XmlTextPrelim::new(e.text.as_str()));
            }
            if let Some(b) = before.filter(|_| same_words) {
                for sp in &b.spans {
                    if let Some(tag) = &sp.tag {
                        placements.push(Placement {
                            block: i,
                            start: sp.start,
                            len: utf16_len(&sp.text),
                            tag: tag.clone(),
                        });
                    }
                }
            }
        }
    }
    out.kept_tags = place_tags(doc, &placements);
    out
}

fn attr<T: ReadTxn>(txn: &T, el: &XmlElementRef, name: &str) -> Option<String> {
    match el.get_attribute(txn, name)? {
        Out::Any(Any::String(s)) => Some(s.to_string()),
        Out::Any(Any::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}

fn text_of<T: ReadTxn>(txn: &T, el: &XmlElementRef) -> Option<XmlTextRef> {
    el.children(txn).find_map(|c| match c {
        XmlOut::Text(t) => Some(t),
        _ => None,
    })
}

/// Every block in order, with its tagged spans.
pub fn blocks(doc: &Doc) -> Vec<Block> {
    let frag = doc.get_or_insert_xml_fragment(FRAGMENT);
    let txn = doc.transact();
    let mut out = Vec::new();
    for node in frag.children(&txn) {
        let XmlOut::Element(el) = node else { continue };
        let Some(kind) = ElementKind::from_tag(el.tag()) else {
            continue;
        };
        let mut spans = Vec::new();
        let mut text = String::new();
        let mut pos = 0u32;
        if let Some(t) = text_of(&txn, &el) {
            for d in t.diff(&txn, YChange::identity) {
                let Out::Any(Any::String(s)) = d.insert else {
                    continue;
                };
                let tag = d
                    .attributes
                    .as_ref()
                    .and_then(|a| a.get(TAG_MARK))
                    .and_then(Tag::from_any);
                spans.push(Span {
                    start: pos,
                    text: s.to_string(),
                    tag,
                });
                pos += utf16_len(&s);
                text.push_str(&s);
            }
        }
        out.push(Block {
            kind,
            text,
            spans,
            sid: attr(&txn, &el, "sid"),
            number: attr(&txn, &el, "number"),
            rev: attr(&txn, &el, "rev"),
        });
    }
    out
}

/// A line of the script that matches a search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextHit {
    /// The scene it is in ("" before the first scene heading).
    pub sid: String,
    /// The scene's place in the script, counted from 0.
    pub scene: usize,
    /// The line, shortened around the first match.
    pub text: String,
}

/// Lines that hold every word of `query` (any case), in script order.
pub fn search(doc: &Doc, query: &str, limit: usize) -> Vec<TextHit> {
    let words: Vec<String> = query.split_whitespace().map(|w| w.to_lowercase()).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut scene: Option<usize> = None;
    let mut sid = String::new();
    for b in blocks(doc) {
        if b.kind == ElementKind::SceneHeading {
            scene = Some(scene.map_or(0, |n| n + 1));
            sid = b.sid.clone().unwrap_or_default();
            continue;
        }
        // A character's name over their lines would match every search for them.
        if b.kind == ElementKind::Character {
            continue;
        }
        let low = b.text.to_lowercase();
        if !words.iter().all(|w| low.contains(w.as_str())) {
            continue;
        }
        out.push(TextHit {
            sid: sid.clone(),
            scene: scene.unwrap_or(0),
            text: snippet(&b.text, &low, &words[0]),
        });
        if out.len() >= limit {
            break;
        }
    }
    out
}

/// About 90 characters of `text` around the first `word`.
fn snippet(text: &str, low: &str, word: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let line = |c: &[char]| {
        c.iter()
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    if chars.len() <= 90 {
        return line(&chars);
    }
    // Byte offset in the lowercase text, turned into a character index.
    let at = low
        .find(word)
        .map(|b| low[..b].chars().count())
        .unwrap_or(0)
        .min(chars.len());
    let start = at.saturating_sub(30);
    let end = (start + 90).min(chars.len());
    let mut s = line(&chars[start..end]);
    if start > 0 {
        s = format!("…{s}");
    }
    if end < chars.len() {
        s.push('…');
    }
    s
}

/// Plain text of the whole script, one block per paragraph.
pub fn plain_text(doc: &Doc) -> String {
    let frag = doc.get_or_insert_xml_fragment(FRAGMENT);
    let txn = doc.transact();
    frag.children(&txn)
        .filter_map(|n| match n {
            XmlOut::Element(el) => text_of(&txn, &el).map(|t| t.get_string(&txn)),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// A tag to place on `len` UTF-16 units starting at `start` in block `block`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    pub block: usize,
    pub start: u32,
    pub len: u32,
    pub tag: Tag,
}

/// Places tags on the text. Placements outside a block's text are skipped.
pub fn place_tags(doc: &Doc, placements: &[Placement]) -> usize {
    let frag = doc.get_or_insert_xml_fragment(FRAGMENT);
    let mut txn = doc.transact_mut();
    let elements: Vec<XmlElementRef> = frag
        .children(&txn)
        .filter_map(|n| match n {
            XmlOut::Element(el) if ElementKind::from_tag(el.tag()).is_some() => Some(el),
            _ => None,
        })
        .collect();
    let mut placed = 0;
    for p in placements {
        let Some(el) = elements.get(p.block) else {
            continue;
        };
        let Some(t) = text_of(&txn, el) else { continue };
        if p.len == 0 || p.start + p.len > t.len(&txn) {
            continue;
        }
        let mut attrs = HashMap::new();
        attrs.insert(Arc::<str>::from(TAG_MARK), p.tag.to_any());
        t.format(&mut txn, p.start, p.len, attrs);
        placed += 1;
    }
    placed
}

pub fn rejected_key(category: &str, name: &str) -> String {
    format!("{}|{}", category, name.trim().to_lowercase())
}

/// The names in a set of `category|name` rejections, lowercased: once a person
/// turns down a phrase, no suggester offers it again under any category.
pub fn rejected_names(rejected: &HashSet<String>) -> HashSet<String> {
    rejected
        .iter()
        .map(|k| k.split_once('|').map_or(k.as_str(), |(_, n)| n).to_owned())
        .collect()
}

/// The `category|name` pairs people rejected in this script.
pub fn rejected(doc: &Doc) -> HashSet<String> {
    let map = doc.get_or_insert_map(REJECTED);
    let txn = doc.transact();
    map.keys(&txn).map(str::to_owned).collect()
}

/// Splits "INT. KITCHEN - NIGHT" into ("INT.", "KITCHEN", "NIGHT").
pub fn split_heading(heading: &str) -> (Option<String>, String, Option<String>) {
    let h = heading.trim();
    let upper = h.to_uppercase();
    let prefixes = [
        "INT./EXT.",
        "INT./EXT",
        "INT/EXT",
        "EXT./INT.",
        "EXT./INT",
        "EXT/INT",
        "I/E",
        "INT.",
        "INT",
        "EXT.",
        "EXT",
        "EST.",
        "EST",
    ];
    let matched = prefixes.iter().find(|p| {
        upper.starts_with(**p)
            && (upper.len() == p.len() || upper[p.len()..].starts_with([' ', '.']))
    });
    let (int_ext, rest) = match matched {
        Some(p) => (
            Some(h[..p.len()].to_owned()),
            h[p.len()..].trim_start_matches(['.', ' ']),
        ),
        None => (None, h),
    };
    match rest.rsplit_once(" - ") {
        Some((set, time)) => (int_ext, set.trim().to_owned(), Some(time.trim().to_owned())),
        None => (int_ext, rest.trim().to_owned(), None),
    }
}

/// Character name from a cue: "HALE (O.S.)" and "MARA (CONT'D)" give "HALE", "MARA".
pub fn cue_name(cue: &str) -> String {
    cue.split('(')
        .next()
        .unwrap_or("")
        .trim()
        .trim_end_matches('^')
        .trim()
        .to_owned()
}

/// Lines a block takes on a standard page, used to estimate eighths.
fn printed_lines(b: &Block) -> u32 {
    let width = match b.kind {
        ElementKind::Action | ElementKind::Centered => 60,
        ElementKind::Dialogue => 35,
        ElementKind::Parenthetical => 25,
        _ => 60,
    };
    let body: u32 = b
        .text
        .split('\n')
        .map(|l| (l.chars().count() as u32).div_ceil(width).max(1))
        .sum();
    let gap = matches!(b.kind, ElementKind::Dialogue | ElementKind::Parenthetical) as u32;
    body + (1 - gap)
}

/// A standard screenplay page holds about 54 printed lines.
const LINES_PER_PAGE: f64 = 54.0;

/// The scenes, in order. Text before the first heading is not a scene.
pub fn scenes(doc: &Doc) -> Vec<Scene> {
    let mut out: Vec<Scene> = Vec::new();
    let mut lines = 0u32;
    let finish = |scene: &mut Scene, lines: u32| {
        scene.eighths = ((lines as f64 * 8.0 / LINES_PER_PAGE).round() as u32).max(1);
    };
    for b in blocks(doc) {
        if b.kind == ElementKind::SceneHeading {
            if let Some(prev) = out.last_mut() {
                finish(prev, lines);
            }
            lines = 0;
            let (int_ext, set, time) = split_heading(&b.text);
            out.push(Scene {
                sid: b.sid.clone().unwrap_or_default(),
                number: b.number.clone().unwrap_or_default(),
                heading: b.text.clone(),
                int_ext,
                set,
                time,
                eighths: 1,
                tags: Vec::new(),
                speaking: Vec::new(),
                revised: Vec::new(),
                synopsis: String::new(),
            });
        }
        let Some(scene) = out.last_mut() else {
            continue;
        };
        if let Some(r) = &b.rev
            && !scene.revised.contains(r)
        {
            scene.revised.push(r.clone());
        }
        lines += printed_lines(&b);
        if b.kind == ElementKind::Character {
            let n = cue_name(&b.text);
            if !n.is_empty() && !scene.speaking.contains(&n) {
                scene.speaking.push(n);
            }
        }
        for span in &b.spans {
            let Some(tag) = span.tag.as_ref().filter(|t| !t.dropped()) else {
                continue;
            };
            let st = SceneTag {
                category: tag.category.clone(),
                name: tag.name.clone(),
                element: tag.element.clone(),
                status: tag.status,
                words: vec![span.text.trim().to_owned()],
            };
            let dup = scene.tags.iter_mut().find(|t| {
                t.category == st.category
                    && match (&t.element, &st.element) {
                        (Some(a), Some(b)) => a == b,
                        _ => t.name.eq_ignore_ascii_case(&st.name),
                    }
            });
            match dup {
                // An accepted mention wins over a suggested one.
                Some(existing) => {
                    let mut words = std::mem::take(&mut existing.words);
                    for w in &st.words {
                        if !w.is_empty() && !words.iter().any(|x| x.eq_ignore_ascii_case(w)) {
                            words.push(w.clone());
                        }
                    }
                    if st.status == TagStatus::Accepted && existing.status != TagStatus::Accepted {
                        *existing = st;
                    }
                    existing.words = words;
                }
                None => scene.tags.push(st),
            }
        }
    }
    if let Some(prev) = out.last_mut() {
        finish(prev, lines);
    }
    name_speakers(&mut out);
    out
}

/// How a name is matched: no capitals, no extension like "(V.O.)", no
/// "'s", single spaces. "JOHN'S (CONT'D)" and "John" both give "john".
pub fn match_key(words: &str) -> String {
    let base = cue_name(words).to_lowercase();
    let base = base
        .trim_end_matches("'s")
        .trim_end_matches("\u{2019}s")
        .trim_end_matches(['\'', '\u{2019}']);
    base.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The tag names of accepted cast, by [`match_key`] of their script words
/// and of the tag name itself, across all of `scenes`.
pub fn cast_names(scenes: &[Scene]) -> HashMap<String, String> {
    let mut names = HashMap::new();
    for t in scenes.iter().flat_map(|s| s.tags.iter()) {
        if t.category == "cast" && t.status == TagStatus::Accepted {
            for w in t.words.iter().chain(std::iter::once(&t.name)) {
                names.entry(match_key(w)).or_insert_with(|| t.name.clone());
            }
        }
    }
    names.remove("");
    names
}

/// Speakers go by their cast tag name when they have one: "JOHN" reads
/// "John Smith" once JOHN is accepted as John Smith anywhere.
fn name_speakers(scenes: &mut [Scene]) {
    let names = cast_names(scenes);
    for s in scenes.iter_mut() {
        let mut seen = std::collections::HashSet::new();
        let spoken = std::mem::take(&mut s.speaking);
        s.speaking = spoken
            .into_iter()
            .map(|n| names.get(&match_key(&n)).cloned().unwrap_or(n))
            .filter(|n| seen.insert(n.to_lowercase()))
            .collect();
    }
}

/// A fresh document with the editor's text encoding (UTF-16 offsets).
pub fn new_doc() -> Doc {
    Doc::with_options(yrs::Options {
        offset_kind: yrs::OffsetKind::Utf16,
        ..Default::default()
    })
}

#[cfg(test)]
mod search_tests {
    use super::*;

    #[test]
    fn names_match_however_the_script_writes_them() {
        for w in ["JOHN", "John's", "JOHN (V.O.)", "john  ", "JOHN\u{2019}S"] {
            assert_eq!(match_key(w), "john", "{w}");
        }
        assert_eq!(match_key("Old  Man"), "old man");
    }

    #[test]
    fn finds_lines_by_every_word() {
        let doc = new_doc();
        write(
            &doc,
            &crate::fountain::parse(
                "INT. KITCHEN - NIGHT\n\nMara waits by the sink.\n\nEXT. YARD - NIGHT\n\nRain on the old truck.\n",
            ),
        );
        let hits = search(&doc, "truck rain", 10);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].scene, 1);
        assert_eq!(hits[0].text, "Rain on the old truck.");
        assert!(search(&doc, "", 10).is_empty());
        assert_eq!(search(&doc, "MARA", 10)[0].scene, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fountain;

    fn sample() -> Doc {
        let doc = new_doc();
        write(
            &doc,
            &fountain::parse(
                "INT. KITCHEN - NIGHT #4#\n\nMARA stands at the sink. A REVOLVER rests on the counter.\n\nMARA\nHe's not coming back.\n\nEXT. STREET - CONTINUOUS\n\nThe café is closed. A dog BARKS.\n",
            ),
        );
        doc
    }

    #[test]
    fn writes_and_reads_blocks_with_numbers() {
        let doc = sample();
        let b = blocks(&doc);
        assert_eq!(b.len(), 6);
        assert_eq!(b[0].number.as_deref(), Some("4"));
        assert_eq!(b[4].number.as_deref(), Some("1"));
        assert!(b[0].sid.is_some());
        assert_eq!(b[3].text, "He's not coming back.");
        let s = scenes(&doc);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].int_ext.as_deref(), Some("INT."));
        assert_eq!(s[0].set, "KITCHEN");
        assert_eq!(s[0].time.as_deref(), Some("NIGHT"));
        assert_eq!(s[0].speaking, vec!["MARA"]);
        assert!(s[0].eighths >= 1);
    }

    #[test]
    fn tags_survive_and_utf16_offsets_line_up() {
        let doc = sample();
        // "The café is closed. A dog BARKS." — é is one UTF-16 unit.
        let text = &blocks(&doc)[5].text;
        let start = utf16_len(&text[..text.find("BARKS").unwrap()]);
        let tag = Tag {
            category: "sound_music".into(),
            name: "BARKS".into(),
            element: None,
            status: TagStatus::Suggested,
            check: None,
        };
        assert_eq!(
            place_tags(
                &doc,
                &[Placement {
                    block: 5,
                    start,
                    len: 5,
                    tag: tag.clone()
                }]
            ),
            1
        );
        let b = blocks(&doc);
        let tagged: Vec<_> = b[5].spans.iter().filter(|s| s.tag.is_some()).collect();
        assert_eq!(tagged.len(), 1);
        assert_eq!(tagged[0].text, "BARKS");
        assert_eq!(tagged[0].tag.as_ref(), Some(&tag));
        assert_eq!(scenes(&doc)[1].tags[0].name, "BARKS");
        // Out of range placements are ignored.
        assert_eq!(
            place_tags(
                &doc,
                &[Placement {
                    block: 5,
                    start: 999,
                    len: 3,
                    tag
                }]
            ),
            0
        );
    }

    #[test]
    fn heading_parts() {
        assert_eq!(
            split_heading("INT./EXT. CAR - MOVING - DAY"),
            (
                Some("INT./EXT.".into()),
                "CAR - MOVING".into(),
                Some("DAY".into())
            )
        );
        assert_eq!(split_heading("FLASHBACK"), (None, "FLASHBACK".into(), None));
        assert_eq!(
            split_heading("ext. roof - dawn"),
            (Some("ext.".into()), "roof".into(), Some("dawn".into()))
        );
        assert_eq!(cue_name("HALE (O.S.)"), "HALE");
    }
}
