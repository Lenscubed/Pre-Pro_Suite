//! PDF scripts. A PDF only knows where letters sit on the page, so lines
//! are rebuilt from letter positions and read by indent in
//! [`crate::layout`].

use pdf_extract::{Document, MediaBox, OutputDev, OutputError, Transform};

use crate::error::{Error, Result};
use crate::fountain::ParsedScript;
use crate::layout::{self, Line};

pub fn looks_like_pdf(bytes: &[u8]) -> bool {
    bytes.len() > 5
        && bytes[..1024.min(bytes.len())]
            .windows(5)
            .any(|w| w == b"%PDF-")
}

struct Glyph {
    page: u32,
    x: f64,
    /// From the top of the page, in points.
    y: f64,
    end: f64,
    size: f64,
    text: String,
}

#[derive(Default)]
struct Letters {
    page: u32,
    height: f64,
    glyphs: Vec<Glyph>,
}

impl OutputDev for Letters {
    fn begin_page(
        &mut self,
        page: u32,
        media: &MediaBox,
        _: Option<(f64, f64, f64, f64)>,
    ) -> std::result::Result<(), OutputError> {
        self.page = page;
        self.height = media.ury - media.lly;
        Ok(())
    }
    fn end_page(&mut self) -> std::result::Result<(), OutputError> {
        Ok(())
    }
    fn output_character(
        &mut self,
        trm: &Transform,
        width: f64,
        _: f64,
        font_size: f64,
        text: &str,
    ) -> std::result::Result<(), OutputError> {
        let size = (font_size * (trm.m11 + trm.m21) * font_size * (trm.m12 + trm.m22))
            .abs()
            .sqrt();
        self.glyphs.push(Glyph {
            page: self.page,
            x: trm.m31,
            y: self.height - trm.m32,
            end: trm.m31 + width * size,
            size: if size > 0.5 { size } else { 12.0 },
            text: text.to_owned(),
        });
        Ok(())
    }
    fn begin_word(&mut self) -> std::result::Result<(), OutputError> {
        Ok(())
    }
    fn end_word(&mut self) -> std::result::Result<(), OutputError> {
        Ok(())
    }
    fn end_line(&mut self) -> std::result::Result<(), OutputError> {
        Ok(())
    }
}

fn unreadable() -> Error {
    Error::Invalid("that PDF couldn't be read. Try exporting it again from your writing app, or as Final Draft or Fountain".into())
}

/// Letters grouped into lines, top to bottom, page by page.
fn lines_of(mut glyphs: Vec<Glyph>) -> Vec<Line> {
    glyphs.retain(|g| !g.text.trim().is_empty());
    glyphs.sort_by(|a, b| {
        a.page
            .cmp(&b.page)
            .then(a.y.total_cmp(&b.y))
            .then(a.x.total_cmp(&b.x))
    });
    let mut rows: Vec<Vec<Glyph>> = Vec::new();
    for g in glyphs {
        match rows.last_mut() {
            Some(row) if row[0].page == g.page && (g.y - row[0].y).abs() < row[0].size * 0.4 => {
                row.push(g)
            }
            _ => rows.push(vec![g]),
        }
    }
    let mut out = Vec::new();
    let mut last: Option<(u32, f64, f64)> = None; // page, y, size
    for mut row in rows {
        row.sort_by(|a, b| a.x.total_cmp(&b.x));
        let mut text = String::new();
        let mut end = f64::MIN;
        for g in &row {
            if !text.is_empty() && g.x > end + g.size * 0.15 {
                text.push(' ');
            }
            text.push_str(&g.text);
            end = end.max(g.end);
        }
        let first = &row[0];
        let page_break = last.is_none_or(|(p, _, _)| p != first.page);
        let gap = match last {
            Some((p, y, size)) if p == first.page => first.y - y > size * 1.6,
            _ => true,
        };
        last = Some((first.page, first.y, first.size));
        out.push(Line {
            text,
            indent: Some((first.x / 72.0) as f32),
            gap,
            page_break,
            kind: None,
            whole: false,
        });
    }
    out
}

pub fn parse(bytes: &[u8]) -> Result<ParsedScript> {
    // The PDF reader can panic on damaged files; keep that from taking the
    // app down.
    let letters = std::panic::catch_unwind(|| -> Result<Letters> {
        let mut doc = Document::load_mem(bytes).map_err(|_| unreadable())?;
        if doc.is_encrypted() {
            doc.decrypt("").map_err(|_| {
                Error::Invalid(
                    "that PDF is password-protected; save an unlocked copy and try again".into(),
                )
            })?;
        }
        let mut letters = Letters::default();
        pdf_extract::output_doc(&doc, &mut letters).map_err(|_| unreadable())?;
        Ok(letters)
    })
    .map_err(|_| unreadable())??;
    if letters.glyphs.is_empty() {
        return Err(Error::Invalid(
            "that PDF has no text in it, only pictures of pages (a scan). Export the script from your writing app instead".into(),
        ));
    }
    Ok(layout::parse(&lines_of(letters.glyphs)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdf_extract::{Object, Stream, content::Content, content::Operation, dictionary};

    /// A one-page PDF in 12pt Courier with each line at (inches from left,
    /// line number from the top).
    fn pdf(pages: &[&[(f32, u32, &str)]]) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font = doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Courier",
        });
        let resources = doc.add_object(dictionary! { "Font" => dictionary! { "F1" => font } });
        let mut kids = Vec::new();
        for lines in pages {
            let mut ops = Vec::new();
            for (x, row, text) in lines.iter() {
                ops.push(Operation::new("BT", vec![]));
                ops.push(Operation::new("Tf", vec!["F1".into(), 12.into()]));
                ops.push(Operation::new(
                    "Td",
                    vec![
                        (x * 72.0).into(),
                        (792.0 - 72.0 - 12.0 * *row as f32).into(),
                    ],
                ));
                ops.push(Operation::new("Tj", vec![Object::string_literal(*text)]));
                ops.push(Operation::new("ET", vec![]));
            }
            let content = doc.add_object(Stream::new(
                dictionary! {},
                Content { operations: ops }.encode().unwrap(),
            ));
            kids.push(
                doc.add_object(dictionary! {
                    "Type" => "Page", "Parent" => pages_id, "Contents" => content,
                })
                .into(),
            );
        }
        let count = kids.len() as i64;
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages", "Kids" => kids, "Count" => count, "Resources" => resources,
                "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            }),
        );
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", catalog);
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    #[test]
    fn reads_a_screenplay_pdf() {
        use crate::fountain::ElementKind::*;
        let title: &[(f32, u32, &str)] = &[
            (3.4, 20, "THE LONG NIGHT"),
            (3.8, 23, "Written by"),
            (3.8, 25, "Ana Ruiz"),
        ];
        let one: &[(f32, u32, &str)] = &[
            (7.2, 0, "1."),
            (0.9, 2, "1"),
            (1.5, 2, "INT. KITCHEN - NIGHT"),
            (7.3, 2, "1"),
            (1.5, 4, "Rain hammers the window. MARA, 30s, stands at"),
            (1.5, 5, "the sink."),
            (3.7, 7, "MARA"),
            (3.1, 8, "(quietly)"),
            (2.5, 9, "Not tonight."),
            (6.0, 11, "CUT TO:"),
        ];
        let p = parse(&pdf(&[title, one])).unwrap();
        assert_eq!(p.title(), Some("THE LONG NIGHT"));
        let k: Vec<_> = p
            .elements
            .iter()
            .map(|e| (e.kind, e.text.as_str()))
            .collect();
        assert_eq!(
            k,
            vec![
                (SceneHeading, "INT. KITCHEN - NIGHT"),
                (
                    Action,
                    "Rain hammers the window. MARA, 30s, stands at the sink."
                ),
                (Character, "MARA"),
                (Parenthetical, "(quietly)"),
                (Dialogue, "Not tonight."),
                (Transition, "CUT TO:"),
            ]
        );
        assert_eq!(p.elements[0].scene_number.as_deref(), Some("1"));
    }

    #[test]
    fn says_why_a_pdf_fails() {
        assert!(parse(b"%PDF-1.4 broken").is_err());
        let blank = pdf(&[&[]]);
        let e = parse(&blank).unwrap_err().to_string();
        assert!(e.contains("scan"), "{e}");
    }
}
