//! The catalog: the shared records every sheet links to.
//!
//! A prop, a costume or a stunt is one element here. The breakdown sheet, the
//! props list and the equipment list are views of these records, never copies.
//! Each element is a nested Y.Map, so two people editing different fields of
//! the same element at once both keep their change.

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::types::ToJson;
use yrs::{Any, Doc, Map, MapPrelim, MapRef, Out, ReadTxn, Transact};

use crate::error::{Error, Result};

const ELEMENTS: &str = "elements";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Element {
    pub id: Uuid,
    /// A category id from the project palette, such as `props`.
    pub category: String,
    /// What it is, in the production's words: "Mara's red coat".
    pub name: String,
    pub notes: String,
    /// It came from a tag in a script, so it's flagged once no script tags
    /// it any more (text deleted, scene cut). Kept elements clear this.
    #[serde(default)]
    pub from_script: bool,
    /// Done in post (visual effects): stays on the breakdown and the visual
    /// effects list, but leaves on-set department lists, equipment, and
    /// call sheet needs.
    #[serde(default)]
    pub in_post: bool,
}

/// Fields to change on an element; `None` leaves a field as it is.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ElementPatch {
    pub category: Option<String>,
    pub name: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub from_script: Option<bool>,
    #[serde(default)]
    pub in_post: Option<bool>,
}

pub struct Catalog {
    doc: Doc,
    elements: MapRef,
}

impl Catalog {
    pub fn new(doc: Doc) -> Self {
        let elements = doc.get_or_insert_map(ELEMENTS);
        Self { doc, elements }
    }

    pub fn doc(&self) -> &Doc {
        &self.doc
    }

    /// Adds an element. The caller checks `category` against the palette.
    pub fn add(&self, category: &str, name: &str, notes: &str) -> Result<Element> {
        let name = clean_name(name)?;
        let element = Element {
            id: Uuid::new_v4(),
            category: category.to_owned(),
            name,
            notes: notes.trim().to_owned(),
            from_script: false,
            in_post: false,
        };
        let mut txn = self.doc.transact_mut();
        self.elements.insert(
            &mut txn,
            element.id.to_string(),
            MapPrelim::from_iter([
                ("category", Any::from(element.category.as_str())),
                ("name", Any::from(element.name.as_str())),
                ("notes", Any::from(element.notes.as_str())),
            ]),
        );
        Ok(element)
    }

    /// Changes some fields of an element and returns the result.
    pub fn update(&self, id: Uuid, patch: &ElementPatch) -> Result<Element> {
        let name = patch.name.as_deref().map(clean_name).transpose()?;
        {
            let mut txn = self.doc.transact_mut();
            let Some(Out::YMap(fields)) = self.elements.get(&txn, &id.to_string()) else {
                return Err(Error::UnknownElement(id.to_string()));
            };
            if let Some(c) = &patch.category {
                fields.insert(&mut txn, "category", c.as_str());
            }
            if let Some(n) = &name {
                fields.insert(&mut txn, "name", n.as_str());
            }
            if let Some(n) = &patch.notes {
                fields.insert(&mut txn, "notes", n.trim());
            }
            if let Some(f) = patch.from_script {
                fields.insert(&mut txn, "from_script", if f { "yes" } else { "" });
            }
            if let Some(f) = patch.in_post {
                fields.insert(&mut txn, "in_post", if f { "yes" } else { "" });
            }
        }
        self.get(id)
            .ok_or_else(|| Error::UnknownElement(id.to_string()))
    }

    /// Removes an element; returns whether it existed.
    pub fn remove(&self, id: Uuid) -> bool {
        let mut txn = self.doc.transact_mut();
        self.elements.remove(&mut txn, &id.to_string()).is_some()
    }

    pub fn get(&self, id: Uuid) -> Option<Element> {
        let txn = self.doc.transact();
        read_element(&txn, &self.elements, &id.to_string())
    }

    /// Every element, sorted by name (case-insensitive) for stable display.
    pub fn elements(&self) -> Vec<Element> {
        let txn = self.doc.transact();
        let mut out: Vec<Element> = self
            .elements
            .keys(&txn)
            .filter_map(|k| read_element(&txn, &self.elements, k))
            .collect();
        out.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then(a.id.cmp(&b.id))
        });
        out
    }
}

/// The tidy catalog name for words tagged in a script, so the script's
/// capitalization (CAPS for emphasis, first-mention cast names) doesn't
/// carry into breakdowns and lists. Cast names become "Old Man"; anything
/// else reads like a sentence ("Red coat"). Mixed-case words ("iPhone",
/// "McCoy") are kept as written. Mirrored in src/lib/tidyName.ts.
pub fn tidy_name(category: &str, raw: &str) -> String {
    let raw = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let cast = category == "cast";
    let mut out = String::with_capacity(raw.len());
    for (i, word) in raw.split(' ').enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let letters: Vec<char> = word.chars().filter(|c| c.is_alphabetic()).collect();
        let upper = letters.iter().all(|c| !c.is_lowercase());
        let lower = letters.iter().all(|c| !c.is_uppercase());
        if !(upper || lower) {
            out.push_str(word);
            continue;
        }
        // Start of a part: the word start, after a hyphen, or after "O'".
        let mut start = cast || i == 0;
        let mut prev: Option<char> = None;
        let mut run = 0; // letters since the part started
        for c in word.chars() {
            if c.is_alphabetic() {
                if start {
                    out.extend(c.to_uppercase());
                    start = false;
                } else {
                    out.extend(c.to_lowercase());
                }
                run += 1;
            } else {
                out.push(c);
                if cast
                    && (c == '-'
                        || (c == '\'' && run == 1 && prev.is_some_and(|p| p.is_alphabetic())))
                {
                    start = true;
                    run = 0;
                }
            }
            prev = Some(c);
        }
    }
    out
}

fn clean_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        Err(Error::Invalid("an element needs a name".into()))
    } else {
        Ok(name.to_owned())
    }
}

fn read_element<T: ReadTxn>(txn: &T, elements: &MapRef, key: &str) -> Option<Element> {
    let id = Uuid::parse_str(key).ok()?;
    let Out::YMap(fields) = elements.get(txn, key)? else {
        return None;
    };
    let field = |name: &str| match fields.get(txn, name).map(|v| v.to_json(txn)) {
        Some(Any::String(s)) => s.to_string(),
        _ => String::new(),
    };
    Some(Element {
        id,
        category: field("category"),
        name: field("name"),
        notes: field("notes"),
        from_script: field("from_script") == "yes",
        in_post: field("in_post") == "yes",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use yrs::Update;
    use yrs::updates::decoder::Decode;

    fn sync(from: &Doc, to: &Doc) {
        let sv = to.transact().state_vector();
        let update = from.transact().encode_state_as_update_v1(&sv);
        to.transact_mut()
            .apply_update(Update::decode_v1(&update).unwrap())
            .unwrap();
    }

    #[test]
    fn tidy_names() {
        assert_eq!(tidy_name("cast", "MARA"), "Mara");
        assert_eq!(tidy_name("cast", "OLD  MAN"), "Old Man");
        assert_eq!(tidy_name("cast", "O'BRIEN"), "O'Brien");
        assert_eq!(tidy_name("cast", "MARY-KATE"), "Mary-Kate");
        assert_eq!(tidy_name("cast", "McCOY"), "McCOY");
        assert_eq!(tidy_name("props", "REVOLVER"), "Revolver");
        assert_eq!(tidy_name("props", "red COAT"), "Red coat");
        assert_eq!(tidy_name("props", "Mara's iPhone"), "Mara's iPhone");
        assert_eq!(tidy_name("wardrobe", "MARA'S coat"), "Mara's coat");
    }

    #[test]
    fn add_update_remove() {
        let c = Catalog::new(Doc::new());
        let revolver = c.add("props", "  Revolver ", "").unwrap();
        c.add("wardrobe", "Mara's red coat", "two copies").unwrap();
        assert_eq!(revolver.name, "Revolver");
        assert_eq!(c.elements().len(), 2);

        let patch = ElementPatch {
            notes: Some("prop gun, no firing pin".into()),
            ..Default::default()
        };
        let updated = c.update(revolver.id, &patch).unwrap();
        assert_eq!(updated.notes, "prop gun, no firing pin");
        assert_eq!(updated.name, "Revolver");

        assert!(c.add("props", "   ", "").is_err());
        assert!(c.remove(revolver.id));
        assert!(!c.remove(revolver.id));
        assert!(c.update(revolver.id, &patch).is_err());
        assert_eq!(c.elements().len(), 1);
    }

    #[test]
    fn concurrent_edits_to_different_fields_both_survive() {
        let a = Catalog::new(Doc::new());
        let coat = a.add("wardrobe", "Coat", "").unwrap();
        let b = Catalog::new(Doc::new());
        sync(a.doc(), b.doc());

        // Offline on two laptops: one renames, the other adds notes.
        a.update(
            coat.id,
            &ElementPatch {
                name: Some("Mara's red coat".into()),
                ..Default::default()
            },
        )
        .unwrap();
        b.update(
            coat.id,
            &ElementPatch {
                notes: Some("needs a double".into()),
                ..Default::default()
            },
        )
        .unwrap();
        sync(a.doc(), b.doc());
        sync(b.doc(), a.doc());

        for c in [&a, &b] {
            let e = c.get(coat.id).unwrap();
            assert_eq!(e.name, "Mara's red coat");
            assert_eq!(e.notes, "needs a double");
        }
    }
}
