//! Script revisions, the way productions track changes once a script goes
//! out to the crew: each new round of changes gets the next paper color
//! (blue, then pink, yellow and so on), and every changed paragraph is
//! starred in the margin in that color so people can see what's new.
//!
//! The list of revisions lives in the script document. The editor marks a
//! paragraph with the current revision (a `rev` attribute) when someone
//! changes its words; the app never changes the words itself. Scene
//! numbers are already locked: new scenes become 12A, 12B.

use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::types::ToJson;
use yrs::{Any, Array, ArrayRef, Doc, MapPrelim, Transact};

use crate::error::Result;
use crate::project::DocumentKind;
use crate::workspace::Workspace;

const REVISIONS: &str = "revisions";

/// Standard revision colors after the original white draft, in order.
const COLORS: [(&str, &str); 9] = [
    ("Blue", "#5b8def"),
    ("Pink", "#f08cba"),
    ("Yellow", "#e6c300"),
    ("Green", "#46a758"),
    ("Goldenrod", "#daa520"),
    ("Buff", "#d8b47a"),
    ("Salmon", "#fa8072"),
    ("Cherry", "#d2042d"),
    ("Double white", "#9a9a9a"),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revision {
    pub id: String,
    /// "Blue", "Pink" and so on.
    pub name: String,
    /// A color to star changes with, as `#rrggbb`.
    pub color: String,
    /// `YYYY-MM-DD` the revision was started.
    pub started: String,
    /// A copy of the script from just before it started is kept, so
    /// cancelling it can put the words back.
    #[serde(default)]
    pub can_revert: bool,
}

/// The color for the revision after `count` earlier ones. After double
/// white the cycle repeats as "Double blue", then "Triple ..." and so on.
fn color_for(count: usize) -> (String, String) {
    let (name, color) = COLORS[count % COLORS.len()];
    let round = count / COLORS.len();
    let name = match round {
        0 => name.to_owned(),
        1 if name != "Double white" => format!("Double {}", name.to_lowercase()),
        1 => "Triple white".to_owned(),
        n => format!("{} {}", ordinal(n + 1), name.to_lowercase()),
    };
    (name, color.to_owned())
}

fn ordinal(n: usize) -> String {
    match n {
        2 => "Double".into(),
        3 => "Triple".into(),
        n => format!("Revision {n},"),
    }
}

fn list(doc: &Doc) -> ArrayRef {
    doc.get_or_insert_array(REVISIONS)
}

/// Revisions started on this script, oldest first. Empty means it's still
/// the original white draft.
pub fn revisions(doc: &Doc) -> Vec<Revision> {
    let arr = list(doc);
    let txn = doc.transact();
    arr.iter(&txn)
        .filter_map(|v| match v.to_json(&txn) {
            Any::Map(m) => {
                let s = |k: &str| match m.get(k) {
                    Some(Any::String(s)) => s.to_string(),
                    _ => String::new(),
                };
                (!s("id").is_empty()).then(|| Revision {
                    id: s("id"),
                    name: s("name"),
                    color: s("color"),
                    started: s("started"),
                    can_revert: !s("before").is_empty(),
                })
            }
            _ => None,
        })
        .collect()
}

impl Workspace {
    pub fn revisions(&self, script: Uuid) -> Result<Vec<Revision>> {
        Ok(revisions(self.script_doc(script)?))
    }

    /// Starts the next revision color. Changes people make from now on are
    /// starred in it.
    /// Starts the next revision. `before` is the editor's copy of the script
    /// right now (its own JSON), kept so cancelling can put the words back.
    pub fn start_revision(
        &mut self,
        script: Uuid,
        before: Option<String>,
    ) -> Result<Vec<Revision>> {
        self.require(DocumentKind::Script)?;
        let doc = self.script_doc(script)?;
        let arr = list(doc);
        let (name, color) = color_for(arr.len(&doc.transact()) as usize);
        {
            let mut txn = doc.transact_mut();
            let len = arr.len(&txn);
            arr.insert(
                &mut txn,
                len,
                MapPrelim::from_iter([
                    ("id", Any::from(Uuid::new_v4().to_string())),
                    ("name", Any::from(name)),
                    ("color", Any::from(color)),
                    (
                        "started",
                        Any::from(Utc::now().format("%Y-%m-%d").to_string()),
                    ),
                    ("before", Any::from(before.unwrap_or_default())),
                ]),
            );
        }
        self.save_script_pub(script)?;
        self.revisions(script)
    }

    /// The editor's copy of the script from before the newest revision, if
    /// one was kept.
    pub fn revision_before(&self, script: Uuid) -> Result<Option<String>> {
        let doc = self.script_doc(script)?;
        let arr = list(doc);
        let txn = doc.transact();
        let Some(last) = arr.len(&txn).checked_sub(1).and_then(|i| arr.get(&txn, i)) else {
            return Ok(None);
        };
        Ok(match last.to_json(&txn) {
            Any::Map(m) => match m.get("before") {
                Some(Any::String(s)) if !s.is_empty() => Some(s.to_string()),
                _ => None,
            },
            _ => None,
        })
    }

    /// Takes back the newest revision, for one started by mistake. The words
    /// stay as they are; the editor clears that revision's stars first.
    pub fn cancel_revision(&mut self, script: Uuid) -> Result<Vec<Revision>> {
        self.require(DocumentKind::Script)?;
        let doc = self.script_doc(script)?;
        let arr = list(doc);
        let Some(last) = revisions(doc).pop() else {
            return Ok(Vec::new());
        };
        let frag = doc.get_or_insert_xml_fragment(crate::script::FRAGMENT);
        {
            use yrs::{Xml, XmlFragment};
            let mut txn = doc.transact_mut();
            let starred: Vec<yrs::XmlElementRef> = frag
                .children(&txn)
                .filter_map(|c| match c {
                    yrs::XmlOut::Element(el)
                        if el.get_attribute(&txn, "rev").map(|v| v.to_string(&txn))
                            == Some(last.id.clone()) =>
                    {
                        Some(el)
                    }
                    _ => None,
                })
                .collect();
            for el in starred {
                el.remove_attribute(&mut txn, &"rev");
            }
            let len = arr.len(&txn);
            arr.remove(&mut txn, len - 1);
        }
        self.save_script_pub(script)?;
        self.revisions(script)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_follow_the_industry_order() {
        let names: Vec<String> = (0..11).map(|i| color_for(i).0).collect();
        assert_eq!(
            names[..9],
            [
                "Blue",
                "Pink",
                "Yellow",
                "Green",
                "Goldenrod",
                "Buff",
                "Salmon",
                "Cherry",
                "Double white"
            ]
        );
        assert_eq!(names[9], "Double blue");
        assert_eq!(names[10], "Double pink");
    }

    #[test]
    fn start_revisions_and_see_changed_scenes() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "X").unwrap();
        let r = ws
            .import_script(
                "INT. KITCHEN - NIGHT\n\nRain.\n\nEXT. ROAD - DAY\n\nSun.\n",
                "s",
            )
            .unwrap();
        let id = r.document.id;
        assert!(ws.revisions(id).unwrap().is_empty());
        let revs = ws.start_revision(id, None).unwrap();
        assert_eq!(revs[0].name, "Blue");
        assert!(!revs[0].can_revert);
        let revs = ws
            .start_revision(id, Some("{\"type\":\"doc\"}".into()))
            .unwrap();
        assert_eq!(revs[1].name, "Pink");
        assert!(revs[1].can_revert);
        assert_eq!(
            ws.revision_before(id).unwrap().as_deref(),
            Some("{\"type\":\"doc\"}")
        );

        // The editor marks the second scene's action as changed in pink.
        {
            use yrs::{Xml, XmlFragment};
            let doc = ws.script_doc(id).unwrap();
            let frag = doc.get_or_insert_xml_fragment(crate::script::FRAGMENT);
            let mut txn = doc.transact_mut();
            if let Some(yrs::XmlOut::Element(el)) = frag.get(&txn, 3) {
                el.insert_attribute(&mut txn, "rev", revs[1].id.as_str());
            }
        }
        let scenes = ws.scenes(id).unwrap();
        assert!(scenes[0].revised.is_empty());
        assert_eq!(scenes[1].revised, [revs[1].id.clone()]);

        // Survives reopening.
        drop(ws);
        let mut ws = Workspace::open(dir.path().join("p")).unwrap();
        assert_eq!(ws.revisions(id).unwrap().len(), 2);

        // Cancelling the pink revision drops it and its stars, not the words.
        let revs = ws.cancel_revision(id).unwrap();
        assert_eq!(revs.len(), 1);
        assert_eq!(revs[0].name, "Blue");
        let scenes = ws.scenes(id).unwrap();
        assert!(scenes[1].revised.is_empty());
        assert!(scenes[1].heading.contains("ROAD"));
    }
}
