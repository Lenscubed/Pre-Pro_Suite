//! Word (.docx) scripts. Screenplay templates and Final Draft's Word export
//! name their paragraph styles (Scene Heading, Character, ...); other files
//! are read by indent and wording in [`crate::layout`].

use std::collections::HashMap;
use std::io::{Cursor, Read};

use roxmltree::{Document, Node};

use crate::error::{Error, Result};
use crate::fountain::{ElementKind, ParsedScript};
use crate::layout::{self, Line};

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

pub fn looks_like_docx(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04")
}

fn bad() -> Error {
    Error::Invalid("that Word file couldn't be read; save it again as .docx and retry".into())
}

fn part(zip: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str) -> Option<String> {
    let mut f = zip.by_name(name).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    Some(s)
}

fn attr<'a>(n: Node<'a, '_>, name: &str) -> Option<&'a str> {
    n.attribute((W, name))
}

fn child<'a, 'i>(n: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| c.has_tag_name((W, name)))
}

/// Left indent in twips from a paragraph or style's properties.
fn indent_of(ppr: Option<Node>) -> Option<f32> {
    let ind = child(ppr?, "ind")?;
    attr(ind, "left")
        .or_else(|| attr(ind, "start"))
        .and_then(|v| v.parse::<f32>().ok())
}

fn kind_of_style(name: &str) -> Option<ElementKind> {
    let n: String = name
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphabetic())
        .collect();
    Some(match n.as_str() {
        "sceneheading" | "slugline" | "scene" => ElementKind::SceneHeading,
        "action" | "description" | "general" => ElementKind::Action,
        "character" | "charactername" => ElementKind::Character,
        "dialogue" | "dialog" => ElementKind::Dialogue,
        "parenthetical" | "parentheticals" | "wryly" => ElementKind::Parenthetical,
        "transition" => ElementKind::Transition,
        _ => return None,
    })
}

struct Style {
    kind: Option<ElementKind>,
    indent: Option<f32>,
}

fn styles(xml: Option<String>) -> HashMap<String, Style> {
    let mut out = HashMap::new();
    let Some(xml) = xml else { return out };
    let Ok(doc) = Document::parse(&xml) else {
        return out;
    };
    for s in doc.descendants().filter(|n| n.has_tag_name((W, "style"))) {
        let Some(id) = attr(s, "styleId") else {
            continue;
        };
        let name = child(s, "name").and_then(|n| attr(n, "val")).unwrap_or(id);
        out.insert(
            id.to_owned(),
            Style {
                kind: kind_of_style(name).or_else(|| kind_of_style(id)),
                indent: indent_of(child(s, "pPr")),
            },
        );
    }
    out
}

pub fn parse(bytes: &[u8]) -> Result<ParsedScript> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| bad())?;
    let xml = part(&mut zip, "word/document.xml").ok_or_else(bad)?;
    let styles = styles(part(&mut zip, "word/styles.xml"));
    let doc = Document::parse(&xml).map_err(|_| bad())?;
    let body = doc
        .descendants()
        .find(|n| n.has_tag_name((W, "body")))
        .ok_or_else(bad)?;
    let margin = body
        .descendants()
        .find(|n| n.has_tag_name((W, "pgMar")))
        .and_then(|m| attr(m, "left"))
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(1440.0);

    let mut lines = Vec::new();
    let mut page = false;
    for p in body.descendants().filter(|n| n.has_tag_name((W, "p"))) {
        let ppr = child(p, "pPr");
        let style = ppr
            .and_then(|pr| child(pr, "pStyle"))
            .and_then(|s| attr(s, "val"))
            .and_then(|id| styles.get(id));
        if ppr
            .and_then(|pr| child(pr, "pageBreakBefore"))
            .is_some_and(|b| attr(b, "val") != Some("0"))
        {
            page = true;
        }
        let indent = indent_of(ppr)
            .or_else(|| style.and_then(|s| s.indent))
            .map(|t| (margin + t) / 1440.0);
        let kind = style.and_then(|s| s.kind);
        let mut text = String::new();
        let push = |text: &mut String, page: &mut bool, lines: &mut Vec<Line>| {
            lines.push(Line {
                text: std::mem::take(text),
                indent,
                gap: false,
                page_break: std::mem::take(page),
                kind,
                whole: true,
            });
        };
        for n in p.descendants() {
            if n.has_tag_name((W, "t")) {
                text.push_str(n.text().unwrap_or(""));
            } else if n.has_tag_name((W, "tab"))
                && n.parent().is_some_and(|r| r.has_tag_name((W, "r")))
            {
                text.push(' ');
            } else if n.has_tag_name((W, "br")) || n.has_tag_name((W, "cr")) {
                if attr(n, "type") == Some("page") {
                    if !text.trim().is_empty() {
                        push(&mut text, &mut page, &mut lines);
                    }
                    page = true;
                } else {
                    push(&mut text, &mut page, &mut lines);
                }
            }
        }
        push(&mut text, &mut page, &mut lines);
    }
    Ok(layout::parse(&lines))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn docx(body: &str, styles: &str) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("word/document.xml", o).unwrap();
            write!(z, r#"<?xml version="1.0"?><w:document xmlns:w="{W}"><w:body>{body}</w:body></w:document>"#).unwrap();
            z.start_file("word/styles.xml", o).unwrap();
            write!(
                z,
                r#"<?xml version="1.0"?><w:styles xmlns:w="{W}">{styles}</w:styles>"#
            )
            .unwrap();
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    fn p(style: &str, text: &str) -> String {
        format!(
            r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#
        )
    }

    #[test]
    fn reads_named_styles() {
        let styles = r#"<w:style w:styleId="SH"><w:name w:val="Scene Heading"/></w:style>
            <w:style w:styleId="Ch"><w:name w:val="Character"/></w:style>
            <w:style w:styleId="Di"><w:name w:val="Dialogue"/></w:style>
            <w:style w:styleId="Ac"><w:name w:val="Action"/></w:style>"#;
        let body = [
            p("Ac", "THE LONG NIGHT"),
            r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#.to_owned(),
            p("SH", "12 INT. KITCHEN - NIGHT 12"),
            p("Ac", "Rain."),
            p("Ch", "MARA"),
            p("Di", "Not tonight."),
            p("Di", "Not ever."),
        ]
        .concat();
        let s = parse(&docx(&body, styles)).unwrap();
        assert_eq!(s.title(), Some("THE LONG NIGHT"));
        let k: Vec<_> = s
            .elements
            .iter()
            .map(|e| (e.kind, e.text.as_str()))
            .collect();
        assert_eq!(
            k,
            vec![
                (ElementKind::SceneHeading, "INT. KITCHEN - NIGHT"),
                (ElementKind::Action, "Rain."),
                (ElementKind::Character, "MARA"),
                (ElementKind::Dialogue, "Not tonight."),
                (ElementKind::Dialogue, "Not ever."),
            ]
        );
        assert_eq!(s.elements[0].scene_number.as_deref(), Some("12"));
    }

    #[test]
    fn reads_plain_paragraphs() {
        let plain = |t: &str| format!("<w:p><w:r><w:t>{t}</w:t></w:r></w:p>");
        let body = [
            "INT. BARN - DAY",
            "",
            "Joe enters.",
            "",
            "JOE",
            "Hello?",
            "",
            "Silence.",
        ]
        .map(plain)
        .concat();
        let s = parse(&docx(&body, "")).unwrap();
        let k: Vec<_> = s.elements.iter().map(|e| e.kind).collect();
        use ElementKind::*;
        assert_eq!(k, vec![SceneHeading, Action, Character, Dialogue, Action]);
    }

    #[test]
    fn rejects_other_zips() {
        assert!(parse(b"PK\x03\x04nope").is_err());
    }
}
