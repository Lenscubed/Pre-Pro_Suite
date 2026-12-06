//! Schedule versions (pro tool): saved copies of the stripboard's days, such
//! as a rain plan, that people can compare with the live schedule and switch
//! to.
//!
//! Versions live in the stripboard document: a map from version id to the
//! saved days as JSON, plus the live schedule's name. Switching swaps the
//! live days with the version's, so nothing is ever thrown away. Days keep
//! their ids, so call sheets and day out of days marks follow them.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::types::ToJson;
use yrs::{Any, Doc, Map, MapRef, Transact};

use crate::board::Board;
use crate::error::{Error, Result};
use crate::stripboard::{ShootDay, Strip};
use crate::workspace::Workspace;

const VERSIONS: &str = "versions";
const SCHEDULE: &str = "schedule";
const DEFAULT_NAME: &str = "Main schedule";

/// What is stored for each saved version.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Saved {
    name: String,
    saved: String,
    days: Vec<ShootDay>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleVersion {
    pub id: Uuid,
    pub name: String,
    /// When it was saved, RFC 3339.
    pub saved: String,
    pub days: u32,
    pub scenes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleVersions {
    /// The name of the live schedule.
    pub current: String,
    /// Saved versions, newest first.
    pub versions: Vec<ScheduleVersion>,
}

/// A scene on a different day (or none) in the other version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneChange {
    pub sid: String,
    pub number: String,
    pub heading: String,
    /// Day number in the live schedule; `None` when not scheduled.
    pub current_day: Option<u32>,
    pub other_day: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleCompare {
    pub current: String,
    pub other: String,
    pub current_days: u32,
    pub other_days: u32,
    /// Last dated day, `YYYY-MM-DD`, or empty.
    pub current_end: String,
    pub other_end: String,
    /// Scenes whose day differs, in script order.
    pub changes: Vec<SceneChange>,
}

fn maps(doc: &Doc) -> (MapRef, MapRef) {
    (
        doc.get_or_insert_map(VERSIONS),
        doc.get_or_insert_map(SCHEDULE),
    )
}

fn read_all(doc: &Doc) -> (String, Vec<(Uuid, Saved)>) {
    let (versions, schedule) = maps(doc);
    let txn = doc.transact();
    let name = match schedule.get(&txn, "name").map(|v| v.to_json(&txn)) {
        Some(Any::String(s)) if !s.trim().is_empty() => s.to_string(),
        _ => DEFAULT_NAME.to_owned(),
    };
    let mut list: Vec<(Uuid, Saved)> = versions
        .iter(&txn)
        .filter_map(|(k, v)| {
            let id = Uuid::parse_str(k).ok()?;
            match v.to_json(&txn) {
                Any::String(s) => serde_json::from_str(&s).ok().map(|s| (id, s)),
                _ => None,
            }
        })
        .collect();
    list.sort_by(|a, b| b.1.saved.cmp(&a.1.saved).then(a.0.cmp(&b.0)));
    (name, list)
}

fn clean_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() {
        return Err(Error::Invalid("give the version a name".into()));
    }
    Ok(n.chars().take(80).collect())
}

fn count_scenes(days: &[ShootDay]) -> u32 {
    days.iter()
        .flat_map(|d| &d.strips)
        .filter(|s| matches!(s, Strip::Scene { .. }))
        .count() as u32
}

/// Scene id to day number (from 1).
fn day_of(days: &[ShootDay]) -> HashMap<&str, u32> {
    let mut map = HashMap::new();
    for (i, d) in days.iter().enumerate() {
        for s in &d.strips {
            if let Strip::Scene { sid } = s {
                map.entry(sid.as_str()).or_insert(i as u32 + 1);
            }
        }
    }
    map
}

fn last_date(days: &[ShootDay]) -> String {
    days.iter()
        .map(|d| d.date.as_str())
        .filter(|d| !d.is_empty())
        .max()
        .unwrap_or_default()
        .to_owned()
}

fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn store(doc: &Doc, id: Uuid, saved: &Saved) -> Result<()> {
    let json = serde_json::to_string(saved).map_err(|e| Error::Invalid(e.to_string()))?;
    let (versions, _) = maps(doc);
    let mut txn = doc.transact_mut();
    versions.insert(&mut txn, id.to_string(), json);
    Ok(())
}

impl Workspace {
    fn live_days(&self) -> Vec<ShootDay> {
        self.stripboard
            .as_ref()
            .map(|(_, b)| b.days())
            .unwrap_or_default()
    }

    pub fn schedule_versions(&self) -> ScheduleVersions {
        let (current, list) = match &self.stripboard {
            Some((_, b)) => read_all(b.doc()),
            None => (DEFAULT_NAME.to_owned(), Vec::new()),
        };
        ScheduleVersions {
            current,
            versions: list
                .into_iter()
                .map(|(id, s)| ScheduleVersion {
                    id,
                    name: s.name,
                    saved: s.saved,
                    days: s.days.len() as u32,
                    scenes: count_scenes(&s.days),
                })
                .collect(),
        }
    }

    /// Saves a copy of the live schedule under a name. The live schedule
    /// stays as it is, so people can keep editing either one later.
    pub fn save_schedule_version(&mut self, name: &str) -> Result<ScheduleVersions> {
        let name = clean_name(name)?;
        let days = self.live_days();
        self.change_board(|b| {
            store(
                b.doc(),
                Uuid::new_v4(),
                &Saved {
                    name,
                    saved: now(),
                    days,
                },
            )
        })?;
        Ok(self.schedule_versions())
    }

    /// Makes a saved version the live schedule. The schedule that was live
    /// takes its place in the list, under its own name.
    pub fn switch_schedule_version(&mut self, id: Uuid) -> Result<Board> {
        let live = self.live_days();
        self.change_board(|b| {
            let (current, list) = read_all(b.doc());
            let (_, other) = list
                .into_iter()
                .find(|(v, _)| *v == id)
                .ok_or_else(|| Error::Invalid(format!("no schedule version with id {id}")))?;
            b.replace_days(&other.days)?;
            store(
                b.doc(),
                id,
                &Saved {
                    name: current,
                    saved: now(),
                    days: live,
                },
            )?;
            let (_, schedule) = maps(b.doc());
            let mut txn = b.doc().transact_mut();
            schedule.insert(&mut txn, "name", other.name);
            Ok(())
        })
    }

    /// Renames a saved version, or the live schedule when `id` is `None`.
    pub fn rename_schedule_version(
        &mut self,
        id: Option<Uuid>,
        name: &str,
    ) -> Result<ScheduleVersions> {
        let name = clean_name(name)?;
        self.change_board(|b| match id {
            None => {
                let (_, schedule) = maps(b.doc());
                let mut txn = b.doc().transact_mut();
                schedule.insert(&mut txn, "name", name);
                Ok(())
            }
            Some(id) => {
                let (_, list) = read_all(b.doc());
                let (_, mut saved) = list
                    .into_iter()
                    .find(|(v, _)| *v == id)
                    .ok_or_else(|| Error::Invalid(format!("no schedule version with id {id}")))?;
                saved.name = name;
                store(b.doc(), id, &saved)
            }
        })?;
        Ok(self.schedule_versions())
    }

    pub fn delete_schedule_version(&mut self, id: Uuid) -> Result<ScheduleVersions> {
        self.change_board(|b| {
            let (versions, _) = maps(b.doc());
            let mut txn = b.doc().transact_mut();
            versions
                .remove(&mut txn, &id.to_string())
                .map(|_| ())
                .ok_or_else(|| Error::Invalid(format!("no schedule version with id {id}")))
        })?;
        Ok(self.schedule_versions())
    }

    /// What differs between the live schedule and a saved version.
    pub fn compare_schedule_version(&self, id: Uuid) -> Result<ScheduleCompare> {
        let Some((_, b)) = &self.stripboard else {
            return Err(Error::Invalid(format!("no schedule version with id {id}")));
        };
        let (current, list) = read_all(b.doc());
        let (_, other) = list
            .into_iter()
            .find(|(v, _)| *v == id)
            .ok_or_else(|| Error::Invalid(format!("no schedule version with id {id}")))?;
        let live = b.days();
        let (here, there) = (day_of(&live), day_of(&other.days));
        let changes = self
            .all_strips()
            .into_iter()
            .filter_map(|s| {
                let (a, b) = (
                    here.get(s.sid.as_str()).copied(),
                    there.get(s.sid.as_str()).copied(),
                );
                (a != b).then(|| SceneChange {
                    number: s.shown_number(),
                    sid: s.sid,
                    heading: s.heading,
                    current_day: a,
                    other_day: b,
                })
            })
            .collect();
        Ok(ScheduleCompare {
            current,
            other: other.name,
            current_days: live.len() as u32,
            other_days: other.days.len() as u32,
            current_end: last_date(&live),
            other_end: last_date(&other.days),
            changes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_compare_switch_and_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "T").unwrap();
        ws.import_script(
            "EXT. PARK - DAY\n\nSun.\n\nINT. GYM - DAY\n\nShelter.\n",
            "s",
        )
        .unwrap();
        ws.add_shoot_day("2027-01-04").unwrap();
        ws.add_shoot_day("2027-01-05").unwrap();
        let b = ws.board();
        let (d1, d2) = (b.days[0].id, b.days[1].id);
        let sids: Vec<_> = b.unscheduled.iter().map(|s| s.sid.clone()).collect();
        ws.move_strip(&sids[0], Some(d1), 0).unwrap();
        ws.move_strip(&sids[1], Some(d2), 0).unwrap();

        assert!(ws.save_schedule_version("  ").is_err());
        let v = ws.save_schedule_version("Rain plan").unwrap();
        assert_eq!(v.current, "Main schedule");
        assert_eq!(v.versions.len(), 1);
        assert_eq!((v.versions[0].days, v.versions[0].scenes), (2, 2));
        let rain = v.versions[0].id;

        // Change the live schedule: the gym scene moves to day 1.
        ws.move_strip(&sids[1], Some(d1), 0).unwrap();
        let c = ws.compare_schedule_version(rain).unwrap();
        assert_eq!(c.other, "Rain plan");
        assert_eq!(c.changes.len(), 1);
        assert_eq!(c.changes[0].current_day, Some(1));
        assert_eq!(c.changes[0].other_day, Some(2));
        assert_eq!(c.current_end, "2027-01-05");

        // Switch to the rain plan: the live one is kept under its name.
        let board = ws.switch_schedule_version(rain).unwrap();
        assert_eq!(board.days[1].strips.len(), 1);
        assert_eq!(board.days[0].id, d1);
        let v = ws.schedule_versions();
        assert_eq!(v.current, "Rain plan");
        assert_eq!(v.versions.len(), 1);
        assert_eq!(v.versions[0].name, "Main schedule");
        assert_eq!(v.versions[0].id, rain);

        // And back again.
        let board = ws.switch_schedule_version(rain).unwrap();
        assert_eq!(board.days[0].strips.len(), 2);
        assert_eq!(ws.schedule_versions().current, "Main schedule");

        ws.rename_schedule_version(None, "Dry plan").unwrap();
        ws.rename_schedule_version(Some(rain), "Wet plan").unwrap();
        let v = ws.schedule_versions();
        assert_eq!(
            (v.current.as_str(), v.versions[0].name.as_str()),
            ("Dry plan", "Wet plan")
        );
        let v = ws.delete_schedule_version(rain).unwrap();
        assert!(v.versions.is_empty());
        assert!(ws.delete_schedule_version(rain).is_err());
    }
}
