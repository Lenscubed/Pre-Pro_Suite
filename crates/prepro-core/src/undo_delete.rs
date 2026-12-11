//! "Undo" for the last delete on a list page (a crew member, an equipment
//! row, a shot). The removed record's fields are kept in memory only, just
//! long enough to put it back with the same id, so links to it still work.
//! Full undo for every page comes later; this covers a slip of the mouse.

use uuid::Uuid;
use yrs::{Array, Map, Transact};

use crate::error::{Error, Result};
use crate::people::{Fields, read, write};
use crate::workspace::Workspace;

/// What the last delete took away.
#[derive(Debug, Clone)]
pub(crate) struct Removed {
    /// The catalog map it lived in, and its key there.
    pub map: &'static str,
    pub key: String,
    pub fields: Fields,
    /// For a shot: its scene's order list and where it sat.
    pub order: Option<(&'static str, String, u32)>,
    /// For a breakdown equipment row: the element it was dismissed for.
    pub undismiss: Option<(&'static str, String)>,
    /// What the undo note says ("Ana", "Shot 3B").
    pub label: String,
}

impl Workspace {
    /// Reads a record before it's deleted, so the delete can be undone.
    pub(crate) fn remember_removed(
        &mut self,
        map: &'static str,
        id: Uuid,
        label: String,
    ) -> &mut Removed {
        let key = id.to_string();
        let fields = {
            let doc = self.catalog.doc();
            let m = doc.get_or_insert_map(map);
            let txn = doc.transact();
            read(&txn, &m, &key)
        };
        self.last_removed.insert(Removed {
            map,
            key,
            fields,
            order: None,
            undismiss: None,
            label,
        })
    }

    /// What "Undo" would bring back, if anything.
    pub fn removed_label(&self) -> Option<String> {
        self.last_removed.as_ref().map(|r| r.label.clone())
    }

    /// Puts the last deleted record back, with its id and place.
    pub fn undo_remove(&mut self) -> Result<String> {
        let r = self
            .last_removed
            .take()
            .ok_or_else(|| Error::Invalid("there's nothing to undo".into()))?;
        let doc = self.catalog.doc();
        let map = doc.get_or_insert_map(r.map);
        let fields: Vec<(&str, Option<String>)> = r
            .fields
            .iter()
            .map(|(k, v)| (k.as_str(), Some(v.clone())))
            .collect();
        let refs: Vec<(&str, &Option<String>)> = fields.iter().map(|(k, v)| (*k, v)).collect();
        write(doc, &map, &r.key, &refs);
        if let Some((order, sid, at)) = &r.order {
            let order = doc.get_or_insert_map(*order);
            let mut txn = doc.transact_mut();
            let arr = match order.get(&txn, sid) {
                Some(yrs::Out::YArray(a)) => a,
                _ => order.insert(&mut txn, sid.as_str(), yrs::ArrayPrelim::default()),
            };
            let len = arr.len(&txn);
            arr.insert(&mut txn, (*at).min(len), r.key.clone());
        }
        if let Some((dismissed, element)) = &r.undismiss {
            let m = doc.get_or_insert_map(*dismissed);
            m.remove(&mut doc.transact_mut(), element);
        }
        self.persist_catalog()?;
        Ok(r.label)
    }
}

#[cfg(test)]
mod tests {
    use crate::people::CrewPatch;
    use crate::shots::ShotPatch;
    use crate::workspace::Workspace;

    #[test]
    fn deletes_come_back_with_their_id_and_place() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "P").unwrap();
        assert!(ws.undo_remove().is_err(), "nothing to undo yet");

        let crew = ws
            .add_crew(&CrewPatch {
                name: Some("Ana".into()),
                role: Some("Gaffer".into()),
                ..Default::default()
            })
            .unwrap();
        let id = crew[0].id;
        ws.remove_crew(id).unwrap();
        assert!(ws.crew().is_empty());
        assert_eq!(ws.undo_remove().unwrap(), "Ana");
        let back = ws.crew();
        assert_eq!((back[0].id, back[0].role.as_str()), (id, "Gaffer"));

        ws.import_script("INT. KITCHEN - DAY\n\nHi.\n", "s")
            .unwrap();
        let sid = ws.all_strips()[0].sid.clone();
        for size in ["WS", "MS", "CU"] {
            ws.add_shot(
                &sid,
                &ShotPatch {
                    size: Some(size.into()),
                    ..Default::default()
                },
            )
            .unwrap();
        }
        let middle = ws.shot_list()[0].shots[1].id;
        ws.remove_shot(middle).unwrap();
        assert_eq!(ws.removed_label().as_deref(), Some("Shot 1B"));
        ws.undo_remove().unwrap();
        let shots = &ws.shot_list()[0].shots;
        assert_eq!(shots[1].id, middle, "back in the middle");
        assert_eq!(shots[1].size, "MS");
    }
}
