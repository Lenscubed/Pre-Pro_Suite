//! Final Draft (.fdx) import.
//!
//! An .fdx file is XML: `<FinalDraft><Content>` holds one `<Paragraph Type="…">`
//! per screenplay paragraph, with the words split across `<Text>` runs. Like
//! the Fountain parser, this only classifies the writer's text; it never adds
//! or rewrites any of it.

use roxmltree::{Document, Node};

use crate::error::{Error, Result};
use crate::fountain::{ElementKind, ParsedScript, ScriptElement};

/// True when `source` looks like a Final Draft file rather than Fountain.
pub fn looks_like_fdx(source: &str) -> bool {
    let head: String = source
        .trim_start_matches('\u{feff}')
        .chars()
        .take(512)
        .collect();
    head.trim_start().starts_with("<?xml") || head.contains("<FinalDraft")
}

pub fn parse(source: &str) -> Result<ParsedScript> {
    let source = source.trim_start_matches('\u{feff}');
    let doc = Document::parse(source)
        .map_err(|e| Error::Invalid(format!("that Final Draft file couldn't be read ({e})")))?;
    let root = doc.root_element();
    if !root.has_tag_name("FinalDraft") {
        return Err(Error::Invalid(
            "that file isn't a Final Draft (.fdx) script".into(),
        ));
    }

    let mut script = ParsedScript::default();
    if let Some(content) = child(root, "Content") {
        collect(content, &mut script.elements);
    }
    if let Some(title) = child(root, "TitlePage")
        .and_then(|t| child(t, "Content"))
        .and_then(title_from)
    {
        script.title_page.push(("Title".into(), title));
    }
    Ok(script)
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|n| n.has_tag_name(name))
}

/// Walks paragraphs in order, stepping into dual dialogue blocks.
fn collect(node: Node, out: &mut Vec<ScriptElement>) {
    for p in node.children().filter(|n| n.has_tag_name("Paragraph")) {
        if let Some(dual) = child(p, "DualDialogue") {
            collect(dual, out);
            continue;
        }
        let text = paragraph_text(p);
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let Some(kind) = kind_of(p.attribute("Type").unwrap_or("Action")) else {
            continue;
        };
        let scene_number = (kind == ElementKind::SceneHeading)
            .then(|| {
                p.attribute("Number")
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
            })
            .flatten()
            .map(str::to_owned);
        let text = match kind {
            // Final Draft shows these in capitals whatever was typed.
            ElementKind::SceneHeading | ElementKind::Character | ElementKind::Transition => {
                text.to_uppercase()
            }
            _ => text.to_owned(),
        };
        out.push(ScriptElement {
            kind,
            text,
            scene_number,
        });
    }
}

/// Every `<Text>` run of a paragraph, joined. Line breaks inside a paragraph
/// arrive as newlines in the text.
fn paragraph_text(p: Node) -> String {
    p.children()
        .filter(|n| n.has_tag_name("Text"))
        .flat_map(|t| {
            t.children()
                .filter(|c| c.is_text())
                .filter_map(|c| c.text())
        })
        .collect::<String>()
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

fn kind_of(fdx_type: &str) -> Option<ElementKind> {
    Some(match fdx_type.trim().to_ascii_lowercase().as_str() {
        "scene heading" => ElementKind::SceneHeading,
        "character" => ElementKind::Character,
        "parenthetical" => ElementKind::Parenthetical,
        "dialogue" | "lyrics" => ElementKind::Dialogue,
        "transition" => ElementKind::Transition,
        "new act" | "end of act" => ElementKind::Centered,
        // Not part of the screenplay itself.
        "cast list" => return None,
        // Action, General, Shot, Outline and any custom element types.
        _ => ElementKind::Action,
    })
}

/// The first line of the title page is the title in nearly every template.
fn title_from(content: Node) -> Option<String> {
    content
        .children()
        .filter(|n| n.has_tag_name("Paragraph"))
        .map(|p| paragraph_text(p).trim().to_owned())
        .find(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="no" ?>
<FinalDraft DocumentType="Script" Template="No" Version="5">
  <Content>
    <Paragraph Number="1" Type="Scene Heading"><Text>int. kitchen - night</Text></Paragraph>
    <Paragraph Type="Action"><Text>Rain hammers the window. </Text><Text Style="Bold">MARA</Text><Text> stands at the sink.</Text></Paragraph>
    <Paragraph Type="Character"><Text>HALE (O.S.)</Text></Paragraph>
    <Paragraph Type="Dialogue"><Text>Mara? Open up.</Text></Paragraph>
    <Paragraph Type="Action"><Text></Text></Paragraph>
    <Paragraph>
      <DualDialogue>
        <Paragraph Type="Character"><Text>MARA</Text></Paragraph>
        <Paragraph Type="Parenthetical"><Text>(quietly)</Text></Paragraph>
        <Paragraph Type="Dialogue"><Text>Not tonight.</Text></Paragraph>
        <Paragraph Type="Character"><Text>HALE</Text></Paragraph>
        <Paragraph Type="Dialogue"><Text>Please.</Text></Paragraph>
      </DualDialogue>
    </Paragraph>
    <Paragraph Type="Shot"><Text>CLOSE ON THE DOOR</Text></Paragraph>
    <Paragraph Type="Transition"><Text>Cut to:</Text></Paragraph>
    <Paragraph Number="2A" Type="Scene Heading"><Text>EXT. STREET - CONTINUOUS</Text></Paragraph>
    <Paragraph Type="Cast List"><Text>MARA, HALE</Text></Paragraph>
  </Content>
  <TitlePage>
    <Content>
      <Paragraph Alignment="Center"><Text></Text></Paragraph>
      <Paragraph Alignment="Center"><Text>The Long Night</Text></Paragraph>
      <Paragraph Alignment="Center"><Text>Written by</Text></Paragraph>
    </Content>
  </TitlePage>
</FinalDraft>"#;

    #[test]
    fn detects_fdx() {
        assert!(looks_like_fdx(SAMPLE));
        assert!(looks_like_fdx(
            "\u{feff}<?xml version=\"1.0\"?><FinalDraft/>"
        ));
        assert!(!looks_like_fdx("Title: X\n\nINT. HOUSE - DAY\n"));
    }

    #[test]
    fn parses_paragraphs_in_order() {
        let s = parse(SAMPLE).unwrap();
        assert_eq!(s.title(), Some("The Long Night"));
        let kinds: Vec<_> = s.elements.iter().map(|e| e.kind.tag()).collect();
        assert_eq!(
            kinds,
            [
                "scene_heading",
                "action",
                "character",
                "dialogue",
                "character",
                "parenthetical",
                "dialogue",
                "character",
                "dialogue",
                "action",
                "transition",
                "scene_heading"
            ]
        );
        assert_eq!(s.elements[0].text, "INT. KITCHEN - NIGHT");
        assert_eq!(s.elements[0].scene_number.as_deref(), Some("1"));
        assert_eq!(
            s.elements[1].text,
            "Rain hammers the window. MARA stands at the sink."
        );
        assert_eq!(s.elements[10].text, "CUT TO:");
        assert_eq!(s.elements[11].scene_number.as_deref(), Some("2A"));
    }

    #[test]
    fn rejects_other_xml() {
        assert!(parse("<?xml version=\"1.0\"?><html/>").is_err());
        assert!(parse("<FinalDraft><Content>").is_err());
    }
}
