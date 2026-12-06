//! Screenplays from page layout. PDF and Word files rarely say which line
//! is a character cue or a scene heading, so each line is read the way a
//! person reads a printed script: by how far it is indented and how it is
//! written (INT./EXT., all-caps names, parentheses, "CUT TO:").

use crate::fountain::{ElementKind, ParsedScript, ScriptElement};

/// One line (PDF) or paragraph (Word) of a script, in reading order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Line {
    pub text: String,
    /// Left edge in inches from the page edge, when the file says.
    pub indent: Option<f32>,
    /// Space or a blank line comes before it.
    pub gap: bool,
    /// First line of a new page.
    pub page_break: bool,
    /// The type the file named for it (a Word paragraph style).
    pub kind: Option<ElementKind>,
    /// A whole paragraph (Word), never a wrapped piece of one.
    pub whole: bool,
}

const HEADING_PREFIXES: [&str; 9] = [
    "INT./EXT", "INT/EXT", "EXT./INT", "EXT/INT", "I/E", "INT", "EXT", "EST", "E/I",
];

fn is_scene_number(word: &str) -> bool {
    let w = word.trim_end_matches('.');
    let digits = w.chars().take_while(char::is_ascii_digit).count();
    digits > 0
        && digits <= 4
        && w.len() - digits <= 2
        && w[digits..].chars().all(|c| c.is_ascii_uppercase())
}

/// "12 INT. KITCHEN - NIGHT 12" → ("INT. KITCHEN - NIGHT", Some("12")).
pub fn heading(text: &str) -> Option<(String, Option<String>)> {
    let mut words: Vec<&str> = text.split_whitespace().collect();
    let mut number = None;
    if words.first().is_some_and(|w| is_scene_number(w)) {
        number = Some(words.remove(0).trim_end_matches('.').to_owned());
    }
    if words.len() > 1 && words.last().is_some_and(|w| is_scene_number(w)) {
        let last = words
            .pop()
            .unwrap_or_default()
            .trim_end_matches('.')
            .to_owned();
        number.get_or_insert(last);
    }
    let body = words.join(" ");
    let ok = HEADING_PREFIXES.iter().any(|p| {
        body.strip_prefix(p).is_some_and(|rest| {
            rest.starts_with(['.', ' ', '/']) && rest.trim_matches(['.', ' ', '/']).len() > 1
        })
    });
    ok.then_some((body, number))
}

fn has_lower(s: &str) -> bool {
    s.chars().any(char::is_lowercase)
}

/// "MARA", "DR. HALE (V.O.)", "MARA (cont'd)".
fn cue_like(text: &str) -> bool {
    let name = text.split('(').next().unwrap_or("").trim();
    !name.is_empty()
        && name.chars().count() <= 32
        && name.split_whitespace().count() <= 5
        && name.chars().any(char::is_alphabetic)
        && !has_lower(name)
        && !name.ends_with([':', '!', '?', ','])
        && heading(text).is_none()
}

fn transition_like(text: &str) -> bool {
    let t = text.trim();
    !has_lower(t)
        && t.chars().any(char::is_alphabetic)
        && (t.ends_with("TO:")
            || matches!(
                t,
                "FADE IN:"
                    | "FADE OUT."
                    | "FADE OUT:"
                    | "FADE TO BLACK."
                    | "CUT TO BLACK."
                    | "THE END"
                    | "THE END."
            ))
}

/// Page furniture that isn't part of the story text.
fn noise(text: &str) -> bool {
    let t = text.trim();
    let upper = t.to_uppercase();
    t.is_empty()
        || t.trim_end_matches('.').chars().all(|c| c.is_ascii_digit())
        || matches!(
            upper.as_str(),
            "(MORE)" | "(CONTINUED)" | "CONTINUED:" | "CONTINUED" | "(CONT'D)"
        )
        || (upper.starts_with("CONTINUED:") && upper.len() < 20)
}

#[derive(Clone, Copy, PartialEq)]
enum Zone {
    Left,
    Dialogue,
    Paren,
    Cue,
    Right,
}

fn zone(rel: f32) -> Zone {
    match rel {
        r if r < 0.5 => Zone::Left,
        r if r < 1.35 => Zone::Dialogue,
        r if r < 1.9 => Zone::Paren,
        r if r < 3.3 => Zone::Cue,
        _ => Zone::Right,
    }
}

/// The action margin: where scene headings start, else the smallest indent
/// that many lines share.
fn base_indent(lines: &[Line]) -> Option<f32> {
    // A heading whose line starts with its scene number starts left of the
    // margin, so it can't show where the margin is.
    let numbered = |l: &&Line| {
        heading(&l.text).is_some()
            && l.text
                .split_whitespace()
                .next()
                .is_some_and(is_scene_number)
    };
    let lines: Vec<&Line> = lines.iter().filter(|l| !numbered(l)).collect();
    let heads: Vec<f32> = lines
        .iter()
        .filter(|l| heading(&l.text).is_some())
        .filter_map(|l| l.indent)
        .collect();
    if !heads.is_empty() {
        // The heading text starts after any scene number on the left, so the
        // most common start wins over the minimum.
        return most_common(&heads);
    }
    let all: Vec<f32> = lines.iter().filter_map(|l| l.indent).collect();
    let floor = all.len() / 20;
    let mut sorted = all.clone();
    sorted.sort_by(f32::total_cmp);
    sorted
        .into_iter()
        .find(|i| all.iter().filter(|x| (*x - i).abs() < 0.15).count() > floor)
}

fn most_common(v: &[f32]) -> Option<f32> {
    v.iter()
        .copied()
        .max_by_key(|i| v.iter().filter(|x| (*x - i).abs() < 0.15).count())
}

/// Reads laid-out lines into screenplay elements.
pub fn parse(lines: &[Line]) -> ParsedScript {
    // Carry gaps and page breaks past dropped page furniture.
    let mut kept: Vec<Line> = Vec::new();
    let (mut gap, mut page) = (false, false);
    for l in lines {
        gap |= l.gap;
        page |= l.page_break;
        if noise(&l.text) && l.kind.is_none() {
            gap |= l.text.trim().is_empty();
            continue;
        }
        let mut line = l.clone();
        line.text = line.text.split_whitespace().collect::<Vec<_>>().join(" ");
        line.gap = gap || page;
        line.page_break = page;
        kept.push(line);
        gap = false;
        page = false;
    }

    let mut script = ParsedScript::default();
    let body = title_page(&kept, &mut script);
    let lines = &kept[body..];
    let base = base_indent(lines);

    let mut kinds: Vec<(ElementKind, Option<String>, String)> = Vec::new();
    let mut in_dialogue = false;
    let mut open_paren = false;
    for (i, l) in lines.iter().enumerate() {
        let text = l.text.as_str();
        let prev = kinds.last().map(|k| k.0);
        if l.gap {
            in_dialogue = false;
        }
        if l.whole
            && prev == Some(ElementKind::Dialogue)
            && !text.starts_with('(')
            && l.kind.is_none()
        {
            in_dialogue = false;
        }
        let next = lines.get(i + 1);
        let rel = l.indent.zip(base).map(|(x, b)| x - b);
        let mut number = None;
        let kind = if let Some(k) = l.kind {
            if let (ElementKind::SceneHeading, Some((_, n))) = (k, heading(text)) {
                number = n;
            }
            k
        } else if let Some((_, n)) = heading(text) {
            number = n;
            ElementKind::SceneHeading
        } else if transition_like(text) && rel.is_none_or(|r| zone(r) != Zone::Dialogue) {
            ElementKind::Transition
        } else if let Some(r) = rel {
            match zone(r) {
                Zone::Right if !has_lower(text) => ElementKind::Transition,
                Zone::Cue if cue_like(text) => ElementKind::Character,
                Zone::Paren | Zone::Dialogue | Zone::Cue
                    if in_dialogue
                        && (text.starts_with('(')
                            || (open_paren && prev == Some(ElementKind::Parenthetical))) =>
                {
                    ElementKind::Parenthetical
                }
                Zone::Paren | Zone::Dialogue | Zone::Cue if in_dialogue => ElementKind::Dialogue,
                _ => ElementKind::Action,
            }
        } else if in_dialogue
            && (text.starts_with('(') || (open_paren && prev == Some(ElementKind::Parenthetical)))
        {
            ElementKind::Parenthetical
        } else if in_dialogue && !l.gap {
            ElementKind::Dialogue
        } else if cue_like(text)
            && next.is_some_and(|n| {
                (!n.gap || n.whole) && !cue_like(&n.text) && heading(&n.text).is_none()
            })
        {
            ElementKind::Character
        } else {
            ElementKind::Action
        };

        match kind {
            ElementKind::Character => in_dialogue = true,
            ElementKind::Dialogue | ElementKind::Parenthetical => {}
            _ => in_dialogue = false,
        }
        if kind == ElementKind::Parenthetical {
            if text.starts_with('(') {
                open_paren = true;
            }
            if text.ends_with(')') {
                open_paren = false;
            }
        }

        let text = match kind {
            ElementKind::SceneHeading => heading(text).map_or_else(|| text.to_owned(), |h| h.0),
            _ => text.to_owned(),
        };
        let joins = !l.gap
            && !l.whole
            && prev == Some(kind)
            && matches!(
                kind,
                ElementKind::Action | ElementKind::Dialogue | ElementKind::Parenthetical
            );
        match kinds.last_mut() {
            Some(last) if joins => {
                let glue =
                    last.2.ends_with('-') && !last.2.ends_with(" -") && !last.2.ends_with("--");
                if !glue {
                    last.2.push(' ');
                }
                last.2.push_str(&text);
            }
            _ => kinds.push((kind, number, text)),
        }
    }

    script.elements = kinds
        .into_iter()
        .map(|(kind, scene_number, text)| ScriptElement {
            kind,
            text,
            scene_number,
        })
        .collect();
    script
}

/// Lines before the first scene heading that look like a title page go to
/// the title page; returns where the script itself starts.
fn title_page(lines: &[Line], script: &mut ParsedScript) -> usize {
    let first = lines
        .iter()
        .position(|l| heading(&l.text).is_some() || l.kind == Some(ElementKind::SceneHeading))
        .unwrap_or(0);
    if first == 0 {
        return 0;
    }
    // A page break before the first heading ends the title page.
    let end = lines[1..first]
        .iter()
        .rposition(|l| l.page_break)
        .map(|p| p + 1)
        .unwrap_or_else(|| {
            let short = lines[..first].iter().all(|l| l.text.chars().count() <= 60);
            let mut end = first;
            while end > 0 && transition_like(&lines[end - 1].text) {
                end -= 1;
            }
            if short && first <= 12 { end } else { 0 }
        });
    let page = &lines[..end];
    if let Some(title) = page.iter().find(|l| !transition_like(&l.text)) {
        script.title_page.push(("Title".into(), title.text.clone()));
        let mut rest = page.iter().skip_while(|l| !std::ptr::eq(*l, title)).skip(1);
        while let Some(l) = rest.next() {
            let low = l.text.to_lowercase();
            if matches!(
                low.as_str(),
                "by" | "written by" | "screenplay by" | "story by"
            ) {
                script.title_page.push(("Credit".into(), l.text.clone()));
                if let Some(a) = rest.next() {
                    script.title_page.push(("Author".into(), a.text.clone()));
                }
                break;
            }
        }
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;
    use ElementKind::*;

    fn at(text: &str, indent: f32, gap: bool) -> Line {
        Line {
            text: text.into(),
            indent: Some(indent),
            gap,
            ..Default::default()
        }
    }

    fn kinds(p: &ParsedScript) -> Vec<(ElementKind, &str)> {
        p.elements
            .iter()
            .map(|e| (e.kind, e.text.as_str()))
            .collect()
    }

    #[test]
    fn reads_a_printed_page_by_indent() {
        let lines = vec![
            Line {
                text: "THE LONG NIGHT".into(),
                indent: Some(3.4),
                page_break: true,
                ..Default::default()
            },
            at("Written by", 3.8, true),
            at("Ana Ruiz", 3.8, true),
            Line {
                text: "1".into(),
                indent: Some(7.2),
                page_break: true,
                ..Default::default()
            },
            at("FADE IN:", 1.5, true),
            at("1 INT. KITCHEN - NIGHT 1", 0.9, true),
            at("Rain hammers the window. MARA, 30s, stands", 1.5, true),
            at("at the sink, well-", 1.5, false),
            at("dressed.", 1.5, false),
            at("MARA (V.O.)", 3.7, true),
            at("(quietly)", 3.1, false),
            at("Not tonight. Not", 2.5, false),
            at("ever.", 2.5, false),
            at("(MORE)", 3.7, false),
            at("CUT TO:", 6.0, true),
        ];
        let p = parse(&lines);
        assert_eq!(p.title(), Some("THE LONG NIGHT"));
        assert!(p.title_page.contains(&("Author".into(), "Ana Ruiz".into())));
        assert_eq!(
            kinds(&p),
            vec![
                (Transition, "FADE IN:"),
                (SceneHeading, "INT. KITCHEN - NIGHT"),
                (
                    Action,
                    "Rain hammers the window. MARA, 30s, stands at the sink, well-dressed."
                ),
                (Character, "MARA (V.O.)"),
                (Parenthetical, "(quietly)"),
                (Dialogue, "Not tonight. Not ever."),
                (Transition, "CUT TO:"),
            ]
        );
        assert_eq!(p.elements[1].scene_number.as_deref(), Some("1"));
    }

    #[test]
    fn reads_paragraphs_without_indents() {
        let para = |t: &str| Line {
            text: t.into(),
            whole: true,
            ..Default::default()
        };
        let lines = vec![
            para("EXT. STREET - DAY"),
            para("Cars pass."),
            para("HALE"),
            para("(shouting)"),
            para("Wait!"),
            para("He runs after the bus."),
            para("BANG!"),
            para("A tire blows."),
        ];
        let p = parse(&lines);
        assert_eq!(p.title(), None);
        assert_eq!(
            kinds(&p),
            vec![
                (SceneHeading, "EXT. STREET - DAY"),
                (Action, "Cars pass."),
                (Character, "HALE"),
                (Parenthetical, "(shouting)"),
                (Dialogue, "Wait!"),
                (Action, "He runs after the bus."),
                (Action, "BANG!"),
                (Action, "A tire blows."),
            ]
        );
    }

    #[test]
    fn plain_text_with_blank_lines() {
        let lines: Vec<Line> = "INT. BARN - DAY\n\nJoe enters.\n\nJOE\nHello?\n\nSilence."
            .split('\n')
            .collect::<Vec<_>>()
            .iter()
            .map(|t| Line {
                text: (*t).into(),
                ..Default::default()
            })
            .collect();
        let p = parse(&lines);
        assert_eq!(
            kinds(&p),
            vec![
                (SceneHeading, "INT. BARN - DAY"),
                (Action, "Joe enters."),
                (Character, "JOE"),
                (Dialogue, "Hello?"),
                (Action, "Silence."),
            ]
        );
    }

    #[test]
    fn headings_and_numbers() {
        assert_eq!(
            heading("12A INT. HALL - DAY 12A"),
            Some(("INT. HALL - DAY".into(), Some("12A".into())))
        );
        assert_eq!(heading("EXT. ROOF"), Some(("EXT. ROOF".into(), None)));
        assert_eq!(heading("Interior of the car."), None);
        assert_eq!(heading("INT."), None);
        assert!(cue_like("DR. HALE (cont'd)"));
        assert!(!cue_like("Mara"));
    }
}
