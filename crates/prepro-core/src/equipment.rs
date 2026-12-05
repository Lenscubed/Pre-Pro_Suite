//! Equipment lists: the gear each department needs, with quantities,
//! vendors and rental dates. Rows are typed by people; a department can also
//! pull in the elements accepted from the script (say, every prop) as
//! linked rows, so the list starts from the breakdown instead of a blank page.
//! Rows live in the catalog document, one Y.Map of fields each.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::{Map, Transact};

use crate::error::{Error, Result};
use crate::people::{get, read, write};
use crate::workspace::Workspace;

const EQUIPMENT: &str = "equipment";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquipmentItem {
    pub id: Uuid,
    pub department: String,
    pub name: String,
    pub quantity: String,
    /// Who it comes from: a rental house, a store, "Own".
    pub vendor: String,
    /// Rental pickup and return, `YYYY-MM-DD` or empty.
    pub pickup: String,
    pub return_date: String,
    pub cost: String,
    pub notes: String,
    /// The catalog element this row came from, if any.
    pub element: Option<Uuid>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EquipmentPatch {
    pub department: Option<String>,
    pub name: Option<String>,
    pub quantity: Option<String>,
    pub vendor: Option<String>,
    pub pickup: Option<String>,
    pub return_date: Option<String>,
    pub cost: Option<String>,
    pub notes: Option<String>,
}

fn check_date(d: &Option<String>) -> Result<()> {
    match d.as_deref().map(str::trim) {
        Some(s) if !s.is_empty() && chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_err() => {
            Err(Error::Invalid(format!(
                "\"{s}\" is not a date (use YYYY-MM-DD)"
            )))
        }
        _ => Ok(()),
    }
}

impl Workspace {
    /// Every row, by department then name.
    pub fn equipment(&self) -> Vec<EquipmentItem> {
        let doc = self.catalog.doc();
        let map = doc.get_or_insert_map(EQUIPMENT);
        let txn = doc.transact();
        let mut out: Vec<EquipmentItem> = map
            .keys(&txn)
            .filter_map(|k| {
                let id = Uuid::parse_str(k).ok()?;
                let f = read(&txn, &map, k);
                Some(EquipmentItem {
                    id,
                    department: get(&f, "department"),
                    name: get(&f, "name"),
                    quantity: get(&f, "quantity"),
                    vendor: get(&f, "vendor"),
                    pickup: get(&f, "pickup"),
                    return_date: get(&f, "return_date"),
                    cost: get(&f, "cost"),
                    notes: get(&f, "notes"),
                    element: Uuid::parse_str(&get(&f, "element")).ok(),
                })
            })
            .collect();
        out.sort_by_key(|e| (e.department.to_lowercase(), e.name.to_lowercase(), e.id));
        out
    }

    fn save_equipment(
        &mut self,
        id: Uuid,
        p: &EquipmentPatch,
        element: Option<Uuid>,
    ) -> Result<()> {
        check_date(&p.pickup)?;
        check_date(&p.return_date)?;
        let doc = self.catalog.doc();
        let map = doc.get_or_insert_map(EQUIPMENT);
        let element = element.map(|e| e.to_string());
        write(
            doc,
            &map,
            &id.to_string(),
            &[
                ("department", &p.department),
                ("name", &p.name),
                ("quantity", &p.quantity),
                ("vendor", &p.vendor),
                ("pickup", &p.pickup),
                ("return_date", &p.return_date),
                ("cost", &p.cost),
                ("notes", &p.notes),
                ("element", &element),
            ],
        );
        Ok(())
    }

    pub fn add_equipment(&mut self, p: &EquipmentPatch) -> Result<Vec<EquipmentItem>> {
        if p.name.as_deref().is_none_or(|n| n.trim().is_empty()) {
            return Err(Error::Invalid("an equipment row needs a name".into()));
        }
        self.save_equipment(Uuid::new_v4(), p, None)?;
        self.persist_catalog()?;
        Ok(self.equipment())
    }

    pub fn update_equipment(&mut self, id: Uuid, p: &EquipmentPatch) -> Result<Vec<EquipmentItem>> {
        if !self.equipment().iter().any(|e| e.id == id) {
            return Err(Error::Invalid(format!("no equipment row with id {id}")));
        }
        if p.name.as_deref().is_some_and(|n| n.trim().is_empty()) {
            return Err(Error::Invalid("an equipment row needs a name".into()));
        }
        self.save_equipment(id, p, None)?;
        self.persist_catalog()?;
        Ok(self.equipment())
    }

    pub fn remove_equipment(&mut self, id: Uuid) -> Result<Vec<EquipmentItem>> {
        let doc = self.catalog.doc();
        let map = doc.get_or_insert_map(EQUIPMENT);
        map.remove(&mut doc.transact_mut(), &id.to_string());
        self.persist_catalog()?;
        Ok(self.equipment())
    }

    /// Adds a row under `department` for every element of `category` that
    /// isn't on the list yet. Returns the list and how many rows were added.
    pub fn equipment_from_breakdown(
        &mut self,
        category: &str,
        department: &str,
    ) -> Result<(Vec<EquipmentItem>, usize)> {
        self.check_category_pub(category)?;
        let linked: HashSet<Uuid> = self.equipment().iter().filter_map(|e| e.element).collect();
        let elements: Vec<_> = self
            .catalog
            .elements()
            .into_iter()
            .filter(|e| e.category == category && !linked.contains(&e.id))
            .collect();
        for e in &elements {
            let p = EquipmentPatch {
                department: Some(department.to_owned()),
                name: Some(e.name.clone()),
                quantity: Some("1".into()),
                notes: (!e.notes.is_empty()).then(|| e.notes.clone()),
                ..Default::default()
            };
            self.save_equipment(Uuid::new_v4(), &p, Some(e.id))?;
        }
        self.persist_catalog()?;
        Ok((self.equipment(), elements.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_and_breakdown_import() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "T").unwrap();
        ws.add_element("props", "Old revolver", "rubber").unwrap();
        ws.add_element("props", "Teapot", "").unwrap();
        ws.add_element("wardrobe", "Red coat", "").unwrap();
        let p = EquipmentPatch {
            department: Some("Camera".into()),
            name: Some("Tripod".into()),
            ..Default::default()
        };
        let list = ws.add_equipment(&p).unwrap();
        assert_eq!(list.len(), 1);
        assert!(ws.add_equipment(&EquipmentPatch::default()).is_err());
        let bad = EquipmentPatch {
            pickup: Some("Friday".into()),
            ..Default::default()
        };
        assert!(ws.update_equipment(list[0].id, &bad).is_err());

        let (list, added) = ws.equipment_from_breakdown("props", "Art").unwrap();
        assert_eq!(added, 2);
        assert_eq!(list.iter().filter(|e| e.department == "Art").count(), 2);
        let revolver = list.iter().find(|e| e.name == "Old revolver").unwrap();
        assert_eq!(revolver.notes, "rubber");
        assert!(revolver.element.is_some());
        // Running it again adds nothing.
        assert_eq!(ws.equipment_from_breakdown("props", "Art").unwrap().1, 0);

        let list = ws
            .update_equipment(
                revolver.id,
                &EquipmentPatch {
                    vendor: Some("Prop house".into()),
                    pickup: Some("2027-01-02".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        let r = list.iter().find(|e| e.id == revolver.id).unwrap();
        assert_eq!(
            (r.vendor.as_str(), r.pickup.as_str()),
            ("Prop house", "2027-01-02")
        );
        assert!(r.element.is_some(), "an edit keeps the link");
        let list = ws.remove_equipment(revolver.id).unwrap();
        assert_eq!(list.len(), 2);
    }
}
