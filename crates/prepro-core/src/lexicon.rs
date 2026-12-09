//! A word list of common things a department supplies ("revolver" → props,
//! "raincoat" → wardrobe), derived from WordNet 3.0 by
//! `scripts/build-lexicon.py`. It lets suggestions find lowercase mentions.
//! It only labels words the writer wrote.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

static LEXICON: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    include_str!("lexicon.tsv")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('\t'))
        .collect()
});

/// Nouns whose usual meanings aren't things a crew supplies ("formation",
/// "moment"), from `scripts/build-abstract-nouns.py`. Phrases ending in one
/// aren't sent to the tagging model.
static ABSTRACT: LazyLock<HashSet<&'static str>> =
    LazyLock::new(|| include_str!("abstract_nouns.txt").lines().collect());

/// Nouns ending in -ly, which otherwise read as adverbs ("suddenly").
const LY_NOUNS: &[&str] = &[
    "ally",
    "anomaly",
    "assembly",
    "belly",
    "bully",
    "butterfly",
    "dragonfly",
    "family",
    "firefly",
    "fly",
    "folly",
    "gully",
    "holly",
    "homily",
    "jelly",
    "lily",
    "melancholy",
    "monopoly",
    "rally",
    "reply",
    "supply",
];

/// Whether a phrase's last word names something a crew could supply.
fn concrete_head(word: &str) -> bool {
    let lower = word.to_lowercase();
    let w = lower
        .trim_end_matches("'s")
        .trim_end_matches("’s")
        .trim_end_matches(['\'', '’']);
    let forms: Vec<String> = [
        Some(w.to_owned()),
        w.strip_suffix("ies").map(|s| format!("{s}y")),
        w.strip_suffix("es").map(str::to_owned),
        w.strip_suffix('s').map(str::to_owned),
    ]
    .into_iter()
    .flatten()
    .collect();
    forms.iter().any(|f| LEXICON.contains_key(f.as_str()))
        || !forms.iter().any(|f| ABSTRACT.contains(f.as_str()))
}

/// An adverb like "suddenly" that ends a phrase it doesn't belong to.
fn adverb(word: &str) -> bool {
    let w = word.to_lowercase();
    w.len() > 4
        && w.ends_with("ly")
        && !LY_NOUNS.contains(&w.as_str())
        && !LEXICON.contains_key(w.as_str())
}

/// Words that introduce a noun phrase: "the", "her", "two" and so on.
const DETERMINERS: &[&str] = &[
    "a", "an", "the", "his", "her", "their", "my", "your", "its", "our", "this", "that", "these",
    "those", "some", "another", "two", "three", "four", "five", "six", "several", "every", "each",
];

/// Words that end a noun phrase before its head: "a stack of letters" is not
/// one thing, and "a man in a suit" is two.
const BREAKS: &[&str] = &[
    "of", "with", "and", "or", "but", "in", "on", "at", "to", "into", "onto", "from", "by", "for",
    "as", "is", "are", "was", "were", "that", "which", "who", "than", "then",
];

/// Words that often follow a thing without being part of its name: verbs
/// in the past tense, helpers, and words like "away" or "steady". Used to
/// tell "the computer chair" (one thing) from "the gun went off".
const NOT_COMPOUND: &[&str] = &[
    // Helpers and common irregular past tenses.
    "is",
    "was",
    "are",
    "were",
    "be",
    "been",
    "has",
    "had",
    "have",
    "does",
    "did",
    "do",
    "can",
    "could",
    "will",
    "would",
    "shall",
    "should",
    "may",
    "might",
    "must",
    "went",
    "came",
    "fell",
    "sat",
    "stood",
    "lay",
    "ran",
    "broke",
    "flew",
    "hit",
    "shot",
    "rang",
    "sang",
    "hung",
    "held",
    "took",
    "gave",
    "got",
    "made",
    "left",
    "felt",
    "saw",
    "spun",
    "slid",
    "struck",
    "burst",
    "blew",
    "drew",
    "grew",
    "threw",
    "shook",
    "woke",
    "rose",
    "swung",
    "stuck",
    "cut",
    "let",
    "put",
    "set",
    "sank",
    "drank",
    "beat",
    "bit",
    "lit",
    "led",
    "spat",
    "split",
    "spread",
    "sprang",
    "stung",
    "swept",
    "tore",
    "wore",
    "won",
    "wound",
    "wrote",
    "dug",
    "caught",
    "bought",
    "brought",
    "fought",
    "crept",
    "kept",
    "slept",
    "wept",
    "leapt",
    "sent",
    "spent",
    "bent",
    "built",
    "hid",
    "fed",
    "fled",
    "sped",
    "bled",
    "met",
    "quit",
    "fit",
    "sprung",
    "begun",
    "began",
    "done",
    "gone",
    "seen",
    "taken",
    "fallen",
    // Words that describe where or how, after the thing.
    "away",
    "back",
    "down",
    "up",
    "off",
    "out",
    "over",
    "around",
    "behind",
    "ahead",
    "together",
    "apart",
    "inside",
    "outside",
    "upstairs",
    "downstairs",
    "too",
    "again",
    "here",
    "there",
    "now",
    "still",
    "just",
    "only",
    "also",
    "even",
    "soon",
    "alone",
    "steady",
    "tight",
    "high",
    "low",
    "close",
    "open",
    "shut",
    "aside",
    "ready",
    "loose",
    "free",
    "full",
    "empty",
    "first",
    "last",
    "next",
    "already",
    "almost",
    "nearby",
    "below",
    "above",
    "across",
    "along",
    "against",
    "beside",
    "between",
    "toward",
    "towards",
    "under",
    "underneath",
    "upon",
    "within",
    "without",
    "while",
    "when",
    "where",
    "if",
    "so",
    "yet",
    "not",
    "no",
    "very",
    "right",
    "left",
    "forward",
];

/// Where a noun phrase really ends, when the word right after `end` makes
/// it a longer name: "computer" in "a computer chair" is part of "computer
/// chair", not a computer. Returns the byte offset after that word.
/// A plural ("dogs bark") or a word that reads as a verb, adverb, or
/// helper ("the gun fires", "the gun went off") ends the phrase where it is.
pub fn compound_end(text: &str, start: usize, end: usize) -> Option<usize> {
    let head = text[start..end]
        .rsplit(' ')
        .next()
        .unwrap_or("")
        .to_lowercase();
    if head.ends_with('s') && !head.ends_with("ss") {
        return None;
    }
    let rest = text[end..].strip_prefix(' ')?;
    let len = rest
        .find(|c: char| !(c.is_alphabetic() || c == '-'))
        .unwrap_or(rest.len());
    let word = &rest[..len];
    // "chair." and "chair," end a sentence or a list there; so does "chair"
    // followed by more text: only the word itself matters.
    let w = word.to_lowercase();
    let plain = w.len() >= 3 && w == word && w.chars().all(|c| c.is_ascii_lowercase());
    if !plain
        || NOT_COMPOUND.contains(&w.as_str())
        || BREAKS.contains(&w.as_str())
        || DETERMINERS.contains(&w.as_str())
        || adverb(&w)
        || (w.ends_with('s') && !w.ends_with("ss"))
        || w.ends_with("ed")
        || w.ends_with("ing")
        || ABSTRACT.contains(w.as_str())
        // An apostrophe right after ("the car's") makes it a possessive, not a name.
        || rest[len..].starts_with(['\'', '’'])
    {
        return None;
    }
    Some(end + 1 + len)
}

/// Most words a modifier may span before the thing itself: "a battered old leather suitcase".
const MAX_MODIFIERS: usize = 3;

/// A noun phrase whose head is in the word list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mention {
    /// Byte offset and length in the text, from the first word after the determiner.
    pub start: usize,
    pub len: usize,
    /// The phrase as written ("old revolver").
    pub name: String,
    pub category: &'static str,
}

/// The category of a word or phrase, trying simple plural forms too.
pub fn lookup(phrase: &str) -> Option<&'static str> {
    let p = phrase.to_lowercase();
    if let Some(c) = LEXICON.get(p.as_str()) {
        return Some(c);
    }
    let singular = [
        p.strip_suffix("ies").map(|s| format!("{s}y")),
        p.strip_suffix("ves").map(|s| format!("{s}f")),
        p.strip_suffix("ves").map(|s| format!("{s}fe")),
        p.strip_suffix("es").map(str::to_owned),
        p.strip_suffix('s').map(str::to_owned),
    ];
    singular
        .into_iter()
        .flatten()
        .find_map(|s| LEXICON.get(s.as_str()).copied())
}

/// Words with their byte offsets. Apostrophes and hyphens stay inside words.
fn words(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in text.char_indices() {
        let part = c.is_alphanumeric() || c == '\'' || c == '’' || c == '-';
        match (part, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push((s, &text[s..i]));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push((s, &text[s..]));
    }
    out
}

fn is_determiner(w: &str) -> bool {
    let lower = w.to_lowercase();
    DETERMINERS.contains(&lower.as_str())
        // "Mara's" works like "her".
        || lower.ends_with("'s") || lower.ends_with("’s")
}

/// Finds lowercase noun phrases like "the old revolver" in action text.
/// Words in capitals are left to the ALL-CAPS rule.
pub fn mentions(text: &str) -> Vec<Mention> {
    let ws = words(text);
    let mut out = Vec::new();
    let mut i = 0;
    while i < ws.len() {
        if !is_determiner(ws[i].1) {
            i += 1;
            continue;
        }
        let first = i + 1;
        let mut found: Option<(usize, usize, &'static str)> = None; // (first, last, category)
        'heads: for head in first..(first + MAX_MODIFIERS + 1).min(ws.len()) {
            // A phrase stops at punctuation other than spaces.
            let gap = &text[ws[head - 1].0 + ws[head - 1].1.len()..ws[head].0];
            if head > first && gap.trim() != "" {
                break;
            }
            let w = ws[head].1;
            if w.chars().any(char::is_uppercase) || is_determiner(w) || BREAKS.contains(&w) {
                break;
            }
            // Longest phrase starting here, up to three words.
            for n in (1..=3).rev() {
                let last = head + n - 1;
                if last >= ws.len() {
                    continue;
                }
                let joined_gap_ok =
                    (head..last).all(|k| text[ws[k].0 + ws[k].1.len()..ws[k + 1].0] == *" ");
                if !joined_gap_ok {
                    continue;
                }
                let phrase = &text[ws[head].0..ws[last].0 + ws[last].1.len()];
                if let Some(c) = lookup(phrase) {
                    found = Some((first, last, c));
                    // "the leather jacket": keep going while the next word is
                    // itself a thing, as written. "a suit watches" stops: a
                    // plural-looking word after a singular is usually a verb.
                    let next = ws.get(last + 1).map(|w| w.1);
                    let extends = next.is_some_and(|nx| {
                        text[ws[last].0 + ws[last].1.len()..ws[last + 1].0] == *" "
                            && LEXICON.contains_key(nx)
                    });
                    if !extends {
                        break 'heads;
                    }
                    break;
                }
            }
        }
        if let Some((f, mut l, category)) = found {
            let start = ws[f].0;
            let mut end = ws[l].0 + ws[l].1.len();
            // "the computer chair": the chair, not a computer.
            if let Some(e) = compound_end(text, start, end) {
                end = e;
                l += 1;
            }
            out.push(Mention {
                start,
                len: end - start,
                name: text[start..end].to_owned(),
                category,
            });
            i = l + 1;
        } else {
            i += 1;
        }
    }
    out
}

/// A noun phrase after a determiner, whether or not the word list knows it:
/// what the optional tagging model is asked about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phrase {
    /// Byte offset and length in the text.
    pub start: usize,
    pub len: usize,
    pub name: String,
}

/// Most words kept in a phrase for the tagging model.
const MAX_PHRASE_WORDS: usize = 3;

/// Finds lowercase noun phrases like "the glock" or "a stray dog". Words in
/// capitals are left to the ALL-CAPS rule.
pub fn phrases(text: &str) -> Vec<Phrase> {
    let ws = words(text);
    let mut out = Vec::new();
    let mut i = 0;
    while i < ws.len() {
        if !is_determiner(ws[i].1) {
            i += 1;
            continue;
        }
        let singular = matches!(
            ws[i].1.to_lowercase().as_str(),
            "a" | "an" | "another" | "each" | "every"
        );
        let mut last = None;
        for k in i + 1..(i + 1 + MAX_PHRASE_WORDS).min(ws.len()) {
            let gap = &text[ws[k - 1].0 + ws[k - 1].1.len()..ws[k].0];
            if gap != " " {
                break;
            }
            let w = ws[k].1;
            let lower = w.to_lowercase();
            if w.chars().any(char::is_uppercase)
                || is_determiner(w)
                || BREAKS.contains(&lower.as_str())
                || !w.chars().any(char::is_alphabetic)
            {
                break;
            }
            // "a dog barks": after a singular, a word ending in s is a verb.
            if singular && last.is_some() && lower.ends_with('s') && !lower.ends_with("ss") {
                break;
            }
            last = Some(k);
        }
        // "the foggy veil suddenly": drop trailing adverbs.
        while let Some(l) = last.filter(|&l| l > i + 1 && adverb(ws[l].1)) {
            last = Some(l - 1);
        }
        // "their original formation" describes, it isn't a thing to supply.
        if last.is_some_and(|l| adverb(ws[l].1) || !concrete_head(ws[l].1)) {
            i = last.map_or(i + 1, |l| l + 1);
            continue;
        }
        match last {
            Some(l) => {
                let start = ws[i + 1].0;
                let end = ws[l].0 + ws[l].1.len();
                out.push(Phrase {
                    start,
                    len: end - start,
                    name: text[start..end].to_owned(),
                });
                i = l + 1;
            }
            None => i += 1,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_phrases_for_the_model() {
        let names: Vec<String> =
            phrases("A stray dog barks. She checks the glock, then her trench coat and BOB's hat.")
                .into_iter()
                .map(|p| p.name)
                .collect();
        assert_eq!(names, ["stray dog", "glock", "trench coat", "hat"]);
    }

    #[test]
    fn skips_descriptive_phrases() {
        let names: Vec<String> = phrases(
            "The ships' flight maneuvers appear to relax and regain their original formation. \
             The foggy veil suddenly evaporates. A dense cloud of fog. A family waits.",
        )
        .into_iter()
        .map(|p| p.name)
        .collect();
        assert_eq!(names, ["foggy veil", "dense cloud", "family"]);
    }

    fn found(text: &str) -> Vec<(String, &'static str)> {
        mentions(text)
            .into_iter()
            .map(|m| (m.name, m.category))
            .collect()
    }

    #[test]
    fn looks_up_words_and_plurals() {
        assert_eq!(lookup("revolver"), Some("props"));
        assert_eq!(lookup("Coat"), Some("wardrobe"));
        assert_eq!(lookup("dogs"), Some("vehicles_animals"));
        assert_eq!(lookup("knives"), Some("props"));
        assert_eq!(lookup("rain"), Some("special_effects"));
        assert_eq!(lookup("door"), None);
        assert_eq!(lookup("window"), None);
    }

    #[test]
    fn finds_noun_phrases() {
        assert_eq!(
            found("She slides the old revolver into a drawer and pulls on her red coat."),
            vec![
                ("old revolver".to_owned(), "props"),
                ("red coat".to_owned(), "wardrobe")
            ]
        );
        assert_eq!(
            found("Two dogs bark at a taxi."),
            vec![
                ("dogs".to_owned(), "vehicles_animals"),
                ("taxi".to_owned(), "vehicles_animals")
            ]
        );
        assert_eq!(
            found("Mara's battered suitcase."),
            vec![("battered suitcase".to_owned(), "props")]
        );
    }

    #[test]
    fn keeps_compound_names_whole() {
        assert_eq!(
            found("He spins in the computer chair."),
            vec![("computer chair".to_owned(), "props")]
        );
        assert_eq!(found("The gun fires."), vec![("gun".to_owned(), "props")]);
        assert_eq!(
            found("The gun went off."),
            vec![("gun".to_owned(), "props")]
        );
        assert_eq!(
            found("She holds the gun steady."),
            vec![("gun".to_owned(), "props")]
        );
    }

    #[test]
    fn leaves_verbs_caps_and_sets_alone() {
        // "watches" here is a verb: no determiner before it.
        assert!(found("Hale watches the door.").is_empty());
        // Capitals are the ALL-CAPS rule's job.
        assert!(found("She grabs the REVOLVER.").is_empty());
        // Punctuation ends a phrase.
        assert!(found("the end. Revolver").is_empty());
        // So do prepositions, and a verb after the thing.
        assert_eq!(found("a stack of letters"), vec![]);
        assert_eq!(
            found("A man in a suit watches them."),
            vec![("suit".to_owned(), "wardrobe")]
        );
        assert_eq!(
            found("the leather jacket"),
            vec![("leather jacket".to_owned(), "wardrobe")]
        );
    }
}
