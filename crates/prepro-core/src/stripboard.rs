//! The stripboard: shoot days, each an ordered list of strips.
//!
//! A strip is a scene (by its stable `sid`) or a banner a person typed, such
//! as "Company move" or "Lunch". Scenes not on any day are unscheduled. Days
//! are nested Y.Maps in a Y.Array, so two people can edit different days at
//! once. A move is a delete plus an insert; if two people move the same scene
//! at once it can land twice, so reads keep only its first appearance.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::types::ToJson;
use yrs::{
    Any, Array, ArrayPrelim, ArrayRef, Doc, Map, MapPrelim, MapRef, Out, ReadTxn, Transact,
    TransactionMut,
};

use crate::error::{Error, Result};

const DAYS: &str = "days";
const SCENE: &str = "s:";
const BANNER: &str = "b:";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Strip {
    Scene { sid: String },
    Banner { text: String },
}

impl Strip {
    fn encode(&self) -> String {
        match self {
            Strip::Scene { sid } => format!("{SCENE}{sid}"),
            Strip::Banner { text } => format!("{BANNER}{text}"),
        }
    }

    fn decode(s: &str) -> Option<Self> {
        if let Some(sid) = s.strip_prefix(SCENE) {
            Some(Strip::Scene {
                sid: sid.to_owned(),
            })
        } else {
            s.strip_prefix(BANNER)
                .map(|t| Strip::Banner { text: t.to_owned() })
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShootDay {
    pub id: Uuid,
    /// `YYYY-MM-DD`, or empty while the date isn't set.
    pub date: String,
    pub notes: String,
    pub strips: Vec<Strip>,
    /// Shot by the second unit (a smaller crew filming other scenes at the
    /// same time), a pro tool.
    #[serde(default)]
    pub second_unit: bool,
}

/// Fields to change on a day; `None` leaves a field as it is.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DayPatch {
    pub date: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub second_unit: Option<bool>,
}

pub struct Stripboard {
    doc: Doc,
    days: ArrayRef,
}

impl Stripboard {
    pub fn new(doc: Doc) -> Self {
        let days = doc.get_or_insert_array(DAYS);
        Self { doc, days }
    }

    pub fn doc(&self) -> &Doc {
        &self.doc
    }

    /// Every day in shooting order. A scene appears at most once.
    pub fn days(&self) -> Vec<ShootDay> {
        let txn = self.doc.transact();
        let mut seen = HashSet::new();
        self.days
            .iter(&txn)
            .filter_map(|v| match v {
                Out::YMap(m) => read_day(&txn, &m),
                _ => None,
            })
            .map(|mut d| {
                d.strips.retain(|s| match s {
                    Strip::Scene { sid } => seen.insert(sid.clone()),
                    Strip::Banner { .. } => true,
                });
                d
            })
            .collect()
    }

    /// Adds an empty day at the end.
    pub fn add_day(&self, date: &str) -> Result<ShootDay> {
        let date = clean_date(date)?;
        let id = Uuid::new_v4();
        let mut txn = self.doc.transact_mut();
        let len = self.days.len(&txn);
        let day = self.days.insert(
            &mut txn,
            len,
            MapPrelim::from_iter([
                ("id", Any::from(id.to_string())),
                ("date", Any::from(date.as_str())),
                ("notes", Any::from("")),
            ]),
        );
        day.insert(&mut txn, "strips", ArrayPrelim::default());
        Ok(ShootDay {
            id,
            date,
            notes: String::new(),
            strips: Vec::new(),
            second_unit: false,
        })
    }

    /// Replaces every day with these, in one change (switching schedule
    /// versions). Days keep their ids, so call sheets stay attached.
    pub fn replace_days(&self, days: &[ShootDay]) -> Result<()> {
        for d in days {
            clean_date(&d.date)?;
        }
        let mut txn = self.doc.transact_mut();
        let len = self.days.len(&txn);
        self.days.remove_range(&mut txn, 0, len);
        for (i, d) in days.iter().enumerate() {
            let day = self.days.insert(
                &mut txn,
                i as u32,
                MapPrelim::from_iter([
                    ("id", Any::from(d.id.to_string())),
                    ("date", Any::from(d.date.as_str())),
                    ("notes", Any::from(d.notes.as_str())),
                    ("unit", Any::from(if d.second_unit { "2" } else { "" })),
                ]),
            );
            let strips = day.insert(&mut txn, "strips", ArrayPrelim::default());
            for (j, s) in d.strips.iter().enumerate() {
                strips.insert(&mut txn, j as u32, s.encode());
            }
        }
        Ok(())
    }

    pub fn update_day(&self, id: Uuid, patch: &DayPatch) -> Result<()> {
        let date = patch.date.as_deref().map(clean_date).transpose()?;
        let mut txn = self.doc.transact_mut();
        let (_, day) = find_day(&txn, &self.days, id)?;
        if let Some(d) = date {
            day.insert(&mut txn, "date", d);
        }
        if let Some(n) = &patch.notes {
            day.insert(&mut txn, "notes", n.trim());
        }
        if let Some(u) = patch.second_unit {
            day.insert(&mut txn, "unit", if u { "2" } else { "" });
        }
        Ok(())
    }

    /// Removes a day; its scenes go back to unscheduled.
    pub fn remove_day(&self, id: Uuid) -> Result<()> {
        let mut txn = self.doc.transact_mut();
        let (i, _) = find_day(&txn, &self.days, id)?;
        self.days.remove(&mut txn, i);
        Ok(())
    }

    /// Moves a day to position `to` (clamped). Yjs arrays have no move, so
    /// the day is copied to its new place and the old one removed.
    pub fn move_day(&self, id: Uuid, to: u32) -> Result<()> {
        let mut txn = self.doc.transact_mut();
        let (from, m) = find_day(&txn, &self.days, id)?;
        let len = self.days.len(&txn);
        let to = to.min(len - 1);
        if from == to {
            return Ok(());
        }
        let day = read_day(&txn, &m).ok_or_else(|| Error::Invalid("that day is damaged".into()))?;
        let raw: Vec<String> = match m.get(&txn, "strips") {
            Some(Out::YArray(a)) => a
                .iter(&txn)
                .filter_map(|v| match v {
                    Out::Any(Any::String(s)) => Some(s.to_string()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        self.days.remove(&mut txn, from);
        let copy = self.days.insert(
            &mut txn,
            to,
            MapPrelim::from_iter([
                ("id", Any::from(day.id.to_string())),
                ("date", Any::from(day.date)),
                ("notes", Any::from(day.notes)),
            ]),
        );
        copy.insert(
            &mut txn,
            "strips",
            ArrayPrelim::from(raw.into_iter().map(Any::from).collect::<Vec<_>>()),
        );
        Ok(())
    }

    /// Puts a scene on `day` at `index` (clamped), taking it off wherever it
    /// was. `day: None` unschedules it.
    pub fn move_scene(&self, sid: &str, day: Option<Uuid>, index: u32) -> Result<()> {
        let mut txn = self.doc.transact_mut();
        let target = day
            .map(|id| find_day(&txn, &self.days, id).map(|(_, m)| strips_of(&mut txn, &m)))
            .transpose()?;
        let wanted = Strip::Scene {
            sid: sid.to_owned(),
        }
        .encode();
        let mut index = index;
        // Take it off every day (more than one if a concurrent move duplicated it).
        let all: Vec<MapRef> = self
            .days
            .iter(&txn)
            .filter_map(|v| match v {
                Out::YMap(m) => Some(m),
                _ => None,
            })
            .collect();
        for m in all {
            let strips = strips_of(&mut txn, &m);
            let positions: Vec<u32> = strips
                .iter(&txn)
                .enumerate()
                .filter(|(_, v)| matches!(v, Out::Any(Any::String(s)) if **s == *wanted))
                .map(|(i, _)| i as u32)
                .collect();
            for &p in positions.iter().rev() {
                // Moving down within the same day: removal shifts the target.
                if target.as_ref().is_some_and(|t| t == &strips) && p < index {
                    index -= 1;
                }
                strips.remove(&mut txn, p);
            }
        }
        if let Some(strips) = target {
            let len = strips.len(&txn);
            strips.insert(&mut txn, index.min(len), wanted);
        }
        Ok(())
    }

    /// Adds a typed strip, such as "Company move", to a day.
    pub fn add_banner(&self, day: Uuid, index: u32, text: &str) -> Result<()> {
        let text = text.trim();
        if text.is_empty() {
            return Err(Error::Invalid("a banner needs some text".into()));
        }
        let mut txn = self.doc.transact_mut();
        let (_, m) = find_day(&txn, &self.days, day)?;
        let strips = strips_of(&mut txn, &m);
        let len = strips.len(&txn);
        strips.insert(
            &mut txn,
            index.min(len),
            Strip::Banner {
                text: text.to_owned(),
            }
            .encode(),
        );
        Ok(())
    }

    /// Moves the banner at `from` on one day to `to` on another (or the same) day.
    /// `to` counts positions before the move, like dropping between strips.
    pub fn move_banner(&self, from_day: Uuid, from: u32, to_day: Uuid, to: u32) -> Result<()> {
        let mut txn = self.doc.transact_mut();
        let (_, a) = find_day(&txn, &self.days, from_day)?;
        let (_, b) = find_day(&txn, &self.days, to_day)?;
        let source = strips_of(&mut txn, &a);
        let text = match source.get(&txn, from) {
            Some(Out::Any(Any::String(s))) if s.starts_with(BANNER) => s.to_string(),
            _ => return Err(Error::Invalid("there is no banner there".into())),
        };
        source.remove(&mut txn, from);
        let target = strips_of(&mut txn, &b);
        let mut to = to;
        if from_day == to_day && from < to {
            to -= 1;
        }
        let len = target.len(&txn);
        target.insert(&mut txn, to.min(len), text);
        Ok(())
    }

    /// Removes the strip at `index` of a day if it is a banner.
    pub fn remove_banner(&self, day: Uuid, index: u32) -> Result<()> {
        let mut txn = self.doc.transact_mut();
        let (_, m) = find_day(&txn, &self.days, day)?;
        let strips = strips_of(&mut txn, &m);
        match strips.get(&txn, index) {
            Some(Out::Any(Any::String(s))) if s.starts_with(BANNER) => {
                strips.remove(&mut txn, index);
                Ok(())
            }
            _ => Err(Error::Invalid("there is no banner there".into())),
        }
    }
}

fn clean_date(date: &str) -> Result<String> {
    let d = date.trim();
    if d.is_empty() || chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok() {
        Ok(d.to_owned())
    } else {
        Err(Error::Invalid(format!(
            "\"{d}\" is not a date (use YYYY-MM-DD)"
        )))
    }
}

fn find_day<T: ReadTxn>(txn: &T, days: &ArrayRef, id: Uuid) -> Result<(u32, MapRef)> {
    let key = id.to_string();
    days.iter(txn)
        .enumerate()
        .find_map(|(i, v)| match v {
            Out::YMap(m) if matches!(m.get(txn, "id"), Some(Out::Any(Any::String(s))) if *s == *key) => {
                Some((i as u32, m))
            }
            _ => None,
        })
        .ok_or_else(|| Error::Invalid(format!("no shoot day with id {id}")))
}

/// The day's strip array, created if a concurrent edit left it missing.
fn strips_of(txn: &mut TransactionMut, day: &MapRef) -> ArrayRef {
    match day.get(txn, "strips") {
        Some(Out::YArray(a)) => a,
        _ => day.insert(txn, "strips", ArrayPrelim::default()),
    }
}

fn read_day<T: ReadTxn>(txn: &T, m: &MapRef) -> Option<ShootDay> {
    let text = |k: &str| match m.get(txn, k).map(|v| v.to_json(txn)) {
        Some(Any::String(s)) => s.to_string(),
        _ => String::new(),
    };
    let id = Uuid::parse_str(&text("id")).ok()?;
    let strips = match m.get(txn, "strips") {
        Some(Out::YArray(a)) => a
            .iter(txn)
            .filter_map(|v| match v {
                Out::Any(Any::String(s)) => Strip::decode(&s),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    Some(ShootDay {
        id,
        date: text("date"),
        notes: text("notes"),
        strips,
        second_unit: text("unit") == "2",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use yrs::Update;
    use yrs::updates::decoder::Decode;

    fn scenes(d: &ShootDay) -> Vec<&str> {
        d.strips
            .iter()
            .map(|s| match s {
                Strip::Scene { sid } => sid.as_str(),
                Strip::Banner { text } => text.as_str(),
            })
            .collect()
    }

    #[test]
    fn schedule_and_move_scenes() {
        let b = Stripboard::new(Doc::new());
        let d1 = b.add_day("2027-01-04").unwrap();
        let d2 = b.add_day("").unwrap();
        for (i, s) in ["a", "b", "c"].iter().enumerate() {
            b.move_scene(s, Some(d1.id), i as u32).unwrap();
        }
        assert_eq!(scenes(&b.days()[0]), ["a", "b", "c"]);
        // Down within the day: "a" goes after "b".
        b.move_scene("a", Some(d1.id), 2).unwrap();
        assert_eq!(scenes(&b.days()[0]), ["b", "a", "c"]);
        // Up within the day.
        b.move_scene("c", Some(d1.id), 0).unwrap();
        assert_eq!(scenes(&b.days()[0]), ["c", "b", "a"]);
        // To another day, then off the board.
        b.move_scene("b", Some(d2.id), 9).unwrap();
        assert_eq!(scenes(&b.days()[0]), ["c", "a"]);
        assert_eq!(scenes(&b.days()[1]), ["b"]);
        b.move_scene("b", None, 0).unwrap();
        assert!(b.days()[1].strips.is_empty());
    }

    #[test]
    fn days_banners_and_dates() {
        let b = Stripboard::new(Doc::new());
        let d1 = b.add_day("").unwrap();
        let d2 = b.add_day("").unwrap();
        b.move_day(d2.id, 0).unwrap();
        assert_eq!(b.days()[0].id, d2.id);
        b.move_day(d2.id, 1).unwrap();
        assert_eq!(b.days()[1].id, d2.id);
        b.add_banner(d1.id, 0, "Company move").unwrap();
        b.move_scene("x", Some(d1.id), 0).unwrap();
        assert_eq!(scenes(&b.days()[0]), ["x", "Company move"]);
        assert!(b.remove_banner(d1.id, 0).is_err());
        b.remove_banner(d1.id, 1).unwrap();
        b.update_day(
            d1.id,
            &DayPatch {
                date: Some("2027-02-01".into()),
                notes: Some(" Night shoot ".into()),
                second_unit: Some(true),
            },
        )
        .unwrap();
        assert_eq!(b.days()[0].date, "2027-02-01");
        assert_eq!(b.days()[0].notes, "Night shoot");
        assert!(b.days()[0].second_unit);
        assert!(
            b.update_day(
                d1.id,
                &DayPatch {
                    date: Some("Feb 1".into()),
                    notes: None,
                    second_unit: None,
                }
            )
            .is_err()
        );
        b.remove_day(d1.id).unwrap();
        assert_eq!(b.days().len(), 1);
    }

    #[test]
    fn concurrent_moves_keep_one_copy() {
        let a = Stripboard::new(Doc::with_client_id(1));
        let d1 = a.add_day("").unwrap();
        let d2 = a.add_day("").unwrap();
        a.move_scene("s", Some(d1.id), 0).unwrap();
        let b = Stripboard::new(Doc::with_client_id(2));
        let sync = |from: &Doc, to: &Doc| {
            let sv = to.transact().state_vector();
            let u = from.transact().encode_state_as_update_v1(&sv);
            to.transact_mut()
                .apply_update(Update::decode_v1(&u).unwrap())
                .unwrap();
        };
        sync(a.doc(), b.doc());
        // Both people move the same scene to day 2 at once.
        a.move_scene("s", Some(d2.id), 0).unwrap();
        b.move_scene("s", Some(d2.id), 0).unwrap();
        sync(a.doc(), b.doc());
        sync(b.doc(), a.doc());
        let count: usize = a.days().iter().map(|d| d.strips.len()).sum();
        assert_eq!(count, 1);
        assert_eq!(a.days(), b.days());
    }
}
