//! Clash checks: things that don't add up across the paperwork, found by
//! reading the schedule, cast, locations and equipment together. They are
//! reminders, never blocks: the production may know something the app
//! doesn't (a split-screen shot, a second van).

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use yrs::{Map, Transact};

use crate::board::{BoardDay, BoardStrip, SceneStrip};
use crate::error::Result;
use crate::script::cue_name;
use crate::workspace::Workspace;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Two things can't both be true, like one actor in two places.
    Clash,
    /// Something a call sheet will be missing.
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clash {
    pub severity: Severity,
    /// What kind of check found it, for icons and tests: "same_date",
    /// "actor_two_units", "actor_two_parts", "set_two_units", "no_actor",
    /// "no_address", "no_hospital", "equipment_dates", "no_date".
    pub kind: String,
    /// One plain sentence.
    pub message: String,
    /// Where to fix it: "stripboard", "people" or "equipment".
    pub fix_in: String,
    /// The shoot day it's about, if any.
    pub day: Option<Uuid>,
    /// The person or set it's about, so "Fix in" can open that row.
    #[serde(default)]
    pub subject: String,
    /// Stays the same while the problem does, for "Mark as OK".
    #[serde(default)]
    pub key: String,
    /// Someone marked it as OK, so it's hidden unless asked for.
    #[serde(default)]
    pub ok: bool,
}

/// Checks people marked as OK, by key (catalog doc, so it syncs).
const OK: &str = "clashes_ok";

fn scenes(day: &BoardDay) -> impl Iterator<Item = &SceneStrip> {
    day.strips.iter().filter_map(|s| match s {
        BoardStrip::Scene { scene } => Some(scene),
        _ => None,
    })
}

fn nice_date(date: &str) -> String {
    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map(|d| d.format("%a %b %-d").to_string())
        .unwrap_or_else(|_| date.to_owned())
}

fn key(s: &str) -> String {
    s.trim().to_uppercase()
}

impl Workspace {
    /// Everything that doesn't add up, clashes first.
    pub fn clashes(&self) -> Result<Vec<Clash>> {
        let board = self.board();
        let cast = self.cast_list()?;
        let locations = self.locations();
        let mut out = Vec::new();
        let mut push = |severity,
                        kind: &str,
                        fix_in: &str,
                        day: Option<Uuid>,
                        subject: &str,
                        message: String| {
            out.push(Clash {
                severity,
                kind: kind.into(),
                key: format!("{kind}:{}", message.to_lowercase()),
                message,
                fix_in: fix_in.into(),
                day,
                subject: subject.into(),
                ok: false,
            })
        };

        // Character (by cue name) → actor, when one is set.
        let actor_of: HashMap<String, String> = cast
            .iter()
            .filter(|c| !c.actor.trim().is_empty())
            .map(|c| (key(&cue_name(&c.element.name)), c.actor.trim().to_owned()))
            .collect();
        let actor = |character: &str| actor_of.get(&key(&cue_name(character))).cloned();

        // Days by date.
        let mut by_date: BTreeMap<&str, Vec<&BoardDay>> = BTreeMap::new();
        for d in &board.days {
            if !d.date.is_empty() {
                by_date.entry(d.date.as_str()).or_default().push(d);
            }
        }
        for (date, days) in &by_date {
            for unit in [false, true] {
                let same: Vec<_> = days.iter().filter(|d| d.second_unit == unit).collect();
                if same.len() > 1 {
                    let names: Vec<String> = same.iter().map(|d| d.label()).collect();
                    push(
                        Severity::Clash,
                        "same_date",
                        "stripboard",
                        Some(same[1].id),
                        "",
                        format!("{} are both on {}.", names.join(" and "), nice_date(date)),
                    );
                }
            }
            // Both units shooting the same day: no one can be in both.
            let (main, second): (Vec<&&BoardDay>, Vec<&&BoardDay>) =
                days.iter().partition(|d| !d.second_unit);
            if main.is_empty() || second.is_empty() {
                continue;
            }
            let people = |ds: &[&&BoardDay]| -> HashMap<String, String> {
                ds.iter()
                    .flat_map(|d| scenes(d))
                    .flat_map(|s| s.cast.iter())
                    .filter_map(|c| actor(c).map(|a| (key(&a), a)))
                    .collect()
            };
            let (a, b) = (people(&main), people(&second));
            let mut both: Vec<&String> = a.keys().filter(|k| b.contains_key(*k)).collect();
            both.sort();
            for k in both {
                push(
                    Severity::Clash,
                    "actor_two_units",
                    "stripboard",
                    Some(second[0].id),
                    &a[k],
                    format!("{} is needed by both units on {}.", a[k], nice_date(date)),
                );
            }
            let sets = |ds: &[&&BoardDay]| -> HashSet<String> {
                ds.iter()
                    .flat_map(|d| scenes(d))
                    .map(|s| key(&s.set))
                    .filter(|s| !s.is_empty())
                    .collect()
            };
            let (sa, sb) = (sets(&main), sets(&second));
            let mut shared: Vec<&String> = sa.intersection(&sb).collect();
            shared.sort();
            for set in shared {
                push(
                    Severity::Clash,
                    "set_two_units",
                    "stripboard",
                    Some(second[0].id),
                    set,
                    format!("Both units are at {set} on {}.", nice_date(date)),
                );
            }
        }

        // One actor playing two characters in the same scene.
        let mut seen_scene = HashSet::new();
        for d in &board.days {
            for s in scenes(d) {
                let mut who: HashMap<String, Vec<String>> = HashMap::new();
                for c in &s.cast {
                    if let Some(a) = actor(c) {
                        who.entry(a).or_default().push(cue_name(c));
                    }
                }
                let mut pairs: Vec<_> = who.into_iter().filter(|(_, cs)| cs.len() > 1).collect();
                pairs.sort();
                for (a, cs) in pairs {
                    if seen_scene.insert((s.sid.clone(), a.clone())) {
                        push(
                            Severity::Clash,
                            "actor_two_parts",
                            "people",
                            Some(d.id),
                            &a,
                            format!(
                                "{a} plays {} in scene {}.",
                                cs.join(" and "),
                                s.shown_number()
                            ),
                        );
                    }
                }
            }
        }

        // What the call sheets will be missing, once per thing.
        let mut no_actor = BTreeMap::new();
        let mut used_sets: BTreeMap<String, Uuid> = BTreeMap::new();
        for d in &board.days {
            let mut any = false;
            for s in scenes(d) {
                any = true;
                for c in &s.cast {
                    if actor(c).is_none() {
                        no_actor
                            .entry(key(&cue_name(c)))
                            .or_insert((cue_name(c), d.id));
                    }
                }
                if !s.set.trim().is_empty() {
                    used_sets.entry(key(&s.set)).or_insert(d.id);
                }
            }
            if any && d.date.is_empty() {
                push(
                    Severity::Missing,
                    "no_date",
                    "stripboard",
                    Some(d.id),
                    "",
                    format!("{} has scenes but no date.", d.label()),
                );
            }
        }
        for (character, day) in no_actor.into_values() {
            push(
                Severity::Missing,
                "no_actor",
                "people",
                Some(day),
                &character,
                format!("{character} is scheduled but has no actor yet."),
            );
        }
        let place: HashMap<String, _> = locations.iter().map(|l| (key(&l.set), l)).collect();
        for (set, day) in &used_sets {
            let l = place.get(set);
            if l.is_none_or(|l| l.address.trim().is_empty()) {
                push(
                    Severity::Missing,
                    "no_address",
                    "people",
                    Some(*day),
                    l.map_or(set.as_str(), |l| l.set.as_str()),
                    format!("{set} is scheduled but has no address."),
                );
            }
            if l.is_none_or(|l| l.hospital.trim().is_empty()) {
                push(
                    Severity::Missing,
                    "no_hospital",
                    "people",
                    Some(*day),
                    l.map_or(set.as_str(), |l| l.set.as_str()),
                    format!("{set} has no nearest hospital for the call sheet."),
                );
            }
        }

        // Rented equipment that's needed outside its pickup and return.
        let usage = self.index.element_usage()?;
        let date_of_scene: HashMap<String, Vec<&str>> = board
            .days
            .iter()
            .filter(|d| !d.date.is_empty())
            .flat_map(|d| scenes(d).map(move |s| (s.number.clone(), d.date.as_str())))
            .fold(HashMap::new(), |mut m, (n, date)| {
                m.entry(n).or_insert_with(Vec::new).push(date);
                m
            });
        for item in self.equipment() {
            let (Some(element), false, false) = (
                item.element,
                item.pickup.is_empty(),
                item.return_date.is_empty(),
            ) else {
                continue;
            };
            let Some(u) = usage.iter().find(|u| u.element == element.to_string()) else {
                continue;
            };
            let mut outside: Vec<&str> = u
                .scenes
                .iter()
                .flat_map(|n| date_of_scene.get(n).into_iter().flatten().copied())
                .filter(|d| *d < item.pickup.as_str() || *d > item.return_date.as_str())
                .collect();
            outside.sort();
            outside.dedup();
            if let Some(first) = outside.first() {
                push(
                    Severity::Clash,
                    "equipment_dates",
                    "equipment",
                    None,
                    &item.name,
                    format!(
                        "{} is needed on {} but the rental is {} to {}.",
                        item.name,
                        nice_date(first),
                        nice_date(&item.pickup),
                        nice_date(&item.return_date)
                    ),
                );
            }
        }

        let doc = self.catalog.doc();
        let ok = doc.get_or_insert_map(OK);
        let txn = doc.transact();
        for c in &mut out {
            c.ok = ok.get(&txn, &c.key).is_some();
        }
        drop(txn);
        out.sort_by_key(|c| c.severity);
        Ok(out)
    }

    /// Marks a check as OK (hidden) or brings it back.
    pub fn set_clash_ok(&mut self, key: &str, ok: bool) -> Result<Vec<Clash>> {
        {
            let doc = self.catalog.doc();
            let map = doc.get_or_insert_map(OK);
            let mut txn = doc.transact_mut();
            if ok {
                map.insert(&mut txn, key.to_owned(), true);
            } else {
                map.remove(&mut txn, key);
            }
        }
        self.persist_catalog()?;
        self.clashes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::people::{CastPatch, LocationPatch};

    const SCRIPT: &str = "Title: Short\n\nINT. KITCHEN - NIGHT\n\nMARA\nHi.\n\nHALE\nHey.\n\nEXT. ROAD - DAY\n\nMARA\nGo.\n";

    #[test]
    fn finds_clashes_and_gaps() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("S"), "S").unwrap();
        ws.import_script(SCRIPT, "x").unwrap();
        // On the cast list: only cast reaches the stripboard.
        ws.add_element("cast", "Mara", "").unwrap();
        ws.add_element("cast", "Hale", "").unwrap();
        ws.add_shoot_day("2027-03-01").unwrap();
        let b = ws.add_shoot_day("2027-03-01").unwrap();
        let (d1, d2) = (b.days[0].id, b.days[1].id);
        let sids: Vec<String> = b.unscheduled.iter().map(|s| s.sid.clone()).collect();
        ws.move_strip(&sids[0], Some(d1), 0).unwrap();
        ws.move_strip(&sids[1], Some(d2), 0).unwrap();

        let kinds = |ws: &Workspace| {
            ws.clashes()
                .unwrap()
                .into_iter()
                .map(|c| c.kind)
                .collect::<Vec<_>>()
        };
        let k = kinds(&ws);
        assert!(k.contains(&"same_date".to_string()), "{k:?}");

        // Marking one as OK hides it, and it stays marked.
        let first = ws.clashes().unwrap().remove(0);
        let after = ws.set_clash_ok(&first.key, true).unwrap();
        assert!(after.iter().any(|c| c.key == first.key && c.ok));
        let after = ws.set_clash_ok(&first.key, false).unwrap();
        assert!(after.iter().all(|c| !c.ok));
        let mara = ws.clashes().unwrap();
        let mara = mara.iter().find(|c| c.kind == "no_actor").unwrap();
        assert!(!mara.subject.is_empty() && mara.message.starts_with(&mara.subject));
        assert!(k.contains(&"no_actor".to_string()));
        assert!(k.contains(&"no_address".to_string()));

        // One actor for both parts in scene 1.
        ws.add_element("cast", "MARA", "").unwrap();
        ws.add_element("cast", "HALE", "").unwrap();
        for c in ws.cast_list().unwrap() {
            ws.update_cast(
                c.element.id,
                &CastPatch {
                    actor: Some("Ana Ruiz".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        }
        let all = ws.clashes().unwrap();
        let two = all
            .iter()
            .find(|c| c.kind == "actor_two_parts")
            .expect("two parts");
        assert!(two.message.contains("Ana Ruiz plays"), "{}", two.message);
        assert!(!kinds(&ws).contains(&"no_actor".to_string()));
        assert_eq!(all[0].severity, Severity::Clash, "clashes come first");

        for set in ["KITCHEN", "ROAD"] {
            ws.update_location(
                set,
                &LocationPatch {
                    address: Some("1 Main St".into()),
                    hospital: Some("General".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        }
        let k = kinds(&ws);
        assert!(
            !k.contains(&"no_address".to_string()) && !k.contains(&"no_hospital".to_string()),
            "{k:?}"
        );
    }
}
