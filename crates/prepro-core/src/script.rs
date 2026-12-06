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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tag {
    pub category: String,
    /// The element's name as tagged, such as "REVOLVER".
    pub name: String,
    /// Catalog element id once linked (always set when accepted).
    pub element: Option<String>,
    pub status: TagStatus,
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
        Any::Map(Arc::new(m))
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
    pub name: String,
    pub element: Option<String>,
    pub status: TagStatus,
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
            let Some(tag) = &span.tag else { continue };
            let st = SceneTag {
                category: tag.category.clone(),
                name: tag.name.clone(),
                element: tag.element.clone(),
                status: tag.status,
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
                Some(existing) if st.status == TagStatus::Accepted => *existing = st,
                Some(_) => {}
                None => scene.tags.push(st),
            }
        }
    }
    if let Some(prev) = out.last_mut() {
        finish(prev, lines);
    }
    out
}

/// A fresh document with the editor's text encoding (UTF-16 offsets).
pub fn new_doc() -> Doc {
    Doc::with_options(yrs::Options {
        offset_kind: yrs::OffsetKind::Utf16,
        ..Default::default()
    })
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
