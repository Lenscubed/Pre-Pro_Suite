//! Rule-based breakdown suggestions: the first, cheapest layer of the tagger.
//!
//! It only labels words the writer already wrote, and everything it finds is
//! a suggestion a person accepts or rejects. The trained tagging model comes
//! later as a second layer behind the same interface.
//!
//! Rules, in order:
//! 1. Character cues are cast.
//! 2. Names already accepted in the catalog are matched wherever they recur.
//! 3. Runs of ALL-CAPS words in action lines (the common first-appearance
//!    convention) are candidates: cast if they name a speaking character,
//!    sound if they read like a sound, otherwise props for a person to confirm.

use std::collections::HashSet;

use crate::catalog::Element;
use crate::fountain::ElementKind;
use crate::lexicon;
use crate::script::{Block, Placement, Tag, TagStatus, cue_name, rejected_names, utf16_len};

/// Words that are screenplay shorthand, not things to break down.
const NOT_ELEMENTS: &[&str] = &[
    "INT",
    "EXT",
    "EST",
    "I/E",
    "CONT'D",
    "CONT’D",
    "CONTINUED",
    "CONTINUOUS",
    "V.O",
    "O.S",
    "O.C",
    "POV",
    "LATER",
    "DAY",
    "NIGHT",
    "MORNING",
    "EVENING",
    "DUSK",
    "DAWN",
    "CUT",
    "FADE",
    "IN",
    "OUT",
    "TO",
    "THE",
    "END",
    "SUPER",
    "TITLE",
    "CLOSE",
    "ON",
    "ANGLE",
    "INSERT",
    "BACK",
    "FLASHBACK",
    "MONTAGE",
    "SERIES",
    "OF",
    "SHOTS",
    "MOMENTS",
    "INTERCUT",
    "WIDE",
    "OK",
    "TV",
    "A",
    "I",
];

/// Common sound words, so "a dog BARKS" suggests a sound effect, not a prop.
const SOUNDS: &[&str] = &[
    "BANG",
    "BANGS",
    "BOOM",
    "BOOMS",
    "CRASH",
    "CRASHES",
    "THUD",
    "THUDS",
    "KNOCK",
    "KNOCKS",
    "KNOCKING",
    "RING",
    "RINGS",
    "RINGING",
    "BEEP",
    "BEEPS",
    "BUZZ",
    "BUZZES",
    "CLICK",
    "CLICKS",
    "SLAM",
    "SLAMS",
    "BARK",
    "BARKS",
    "BARKING",
    "SCREAM",
    "SCREAMS",
    "SHATTER",
    "SHATTERS",
    "SIREN",
    "SIRENS",
    "THUNDER",
    "HONK",
    "HONKS",
    "CREAK",
    "CREAKS",
    "GUNSHOT",
    "GUNSHOTS",
    "EXPLOSION",
    "WHISTLE",
    "WHISTLES",
    "CHIME",
    "CHIMES",
    "RUMBLE",
    "RUMBLES",
    "MUSIC",
    "SCREECH",
    "SCREECHES",
    "SNAP",
    "SNAPS",
    "THUMP",
    "THUMPS",
    "WHOOSH",
    "SPLASH",
];

/// Suggests tags for untagged text in `blocks`.
///
/// `catalog` is matched by name; `rejected` holds `category|name` pairs a
/// person turned down, which are never suggested again.
pub fn suggest(
    blocks: &[Block],
    catalog: &[Element],
    rejected: &HashSet<String>,
) -> Vec<Placement> {
    let cast: HashSet<String> = blocks
        .iter()
        .filter(|b| b.kind == ElementKind::Character)
        .map(|b| cue_name(&b.text).to_uppercase())
        .filter(|n| !n.is_empty())
        .collect();

    let rejected = rejected_names(rejected);
    let mut out = Vec::new();
    for (i, b) in blocks.iter().enumerate() {
        let taken: Vec<(u32, u32)> = b
            .spans
            .iter()
            .filter(|s| s.tag.is_some())
            .map(|s| (s.start, s.start + utf16_len(&s.text)))
            .collect();
        let mut mine: Vec<(u32, u32)> = Vec::new();
        let mut push = |start: u32,
                        len: u32,
                        category: &str,
                        name: &str,
                        element: Option<String>,
                        out: &mut Vec<Placement>| {
            let end = start + len;
            let overlaps = |r: &(u32, u32)| start < r.1 && r.0 < end;
            if len == 0 || taken.iter().any(overlaps) || mine.iter().any(overlaps) {
                return;
            }
            if rejected.contains(&name.trim().to_lowercase()) {
                return;
            }
            mine.push((start, end));
            out.push(Placement {
                block: i,
                start,
                len,
                tag: Tag {
                    category: category.to_owned(),
                    name: name.to_owned(),
                    element,
                    status: TagStatus::Suggested,
                    check: None,
                },
            });
        };

        match b.kind {
            ElementKind::Character => {
                let name = cue_name(&b.text);
                if let Some(at) = b.text.find(&name).filter(|_| !name.is_empty()) {
                    let start = utf16_len(&b.text[..at]);
                    let element = catalog_match(catalog, "cast", &name);
                    push(start, utf16_len(&name), "cast", &name, element, &mut out);
                }
            }
            ElementKind::Action => {
                // Catalog names first: they carry a known category and element.
                for e in catalog.iter().filter(|e| e.name.chars().count() >= 3) {
                    for at in find_words(&b.text, &e.name) {
                        // "Computer" isn't in "the computer chair".
                        if lexicon::compound_end(&b.text, at, at + e.name.len()).is_some() {
                            continue;
                        }
                        let start = utf16_len(&b.text[..at]);
                        let matched = &b.text[at..at + e.name.len()];
                        push(
                            start,
                            utf16_len(matched),
                            &e.category,
                            &e.name,
                            Some(e.id.to_string()),
                            &mut out,
                        );
                    }
                }
                // A whole line in capitals is a shot ("CLOSE ON THE DOOR"),
                // not a list of elements.
                let runs = if is_shot(&b.text) {
                    Vec::new()
                } else {
                    caps_runs(&b.text)
                };
                for (at, run) in runs {
                    let start = utf16_len(&b.text[..at]);
                    let first = strip_possessive(run.split(' ').next().unwrap_or(&run));
                    let category = if cast.contains(&run) || cast.contains(first) {
                        "cast"
                    } else if run.split(' ').all(|w| SOUNDS.contains(&w)) {
                        "sound_music"
                    } else {
                        "props"
                    };
                    let name = if category == "cast" && cast.contains(first) && !cast.contains(&run)
                    {
                        first
                    } else {
                        &run
                    };
                    let len = if name == run {
                        utf16_len(&run)
                    } else {
                        utf16_len(first)
                    };
                    let element = catalog_match(catalog, category, name);
                    push(start, len, category, name, element, &mut out);
                }
                // Lowercase mentions from the word list: "the old revolver".
                for m in lexicon::mentions(&b.text) {
                    let start = utf16_len(&b.text[..m.start]);
                    let len = utf16_len(&m.name);
                    let element = catalog_match(catalog, m.category, &m.name);
                    push(start, len, m.category, &m.name, element, &mut out);
                }
            }
            _ => {}
        }
    }
    out
}

/// "MARA'S" gives "MARA".
fn strip_possessive(w: &str) -> &str {
    w.strip_suffix("'S")
        .or_else(|| w.strip_suffix("’S"))
        .or_else(|| w.strip_suffix('\''))
        .unwrap_or(w)
}

pub(crate) fn catalog_match(catalog: &[Element], category: &str, name: &str) -> Option<String> {
    catalog
        .iter()
        .find(|e| e.category == category && e.name.eq_ignore_ascii_case(name))
        .map(|e| e.id.to_string())
}

/// Byte offsets where `needle` appears in `hay` as whole words, ignoring case.
fn find_words(hay: &str, needle: &str) -> Vec<usize> {
    let h = hay.to_lowercase();
    let n = needle.to_lowercase();
    if h.len() != hay.len() || n.is_empty() {
        // Lowercasing changed byte lengths (rare scripts); fall back to exact matches.
        return hay
            .match_indices(needle)
            .map(|(i, _)| i)
            .filter(|&i| bounded(hay, i, needle.len()))
            .collect();
    }
    h.match_indices(&n)
        .map(|(i, _)| i)
        .filter(|&i| bounded(hay, i, n.len()))
        .collect()
}

fn bounded(s: &str, at: usize, len: usize) -> bool {
    let before = s[..at].chars().next_back();
    let after = s[at + len..].chars().next();
    !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
}

fn is_caps_word(w: &str) -> bool {
    let core = w
        .trim_end_matches(['\'', '’', 's'])
        .trim_end_matches(['\'', '’']);
    let letters = core.chars().filter(|c| c.is_alphabetic()).count();
    letters >= 2
        && !core.chars().any(char::is_lowercase)
        && !NOT_ELEMENTS.contains(&core.trim_end_matches('.'))
}

/// A one-line action paragraph written entirely in capitals: a shot.
fn is_shot(text: &str) -> bool {
    !text.contains('\n')
        && text.chars().any(char::is_alphabetic)
        && !text.chars().any(char::is_lowercase)
}

/// Runs of consecutive ALL-CAPS words: (byte offset, text).
fn caps_runs(text: &str) -> Vec<(usize, String)> {
    let mut runs: Vec<(usize, String)> = Vec::new();
    let mut current: Option<(usize, usize)> = None; // (start, end) bytes
    let mut i = 0;
    let bytes_len = text.len();
    while i < bytes_len {
        // Find the next word.
        let rest = &text[i..];
        let skip = rest
            .find(|c: char| c.is_alphanumeric())
            .unwrap_or(rest.len());
        let gap = &rest[..skip];
        let start = i + skip;
        if start >= bytes_len {
            break;
        }
        let wlen = text[start..]
            .find(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’' || c == '-'))
            .unwrap_or(bytes_len - start);
        let word = text[start..start + wlen].trim_end_matches(['-', '\'', '’']);
        let end = start + word.len().max(1);
        if is_caps_word(word) {
            match current {
                // Join words separated by a single space only.
                Some((s, _)) if gap == " " => current = Some((s, end)),
                _ => {
                    if let Some((s, e)) = current.take() {
                        runs.push((s, text[s..e].to_owned()));
                    }
                    current = Some((start, end));
                }
            }
        } else if let Some((s, e)) = current.take() {
            runs.push((s, text[s..e].to_owned()));
        }
        i = start + wlen.max(1);
    }
    if let Some((s, e)) = current {
        runs.push((s, text[s..e].to_owned()));
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fountain;
    use crate::script::{blocks, new_doc, place_tags, rejected_key, write};
    use uuid::Uuid;

    fn doc(src: &str) -> yrs::Doc {
        let d = new_doc();
        write(&d, &fountain::parse(src));
        d
    }

    fn names(p: &[Placement]) -> Vec<(String, String)> {
        p.iter()
            .map(|p| (p.tag.category.clone(), p.tag.name.clone()))
            .collect()
    }

    const SRC: &str = "INT. KITCHEN - NIGHT\n\nMARA'S hands shake. She lifts the OLD REVOLVER. A dog BARKS outside.\n\nMARA (V.O.)\nNot tonight.\n";

    #[test]
    fn finds_cast_props_and_sounds() {
        let d = doc(SRC);
        let p = suggest(&blocks(&d), &[], &HashSet::new());
        assert_eq!(
            names(&p),
            vec![
                ("cast".into(), "MARA".into()),
                ("props".into(), "OLD REVOLVER".into()),
                ("sound_music".into(), "BARKS".into()),
                // Lowercase, from the word list.
                ("vehicles_animals".into(), "dog".into()),
                ("cast".into(), "MARA".into()),
            ]
        );
        // Offsets point at the right words.
        let b = &blocks(&d)[1];
        let units: Vec<u16> = b.text.encode_utf16().collect();
        let word = |p: &Placement| {
            String::from_utf16(&units[p.start as usize..(p.start + p.len) as usize]).unwrap()
        };
        assert_eq!(word(&p[0]), "MARA");
        assert_eq!(word(&p[1]), "OLD REVOLVER");
    }

    #[test]
    fn respects_rejections_existing_tags_and_catalog() {
        let d = doc(SRC);
        let rejected: HashSet<String> = [rejected_key("sound_music", "barks")].into();
        let lantern = Element {
            id: Uuid::new_v4(),
            category: "props".into(),
            name: "hands".into(),
            notes: String::new(),
            from_script: false,
            in_post: false,
        };
        let p = suggest(&blocks(&d), std::slice::from_ref(&lantern), &rejected);
        assert!(!names(&p).contains(&("sound_music".into(), "BARKS".into())));
        // Turned down once means turned down, whatever category offered it.
        let as_prop: HashSet<String> = [rejected_key("props", "barks")].into();
        let again = suggest(&blocks(&d), &[], &as_prop);
        assert!(
            !again
                .iter()
                .any(|p| p.tag.name.eq_ignore_ascii_case("barks"))
        );
        let hands = p.iter().find(|p| p.tag.name == "hands").unwrap();
        assert_eq!(hands.tag.element, Some(lantern.id.to_string()));

        // Once placed, running again suggests nothing new.
        place_tags(&d, &p);
        assert!(suggest(&blocks(&d), &[lantern], &rejected).is_empty());
    }

    #[test]
    fn caps_runs_ignore_shorthand() {
        let runs: Vec<String> = caps_runs("CLOSE ON the SHINY KEY. Then BANG! Then I run. TV off.")
            .into_iter()
            .map(|r| r.1)
            .collect();
        assert_eq!(runs, vec!["SHINY KEY", "BANG"]);
    }

    #[test]
    fn shots_are_not_elements() {
        assert!(is_shot("CLOSE ON THE DOOR"));
        assert!(is_shot("ANGLE ON MARA'S HANDS"));
        assert!(!is_shot("Mara grabs the REVOLVER."));
        assert!(!is_shot("BANG!\nShe ducks."));
    }
}
