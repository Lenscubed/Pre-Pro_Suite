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
/// Breakdown elements whose rows someone deleted, so filling from the
/// breakdown doesn't bring them back.
const DISMISSED: &str = "equipment_dismissed";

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
    /// Equipment costs (pro tool): the rental rate as typed, such as "45"
    /// or "$45.00", and what it's per: "day", "week" or "flat".
    pub rate: String,
    pub rate_per: String,
    /// Days it's needed: pickup to return, or the whole shoot when those
    /// aren't set. `None` when there's nothing to count from.
    pub days: Option<u32>,
    /// Rate × quantity × days (or weeks), in cents. Without a rate, the
    /// cost column if it's a number. `None` when neither gives a number.
    pub total_cents: Option<i64>,
}

/// Reads money as people type it: "45", "$45.50", "1,200", "€ 30".
pub fn parse_money(s: &str) -> Option<i64> {
    let cleaned: String = s
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if cleaned.is_empty() {
        return None;
    }
    let (whole, frac) = cleaned.split_once('.').unwrap_or((&cleaned, ""));
    let whole: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let frac = format!("{:0<2}", &frac[..frac.len().min(2)]);
    Some(whole * 100 + frac.parse::<i64>().ok()?)
}

/// Total cost for one row, in cents.
fn row_total(rate: &str, per: &str, quantity: &str, cost: &str, days: Option<u32>) -> Option<i64> {
    let Some(rate) = parse_money(rate) else {
        return parse_money(cost);
    };
    let qty = quantity
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|q| *q > 0)
        .unwrap_or(1);
    let units = match per {
        "flat" => 1,
        "week" => i64::from(days?.div_ceil(7)),
        _ => i64::from(days?),
    };
    Some(rate * qty * units)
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
    #[serde(default)]
    pub rate: Option<String>,
    #[serde(default)]
    pub rate_per: Option<String>,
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
                    rate: get(&f, "rate"),
                    rate_per: match get(&f, "rate_per").as_str() {
                        "week" => "week".into(),
                        "flat" => "flat".into(),
                        _ => "day".into(),
                    },
                    days: None,
                    total_cents: None,
                })
            })
            .collect();
        let shoot_days = self.board().days.len() as u32;
        for e in &mut out {
            let rental = match (
                chrono::NaiveDate::parse_from_str(&e.pickup, "%Y-%m-%d"),
                chrono::NaiveDate::parse_from_str(&e.return_date, "%Y-%m-%d"),
            ) {
                (Ok(a), Ok(b)) if b >= a => Some((b - a).num_days() as u32 + 1),
                _ => None,
            };
            e.days = rental.or((shoot_days > 0).then_some(shoot_days));
            e.total_cents = row_total(&e.rate, &e.rate_per, &e.quantity, &e.cost, e.days);
        }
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
        if let Some(per) = p.rate_per.as_deref()
            && !matches!(per, "day" | "week" | "flat")
        {
            return Err(Error::Invalid(format!(
                "a rate is per day, week, or flat, not \"{per}\""
            )));
        }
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
                ("rate", &p.rate),
                ("rate_per", &p.rate_per),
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
        let element = self
            .equipment()
            .into_iter()
            .find(|e| e.id == id)
            .and_then(|e| e.element);
        self.save_equipment(id, p, element)?;
        self.persist_catalog()?;
        // A row from the breakdown is that tag: renaming it renames the tag.
        if let (Some(el), Some(name)) = (element, p.name.as_deref())
            && self
                .catalog
                .elements()
                .iter()
                .any(|e| e.id == el && e.name != name.trim())
        {
            self.update_element(
                el,
                &crate::catalog::ElementPatch {
                    name: Some(name.trim().to_owned()),
                    ..Default::default()
                },
            )?;
        }
        Ok(self.equipment())
    }

    pub fn remove_equipment(&mut self, id: Uuid) -> Result<Vec<EquipmentItem>> {
        let item = self.equipment().into_iter().find(|e| e.id == id);
        let element = item.as_ref().and_then(|e| e.element);
        let doc = self.catalog.doc();
        let map = doc.get_or_insert_map(EQUIPMENT);
        let dismissed = doc.get_or_insert_map(DISMISSED);
        let mut txn = doc.transact_mut();
        map.remove(&mut txn, &id.to_string());
        if let Some(el) = element {
            dismissed.insert(&mut txn, el.to_string(), true);
        }
        drop(txn);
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
        let mut linked: HashSet<Uuid> = self.equipment().iter().filter_map(|e| e.element).collect();
        {
            let doc = self.catalog.doc();
            let dismissed = doc.get_or_insert_map(DISMISSED);
            let txn = doc.transact();
            linked.extend(dismissed.keys(&txn).filter_map(|k| Uuid::parse_str(k).ok()));
        }
        let elements: Vec<_> = self
            .catalog
            .elements()
            .into_iter()
            .filter(|e| e.category == category && !linked.contains(&e.id) && !e.in_post)
            .collect();
        if elements.is_empty() {
            // Nothing new: no write, no reindex, nothing to sync. (The
            // Equipment page asks on every open; writing anyway froze the
            // app while sharing, as each call rebuilt the index.)
            return Ok((self.equipment(), 0));
        }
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
    fn money_and_totals() {
        assert_eq!(parse_money("45"), Some(4500));
        assert_eq!(parse_money("$1,200.5"), Some(120050));
        assert_eq!(parse_money("€ 30.999"), Some(3099));
        assert_eq!(parse_money("free"), None);
        assert_eq!(row_total("45", "day", "2", "", Some(3)), Some(27000));
        assert_eq!(row_total("100", "week", "", "", Some(8)), Some(20000));
        assert_eq!(row_total("100", "flat", "3", "", None), Some(30000));
        assert_eq!(row_total("100", "day", "1", "", None), None);
        assert_eq!(row_total("", "day", "1", "$80", None), Some(8000));
    }

    #[test]
    fn breakdown_rows_stay_deleted_and_rename_their_tag() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "T").unwrap();
        let lamp = ws.add_element("props", "Lamp", "").unwrap();
        ws.add_element("props", "Rope", "").unwrap();
        let (list, added) = ws.equipment_from_breakdown("props", "Art").unwrap();
        assert_eq!(added, 2);
        let row = list.iter().find(|e| e.element == Some(lamp.id)).unwrap().id;
        ws.update_equipment(
            row,
            &EquipmentPatch {
                name: Some("Desk lamp".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            ws.catalog
                .elements()
                .iter()
                .any(|e| e.id == lamp.id && e.name == "Desk lamp")
        );
        ws.remove_equipment(row).unwrap();
        assert_eq!(ws.equipment_from_breakdown("props", "Art").unwrap().1, 0);
    }

    #[test]
    fn rental_days_come_from_dates_or_the_shoot() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "T").unwrap();
        let list = ws
            .add_equipment(&EquipmentPatch {
                name: Some("Dolly".into()),
                rate: Some("50".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!((list[0].days, list[0].total_cents), (None, None));
        ws.add_shoot_day("2027-01-04").unwrap();
        ws.add_shoot_day("2027-01-05").unwrap();
        let list = ws.equipment();
        assert_eq!((list[0].days, list[0].total_cents), (Some(2), Some(10000)));
        let p = EquipmentPatch {
            pickup: Some("2027-01-03".into()),
            return_date: Some("2027-01-06".into()),
            ..Default::default()
        };
        let list = ws.update_equipment(list[0].id, &p).unwrap();
        assert_eq!((list[0].days, list[0].total_cents), (Some(4), Some(20000)));
        let bad = EquipmentPatch {
            rate_per: Some("hour".into()),
            ..Default::default()
        };
        assert!(ws.update_equipment(list[0].id, &bad).is_err());
    }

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
