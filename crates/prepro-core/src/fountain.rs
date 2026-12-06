//! A Fountain screenplay parser (https://fountain.io/syntax).
//!
//! Turns plain-text Fountain into screenplay elements. It reads the writer's
//! text and classifies it; it never adds or rewrites any of it.

use serde::{Deserialize, Serialize};

/// The kind of a screenplay paragraph. Names match the editor's node types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ElementKind {
    SceneHeading,
    Action,
    Character,
    Parenthetical,
    Dialogue,
    Transition,
    Centered,
}

impl ElementKind {
    pub const ALL: [ElementKind; 7] = [
        Self::SceneHeading,
        Self::Action,
        Self::Character,
        Self::Parenthetical,
        Self::Dialogue,
        Self::Transition,
        Self::Centered,
    ];

    /// The node name used in the Yjs document and the editor schema.
    pub fn tag(self) -> &'static str {
        match self {
            Self::SceneHeading => "scene_heading",
            Self::Action => "action",
            Self::Character => "character",
            Self::Parenthetical => "parenthetical",
            Self::Dialogue => "dialogue",
            Self::Transition => "transition",
            Self::Centered => "centered",
        }
    }

    pub fn from_tag(tag: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.tag() == tag)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptElement {
    pub kind: ElementKind,
    pub text: String,
    /// A scene number the writer fixed in the file (`#12A#`), if any.
    pub scene_number: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedScript {
    /// Title page fields in file order, such as ("Title", "The Long Night").
    pub title_page: Vec<(String, String)>,
    pub elements: Vec<ScriptElement>,
    /// Breakdown tags people made in another app (Final Draft's tagger).
    #[serde(default)]
    pub tags: Vec<ImportedTag>,
}

/// A tag from another app: which element, where in its text (UTF-16 units),
/// and the other app's category name and element label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedTag {
    pub element: usize,
    pub start: u32,
    pub len: u32,
    pub category: String,
    pub label: String,
}

impl ParsedScript {
    pub fn title(&self) -> Option<&str> {
        self.title_page
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("title"))
            .map(|(_, v)| v.as_str())
            .filter(|v| !v.is_empty())
    }
}

const HEADING_PREFIXES: [&str; 8] = [
    "INT./EXT", "INT/EXT", "EXT./INT", "EXT/INT", "I/E", "INT", "EXT", "EST",
];

pub fn parse(source: &str) -> ParsedScript {
    let cleaned = strip_comments(&source.replace("\r\n", "\n").replace('\r', "\n"));
    let mut lines: Vec<&str> = cleaned.split('\n').collect();

    let mut script = ParsedScript::default();
    let body_start = parse_title_page(&lines, &mut script.title_page);
    lines.drain(..body_start);

    let blank = |i: usize, lines: &[&str]| lines.get(i).is_none_or(|l| l.trim().is_empty());
    let mut i = 0;
    while i < lines.len() {
        let raw = lines[i];
        let line = raw.trim();
        let prev_blank = i == 0 || blank(i - 1, &lines);
        let next_blank = blank(i + 1, &lines);

        // Two spaces alone is a deliberate empty line inside dialogue/action; skip plain blanks.
        if line.is_empty() || is_ignored(line) {
            i += 1;
            continue;
        }

        if let Some((text, number)) = scene_heading(line).filter(|_| prev_blank) {
            script
                .elements
                .push(element(ElementKind::SceneHeading, &text, number));
            i += 1;
            continue;
        }

        if let Some(text) = centered(line) {
            script
                .elements
                .push(element(ElementKind::Centered, text, None));
            i += 1;
            continue;
        }

        if let Some(text) =
            transition(line).filter(|_| prev_blank && (next_blank || line.starts_with('>')))
        {
            script
                .elements
                .push(element(ElementKind::Transition, text, None));
            i += 1;
            continue;
        }

        if let Some(name) = character(line).filter(|_| prev_blank && !next_blank) {
            script
                .elements
                .push(element(ElementKind::Character, name, None));
            i += 1;
            // Dialogue block: everything up to the next blank line.
            while i < lines.len() && !blank(i, &lines) {
                let l = lines[i].trim();
                if is_ignored(l) {
                    i += 1;
                    continue;
                }
                let kind = if l.starts_with('(') && l.ends_with(')') {
                    ElementKind::Parenthetical
                } else {
                    ElementKind::Dialogue
                };
                match script.elements.last_mut() {
                    // Consecutive dialogue lines are one paragraph.
                    Some(last)
                        if kind == ElementKind::Dialogue && last.kind == ElementKind::Dialogue =>
                    {
                        last.text.push('\n');
                        last.text.push_str(&clean_emphasis(l));
                    }
                    _ => script.elements.push(element(kind, l, None)),
                }
                i += 1;
            }
            continue;
        }

        // Action: consecutive lines form one paragraph, keeping line breaks.
        let mut text = clean_emphasis(raw.trim_end().strip_prefix('!').unwrap_or(raw.trim_end()));
        text = text
            .strip_prefix('~')
            .unwrap_or(&text)
            .trim_start()
            .to_owned();
        i += 1;
        while i < lines.len() && !blank(i, &lines) {
            let l = lines[i].trim_end();
            if scene_heading(l.trim()).is_some() || is_ignored(l.trim()) {
                break;
            }
            text.push('\n');
            text.push_str(&clean_emphasis(l.strip_prefix('!').unwrap_or(l)));
            i += 1;
        }
        script
            .elements
            .push(element(ElementKind::Action, text.trim_end(), None));
    }
    script
}

fn element(kind: ElementKind, text: &str, scene_number: Option<String>) -> ScriptElement {
    ScriptElement {
        kind,
        text: clean_emphasis(text.trim()),
        scene_number,
    }
}

/// Removes /* boneyard */ and [[notes]], which are for the writer, not the page.
fn strip_comments(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    loop {
        let b = rest.find("/*");
        let n = rest.find("[[");
        let (start, close) = match (b, n) {
            (Some(b), Some(n)) if n < b => (n, "]]"),
            (Some(b), _) => (b, "*/"),
            (None, Some(n)) => (n, "]]"),
            (None, None) => {
                out.push_str(rest);
                return out;
            }
        };
        out.push_str(&rest[..start]);
        match rest[start + 2..].find(close) {
            Some(end) => rest = &rest[start + 2 + end + 2..],
            None => return out,
        }
    }
}

fn parse_title_page(lines: &[&str], into: &mut Vec<(String, String)>) -> usize {
    let first = lines.iter().position(|l| !l.trim().is_empty()).unwrap_or(0);
    let is_key = |l: &str| {
        let t = l.trim_start();
        l == t
            && t.split_once(':').is_some_and(|(k, _)| {
                !k.is_empty() && k.chars().all(|c| c.is_alphanumeric() || c == ' ')
            })
    };
    if !lines.get(first).is_some_and(|l| is_key(l)) {
        return 0;
    }
    let mut i = first;
    while i < lines.len() && !lines[i].trim().is_empty() {
        let l = lines[i];
        if is_key(l) {
            let (k, v) = l.split_once(':').unwrap();
            into.push((k.trim().to_owned(), clean_emphasis(v.trim())));
        } else if let Some((_, v)) = into.last_mut() {
            // Indented continuation lines.
            if !v.is_empty() {
                v.push('\n');
            }
            v.push_str(&clean_emphasis(l.trim()));
        }
        i += 1;
    }
    i
}

fn is_ignored(line: &str) -> bool {
    // Sections (#), synopses (=) and page breaks (===) don't print.
    line.starts_with('#') || line.starts_with('=')
}

fn scene_heading(line: &str) -> Option<(String, Option<String>)> {
    let (body, number) = split_scene_number(line);
    if let Some(forced) = body.strip_prefix('.') {
        if !forced.starts_with('.') && !forced.trim().is_empty() {
            return Some((forced.trim().to_owned(), number));
        }
        return None;
    }
    let upper = body.to_uppercase();
    let ok = HEADING_PREFIXES.iter().any(|p| {
        upper
            .strip_prefix(p)
            .is_some_and(|rest| rest.starts_with('.') || rest.starts_with(' '))
    });
    ok.then(|| (body.trim().to_owned(), number))
}

fn split_scene_number(line: &str) -> (&str, Option<String>) {
    let t = line.trim_end();
    if let Some(stripped) = t.strip_suffix('#')
        && let Some(start) = stripped.rfind('#')
    {
        let n = &stripped[start + 1..];
        if !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || "-.".contains(c)) {
            return (stripped[..start].trim_end(), Some(n.to_owned()));
        }
    }
    (t, None)
}

fn centered(line: &str) -> Option<&str> {
    line.strip_prefix('>')?.strip_suffix('<').map(str::trim)
}

fn transition(line: &str) -> Option<&str> {
    if let Some(forced) = line.strip_prefix('>') {
        return Some(forced.trim());
    }
    (is_upper(line) && line.ends_with("TO:")).then_some(line)
}

fn character(line: &str) -> Option<&str> {
    if let Some(forced) = line.strip_prefix('@') {
        return Some(forced.trim().trim_end_matches('^').trim_end());
    }
    let name = line.trim_end_matches('^').trim_end();
    // The name part (before any extension like (V.O.)) must be all caps.
    let core = name.split('(').next().unwrap_or("").trim();
    // Nothing may follow an extension: "MARA (40s) stands" is action.
    let tail_ok = !name.contains('(') || name.ends_with(')');
    (tail_ok
        && !core.is_empty()
        && is_upper(core)
        && core.chars().any(|c| c.is_alphabetic())
        && !name.ends_with(':'))
    .then_some(name)
}

fn is_upper(s: &str) -> bool {
    s.chars().any(|c| c.is_alphabetic()) && !s.chars().any(|c| c.is_lowercase())
}

/// Drops Fountain emphasis markers (*italic*, **bold**, _underline_) and escapes.
fn clean_emphasis(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            }
            '*' | '_' => {}
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ElementKind::*;

    const SAMPLE: &str = "Title: The Long Night
Credit: Written by
Author: Sam Rivera

INT. KITCHEN - NIGHT #1#

MARA (40s) stands at the sink. A REVOLVER rests on the counter.
Rain hammers the window.

MARA
(quietly)
He's not coming back.
Not tonight.

HALE (O.S.)
Mara? Open up.

/* cut this */
[[note to self]]

CUT TO:

EXT. STREET - CONTINUOUS

The CAR idles. A dog BARKS.

.FLASHBACK - MARA'S CHILDHOOD HOME

> THE END <
";

    #[test]
    fn parses_the_sample() {
        let s = parse(SAMPLE);
        assert_eq!(s.title(), Some("The Long Night"));
        let kinds: Vec<_> = s.elements.iter().map(|e| e.kind).collect();
        assert_eq!(
            kinds,
            vec![
                SceneHeading,
                Action,
                Character,
                Parenthetical,
                Dialogue,
                Character,
                Dialogue,
                Transition,
                SceneHeading,
                Action,
                SceneHeading,
                Centered
            ]
        );
        assert_eq!(s.elements[0].text, "INT. KITCHEN - NIGHT");
        assert_eq!(s.elements[0].scene_number.as_deref(), Some("1"));
        assert_eq!(
            s.elements[1].text,
            "MARA (40s) stands at the sink. A REVOLVER rests on the counter.\nRain hammers the window."
        );
        assert_eq!(s.elements[4].text, "He's not coming back.\nNot tonight.");
        assert_eq!(s.elements[5].text, "HALE (O.S.)");
        assert_eq!(s.elements[10].text, "FLASHBACK - MARA'S CHILDHOOD HOME");
        assert_eq!(s.elements[11].text, "THE END");
        assert!(
            !s.elements
                .iter()
                .any(|e| e.text.contains("cut this") || e.text.contains("note"))
        );
    }

    #[test]
    fn caps_line_without_dialogue_is_action() {
        let s = parse("INT. HALL - DAY\n\nBOOM.\n\nThe lights die.\n");
        assert_eq!(s.elements[1].kind, Action);
        assert_eq!(s.elements[1].text, "BOOM.");
    }

    #[test]
    fn heading_needs_a_separator_and_blank_line() {
        let s = parse("INTERIOR DECORATORS arrive.\n");
        assert_eq!(s.elements[0].kind, Action);
        let s = parse("int. garage - day\n");
        assert_eq!(s.elements[0].kind, SceneHeading);
    }

    #[test]
    fn forced_elements_and_emphasis() {
        let s = parse("@McCLANE\nYippee *ki* **yay**.\n\n!SILENCE.\n");
        assert_eq!(
            s.elements[0],
            ScriptElement {
                kind: Character,
                text: "McCLANE".into(),
                scene_number: None
            }
        );
        assert_eq!(s.elements[1].text, "Yippee ki yay.");
        assert_eq!(s.elements[2].kind, Action);
        assert_eq!(s.elements[2].text, "SILENCE.");
    }

    #[test]
    fn windows_line_endings_and_no_title_page() {
        let s = parse("EXT. ROOF - DAWN\r\n\r\nWind.\r\n");
        assert!(s.title_page.is_empty());
        assert_eq!(s.elements.len(), 2);
    }

    #[test]
    fn kinds_round_trip_tags() {
        for k in ElementKind::ALL {
            assert_eq!(ElementKind::from_tag(k.tag()), Some(k));
        }
    }
}
