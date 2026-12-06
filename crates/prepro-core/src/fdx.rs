//! Final Draft (.fdx) import.
//!
//! An .fdx file is XML: `<FinalDraft><Content>` holds one `<Paragraph Type="…">`
//! per screenplay paragraph, with the words split across `<Text>` runs. Like
//! the Fountain parser, this only classifies the writer's text; it never adds
//! or rewrites any of it.

use roxmltree::{Document, Node};

use crate::error::{Error, Result};
use std::collections::HashMap;

use crate::categories::CategoryStyle;
use crate::fountain::{ElementKind, ImportedTag, ParsedScript, ScriptElement};
use crate::script::{Block, TagStatus, utf16_len};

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
    let tags = tag_table(root);
    if let Some(content) = child(root, "Content") {
        collect(content, &mut script.elements, &tags, &mut script.tags);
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
/// Final Draft's tagger: tag number to (category name, element label) pairs.
fn tag_table(root: Node) -> HashMap<String, Vec<(String, String)>> {
    let mut out = HashMap::new();
    let Some(data) = child(root, "TagData") else {
        return out;
    };
    let cats: HashMap<&str, &str> = child(data, "TagCategories")
        .into_iter()
        .flat_map(|c| c.children().filter(|n| n.has_tag_name("TagCategory")))
        .filter_map(|c| Some((c.attribute("Id")?, c.attribute("Name")?)))
        .collect();
    let defs: HashMap<&str, (String, String)> = child(data, "TagDefinitions")
        .into_iter()
        .flat_map(|c| c.children().filter(|n| n.has_tag_name("TagDefinition")))
        .filter_map(|d| {
            let cat = cats.get(d.attribute("CatId")?)?;
            Some((
                d.attribute("Id")?,
                ((*cat).to_owned(), d.attribute("Label")?.to_owned()),
            ))
        })
        .collect();
    for t in child(data, "Tags")
        .into_iter()
        .flat_map(|c| c.children().filter(|n| n.has_tag_name("Tag")))
    {
        let Some(n) = t.attribute("Number") else {
            continue;
        };
        let list: Vec<(String, String)> = t
            .children()
            .filter(|c| c.has_tag_name("DefId"))
            .filter_map(|c| defs.get(c.text()?.trim()).cloned())
            .collect();
        if !list.is_empty() {
            out.insert(n.to_owned(), list);
        }
    }
    out
}

fn collect(
    node: Node,
    out: &mut Vec<ScriptElement>,
    table: &HashMap<String, Vec<(String, String)>>,
    tags: &mut Vec<ImportedTag>,
) {
    for p in node.children().filter(|n| n.has_tag_name("Paragraph")) {
        if let Some(dual) = child(p, "DualDialogue") {
            collect(dual, out, table, tags);
            continue;
        }
        let raw = paragraph_text(p);
        let text = raw.trim();
        let lead = utf16_len(&raw[..raw.len() - raw.trim_start().len()]);
        let mut local = Vec::new();
        if !table.is_empty() && !text.is_empty() {
            let mut pos = 0u32;
            for run in p.children().filter(|n| n.has_tag_name("Text")) {
                let t: String = run
                    .children()
                    .filter_map(|c| c.text())
                    .collect::<String>()
                    .replace("\r\n", "\n")
                    .replace('\r', "\n");
                let len = utf16_len(&t);
                if let Some(list) = run.attribute("TagNumber").and_then(|n| table.get(n)) {
                    let start = pos.saturating_sub(lead);
                    let len = len.min(utf16_len(text).saturating_sub(start));
                    for (category, label) in list {
                        if len > 0 {
                            local.push(ImportedTag {
                                element: out.len(),
                                start,
                                len,
                                category: category.clone(),
                                label: label.clone(),
                            });
                        }
                    }
                }
                pos += len;
            }
        }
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
        tags.extend(local);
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

/// Our breakdown category for another app's category name, such as Final
/// Draft's "Cast Members" or "Costumes". Unknown ones become production notes.
pub fn category_for(name: &str) -> &'static str {
    let n = name.trim().to_lowercase();
    let has = |w: &[&str]| w.iter().any(|x| n.contains(x));
    if has(&["cast", "character"]) {
        "cast"
    } else if has(&["stunt"]) {
        "stunts"
    } else if has(&["atmosphere", "background"]) {
        "extras_atmosphere"
    } else if has(&["extra", "silent"]) {
        "extras_silent"
    } else if has(&["visual effect", "vfx", "cgi"]) {
        "visual_effects"
    } else if has(&["effect", "sfx"]) {
        "special_effects"
    } else if has(&["prop", "set dressing", "greenery"]) {
        "props"
    } else if has(&["vehicle", "animal", "livestock"]) {
        "vehicles_animals"
    } else if has(&["sound", "music"]) {
        "sound_music"
    } else if has(&["costume", "wardrobe"]) {
        "wardrobe"
    } else if has(&["makeup", "make-up", "hair"]) {
        "makeup_hair"
    } else if has(&["equipment", "camera", "grip", "electric"]) {
        "special_equipment"
    } else {
        "production_notes"
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn fdx_type(kind: ElementKind) -> &'static str {
    match kind {
        ElementKind::SceneHeading => "Scene Heading",
        ElementKind::Action | ElementKind::Centered => "Action",
        ElementKind::Character => "Character",
        ElementKind::Parenthetical => "Parenthetical",
        ElementKind::Dialogue => "Dialogue",
        ElementKind::Transition => "Transition",
    }
}

/// `#rrggbb` as Final Draft's 16-bit-per-channel `#RRRRGGGGBBBB`.
fn fd_color(hex: &str) -> String {
    let h = hex.trim_start_matches('#');
    if h.len() != 6 {
        return "#000000000000".into();
    }
    let up = h.to_uppercase();
    format!("#{0}{0}{1}{1}{2}{2}", &up[0..2], &up[2..4], &up[4..6])
}

/// A Final Draft file of the script with its confirmed breakdown tags, so
/// the breakdown travels to Final Draft and, through Final Draft's
/// scheduling export, to Movie Magic Scheduling. The words are written as
/// they are; nothing is added.
pub fn write(title: &str, blocks: &[Block], palette: &[CategoryStyle]) -> String {
    let uuid =
        |seed: &str| uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_OID, seed.as_bytes()).to_string();
    let mut defs: Vec<(String, String, String)> = Vec::new(); // (def id, category, label)
    let mut tags: Vec<Vec<String>> = Vec::new(); // tag number - 1 -> def ids
    let mut content = String::new();
    for b in blocks {
        let number = match (&b.kind, &b.number) {
            (ElementKind::SceneHeading, Some(n)) => format!(" Number=\"{}\"", esc(n)),
            _ => String::new(),
        };
        let align = if b.kind == ElementKind::Centered {
            " Alignment=\"Center\""
        } else {
            ""
        };
        content.push_str(&format!(
            "    <Paragraph Type=\"{}\"{number}{align}>",
            fdx_type(b.kind)
        ));
        if b.spans.is_empty() {
            content.push_str("<Text></Text>");
        }
        for sp in &b.spans {
            match sp.tag.as_ref().filter(|t| t.status == TagStatus::Accepted) {
                Some(t) => {
                    let key = format!("{}|{}", t.category, t.name.to_uppercase());
                    let id = uuid(&key);
                    if !defs.iter().any(|d| d.0 == id) {
                        defs.push((id.clone(), t.category.clone(), t.name.clone()));
                    }
                    tags.push(vec![id]);
                    content.push_str(&format!(
                        "<Text TagNumber=\"{}\">{}</Text>",
                        tags.len(),
                        esc(&sp.text)
                    ));
                }
                None => content.push_str(&format!("<Text>{}</Text>", esc(&sp.text))),
            }
        }
        content.push_str("</Paragraph>\n");
    }
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\" ?>\n<FinalDraft DocumentType=\"Script\" Template=\"No\" Version=\"5\">\n  <Content>\n",
    );
    out.push_str(&content);
    out.push_str("  </Content>\n  <TitlePage>\n    <Content>\n");
    out.push_str(&format!(
        "      <Paragraph Alignment=\"Center\" Type=\"General\"><Text>{}</Text></Paragraph>\n",
        esc(title)
    ));
    out.push_str("    </Content>\n  </TitlePage>\n");
    if !defs.is_empty() {
        out.push_str("  <TagData>\n    <TagCategories>\n");
        for (i, c) in palette.iter().enumerate() {
            out.push_str(&format!(
                "      <TagCategory Color=\"{}\" Id=\"{}\" Name=\"{}\" Number=\"{}\" Style=\"Bold\"/>\n",
                fd_color(&c.color), uuid(&format!("category|{}", c.id)), esc(&c.label), i + 1
            ));
        }
        out.push_str("    </TagCategories>\n    <TagDefinitions>\n");
        for (i, (id, cat, label)) in defs.iter().enumerate() {
            out.push_str(&format!(
                "      <TagDefinition CatId=\"{}\" Id=\"{id}\" Label=\"{}\" Number=\"{}\"/>\n",
                uuid(&format!("category|{cat}")),
                esc(label),
                i + 1
            ));
        }
        out.push_str("    </TagDefinitions>\n    <Tags>\n");
        for (i, ids) in tags.iter().enumerate() {
            out.push_str(&format!("      <Tag Number=\"{}\">", i + 1));
            for id in ids {
                out.push_str(&format!("<DefId>{id}</DefId>"));
            }
            out.push_str("</Tag>\n");
        }
        out.push_str("    </Tags>\n  </TagData>\n");
    }
    out.push_str("</FinalDraft>\n");
    out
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

    #[test]
    fn reads_final_draft_tags() {
        let src = r#"<?xml version="1.0" encoding="UTF-8"?>
<FinalDraft DocumentType="Script" Version="5">
  <Content>
    <Paragraph Type="Scene Heading"><Text>INT. BARN - DAY</Text></Paragraph>
    <Paragraph Type="Action"><Text>  </Text><Text TagNumber="1">Joe</Text><Text> saddles the </Text><Text TagNumber="2">horse</Text><Text>.</Text></Paragraph>
  </Content>
  <TagData>
    <TagCategories>
      <TagCategory Id="c1" Name="Cast Members" Number="1"/>
      <TagCategory Id="c2" Name="Animals" Number="2"/>
    </TagCategories>
    <TagDefinitions>
      <TagDefinition CatId="c1" Id="d1" Label="JOE" Number="1"/>
      <TagDefinition CatId="c2" Id="d2" Label="Horse" Number="2"/>
    </TagDefinitions>
    <Tags>
      <Tag Number="1"><DefId>d1</DefId></Tag>
      <Tag Number="2"><DefId>d2</DefId></Tag>
    </Tags>
  </TagData>
</FinalDraft>"#;
        let p = parse(src).unwrap();
        assert_eq!(p.elements[1].text, "Joe saddles the horse.");
        assert_eq!(p.tags.len(), 2);
        let joe = &p.tags[0];
        assert_eq!((joe.element, joe.start, joe.len), (1, 0, 3));
        assert_eq!(category_for(&joe.category), "cast");
        let horse = &p.tags[1];
        assert_eq!(
            (horse.start, horse.len, horse.label.as_str()),
            (16, 5, "Horse")
        );
        assert_eq!(category_for(&horse.category), "vehicles_animals");
    }
}
