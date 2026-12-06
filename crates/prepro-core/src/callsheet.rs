//! Call sheets: one per shoot day, telling everyone where to be and when.
//!
//! Most of a call sheet is read from elsewhere: the day's scenes from the
//! stripboard, who is in them from the script, addresses from locations,
//! phone numbers from cast and crew. People type only what can't be known:
//! call times, weather, and notes. Those live in the stripboard document
//! under "calls", one Y.Map per day.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::types::ToJson;
use yrs::{Any, Doc, Map, MapPrelim, MapRef, Out, ReadTxn, Transact};

use crate::board::{BoardStrip, SceneStrip};
use crate::error::{Error, Result};
use crate::people::{CastMember, CrewMember, Location, set_key};
use crate::production::{KeyContact, ProductionInfo};
use crate::script::TagStatus;
use crate::workspace::Workspace;

const CALLS: &str = "calls";

/// The typed parts of a call sheet. Times are free text ("7:00 AM").
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallTimes {
    /// When the crew starts (the general call).
    pub crew_call: String,
    /// When the camera is meant to roll.
    pub shoot_call: String,
    pub lunch: String,
    /// Estimated end of the day.
    pub wrap: String,
    pub weather: String,
    pub sunrise: String,
    pub sunset: String,
    pub notes: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CallTimesPatch {
    pub crew_call: Option<String>,
    pub shoot_call: Option<String>,
    pub lunch: Option<String>,
    pub wrap: Option<String>,
    pub weather: Option<String>,
    pub sunrise: Option<String>,
    pub sunset: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CastCall {
    /// The cast element, if the character was accepted into the catalog.
    pub element: Option<Uuid>,
    pub number: Option<u32>,
    pub character: String,
    pub actor: String,
    pub phone: String,
    /// Scene numbers of the day this character is in.
    pub scenes: Vec<String>,
    pub pickup: String,
    pub makeup: String,
    pub on_set: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CastCallPatch {
    pub pickup: Option<String>,
    pub makeup: Option<String>,
    pub on_set: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrewCall {
    pub member: CrewMember,
    /// Their call time; empty means the general crew call.
    pub call: String,
}

/// Accepted elements of one category needed on the day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayNeeds {
    pub category: String,
    pub label: String,
    pub color: String,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallSheet {
    pub day: Uuid,
    /// 1-based position on the stripboard, and how many days there are.
    pub day_number: usize,
    pub day_count: usize,
    /// Shot by the second unit; day numbers then count that unit's days.
    #[serde(default)]
    pub second_unit: bool,
    pub date: String,
    pub production: String,
    pub times: CallTimes,
    /// The day's scenes, in shooting order.
    pub scenes: Vec<SceneStrip>,
    /// Banners typed on the stripboard ("Company move").
    pub banners: Vec<String>,
    pub eighths: u32,
    pub locations: Vec<Location>,
    pub cast: Vec<CastCall>,
    pub crew: Vec<CrewCall>,
    pub needs: Vec<DayNeeds>,
    /// Company and production office, for the header.
    #[serde(default)]
    pub info: ProductionInfo,
    /// Producer, director, 1st AD and so on, from the crew list.
    #[serde(default)]
    pub key_contacts: Vec<KeyContact>,
}

fn calls_map(doc: &Doc) -> MapRef {
    doc.get_or_insert_map(CALLS)
}

pub(crate) fn day_fields<T: ReadTxn>(
    txn: &T,
    calls: &MapRef,
    day: Uuid,
) -> BTreeMap<String, String> {
    match calls.get(txn, &day.to_string()) {
        Some(Out::YMap(m)) => m
            .iter(txn)
            .filter_map(|(k, v)| match v.to_json(txn) {
                Any::String(s) => Some((k.to_owned(), s.to_string())),
                _ => None,
            })
            .collect(),
        _ => BTreeMap::new(),
    }
}

pub(crate) fn set_day_fields(
    doc: &Doc,
    map: &str,
    day: Uuid,
    fields: &[(String, &Option<String>)],
) {
    let calls = doc.get_or_insert_map(map);
    let mut txn = doc.transact_mut();
    let m = match calls.get(&txn, &day.to_string()) {
        Some(Out::YMap(m)) => m,
        _ => calls.insert(&mut txn, day.to_string(), MapPrelim::default()),
    };
    for (k, v) in fields {
        if let Some(v) = v {
            m.insert(&mut txn, k.as_str(), v.trim());
        }
    }
}

/// Key for a character's call times: the cast element id, or the name.
pub(crate) fn cast_key(element: Option<Uuid>, character: &str) -> String {
    match element {
        Some(id) => format!("cast:{id}"),
        None => format!("cast:{}", character.to_uppercase()),
    }
}

impl CallSheet {
    /// "Day 3", or "2nd unit day 1".
    pub fn label(&self) -> String {
        if self.second_unit {
            format!("2nd unit day {}", self.day_number)
        } else {
            format!("Day {}", self.day_number)
        }
    }
}

impl Workspace {
    pub fn call_sheet(&self, day: Uuid) -> Result<CallSheet> {
        let board = self.board();
        let d = board
            .days
            .iter()
            .find(|d| d.id == day)
            .ok_or_else(|| Error::Invalid(format!("no shoot day with id {day}")))?;
        let fields = match &self.stripboard {
            Some((_, b)) => {
                // Get the map before opening a read transaction: creating it writes.
                let calls = calls_map(b.doc());
                day_fields(&b.doc().transact(), &calls, day)
            }
            None => BTreeMap::new(),
        };
        let f = |k: &str| fields.get(k).cloned().unwrap_or_default();

        let scenes: Vec<SceneStrip> = d
            .strips
            .iter()
            .filter_map(|s| match s {
                BoardStrip::Scene { scene } => Some(scene.clone()),
                _ => None,
            })
            .collect();
        let banners = d
            .strips
            .iter()
            .filter_map(|s| match s {
                BoardStrip::Banner { text } => Some(text.clone()),
                _ => None,
            })
            .collect();

        // Locations: sets of the day's scenes, in shooting order.
        let sets: Vec<String> = {
            let mut seen = HashSet::new();
            scenes
                .iter()
                .map(|s| set_key(&s.set))
                .filter(|k| seen.insert(k.clone()))
                .collect()
        };
        let all_locations = self.locations();
        let locations = sets
            .iter()
            .filter_map(|k| all_locations.iter().find(|l| &l.set == k).cloned())
            .collect();

        // Cast: everyone in the day's scenes, by cast number.
        let members = self.cast_list()?;
        let mut cast: Vec<CastCall> = Vec::new();
        for s in &scenes {
            for name in &s.cast {
                let m: Option<&CastMember> = members
                    .iter()
                    .find(|m| m.element.name.eq_ignore_ascii_case(name));
                let key_name = m.map_or(name.clone(), |m| m.element.name.clone());
                if let Some(c) = cast
                    .iter_mut()
                    .find(|c| c.character.eq_ignore_ascii_case(&key_name))
                {
                    if !c.scenes.contains(&s.number) {
                        c.scenes.push(s.number.clone());
                    }
                    continue;
                }
                let element = m.map(|m| m.element.id);
                let key = cast_key(element, &key_name);
                cast.push(CastCall {
                    element,
                    number: m.map(|m| m.number),
                    character: key_name,
                    actor: m.map(|m| m.actor.clone()).unwrap_or_default(),
                    phone: m.map(|m| m.phone.clone()).unwrap_or_default(),
                    scenes: vec![s.number.clone()],
                    pickup: f(&format!("{key}:pickup")),
                    makeup: f(&format!("{key}:makeup")),
                    on_set: f(&format!("{key}:on_set")),
                });
            }
        }
        cast.sort_by_key(|c| (c.number.unwrap_or(u32::MAX), c.character.clone()));

        let crew = self
            .crew()
            .into_iter()
            .map(|member| CrewCall {
                call: f(&format!("crew:{}", member.id)),
                member,
            })
            .collect();

        // What departments need: accepted, non-cast tags of the day's scenes.
        let all_scenes: Vec<crate::script::Scene> = self
            .script_ids()
            .into_iter()
            .filter_map(|id| self.scripts.get(&id))
            .flat_map(crate::script::scenes)
            .collect();
        let day_sids: HashSet<&str> = scenes.iter().map(|s| s.sid.as_str()).collect();
        let needs = self
            .project
            .palette()
            .iter()
            .filter(|c| c.id != "cast")
            .filter_map(|c| {
                let mut seen = HashSet::new();
                let items: Vec<String> = all_scenes
                    .iter()
                    .filter(|s| day_sids.contains(s.sid.as_str()))
                    .flat_map(|s| s.tags.iter())
                    .filter(|t| t.category == c.id && t.status == TagStatus::Accepted)
                    .map(|t| t.name.clone())
                    .filter(|n| seen.insert(n.to_lowercase()))
                    .collect();
                (!items.is_empty()).then(|| DayNeeds {
                    category: c.id.clone(),
                    label: c.label.clone(),
                    color: c.color.clone(),
                    items,
                })
            })
            .collect();

        Ok(CallSheet {
            day,
            day_number: d.number,
            day_count: board
                .days
                .iter()
                .filter(|x| x.second_unit == d.second_unit)
                .count(),
            second_unit: d.second_unit,
            date: d.date.clone(),
            production: self.project.manifest().title.clone(),
            times: CallTimes {
                crew_call: f("crew_call"),
                shoot_call: f("shoot_call"),
                lunch: f("lunch"),
                wrap: f("wrap"),
                weather: f("weather"),
                sunrise: f("sunrise"),
                sunset: f("sunset"),
                notes: f("notes"),
            },
            eighths: d.eighths,
            scenes,
            banners,
            locations,
            cast,
            crew,
            needs,
            info: self.production_info(),
            key_contacts: self.key_contacts(),
        })
    }

    fn change_calls(
        &mut self,
        day: Uuid,
        fields: &[(String, &Option<String>)],
    ) -> Result<CallSheet> {
        if !self.board().days.iter().any(|d| d.id == day) {
            return Err(Error::Invalid(format!("no shoot day with id {day}")));
        }
        let (id, b) = self
            .stripboard
            .as_ref()
            .expect("a day exists, so the stripboard does");
        let id = *id;
        set_day_fields(b.doc(), CALLS, day, fields);
        self.commit(id, crate::project::DocumentKind::Stripboard)?;
        self.call_sheet(day)
    }

    pub fn update_call_times(&mut self, day: Uuid, p: &CallTimesPatch) -> Result<CallSheet> {
        let f = |k: &str, v| (k.to_owned(), v);
        self.change_calls(
            day,
            &[
                f("crew_call", &p.crew_call),
                f("shoot_call", &p.shoot_call),
                f("lunch", &p.lunch),
                f("wrap", &p.wrap),
                f("weather", &p.weather),
                f("sunrise", &p.sunrise),
                f("sunset", &p.sunset),
                f("notes", &p.notes),
            ],
        )
    }

    /// Call times for a character: by cast element, or by name if the
    /// character isn't in the catalog yet.
    pub fn update_cast_call(
        &mut self,
        day: Uuid,
        element: Option<Uuid>,
        character: &str,
        p: &CastCallPatch,
    ) -> Result<CallSheet> {
        let key = cast_key(element, character.trim());
        self.change_calls(
            day,
            &[
                (format!("{key}:pickup"), &p.pickup),
                (format!("{key}:makeup"), &p.makeup),
                (format!("{key}:on_set"), &p.on_set),
            ],
        )
    }

    pub fn update_crew_call(&mut self, day: Uuid, crew: Uuid, call: &str) -> Result<CallSheet> {
        let call = Some(call.to_owned());
        self.change_calls(day, &[(format!("crew:{crew}"), &call)])
    }
}

#[cfg(test)]
mod tests {
    use crate::people::{CastPatch, CrewPatch, LocationPatch};
    use crate::workspace::Workspace;

    use super::*;

    const SCRIPT: &str = "INT. KITCHEN - NIGHT\n\nMARA lifts the REVOLVER.\n\nHALE (O.S.)\nOpen up.\n\nEXT. STREET - DAY\n\nRain.\n";

    #[test]
    fn call_sheet_reads_the_day() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "The Long Night").unwrap();
        let imported = ws.import_script(SCRIPT, "s").unwrap();
        // Accept MARA and the revolver, as a person would.
        let mara = ws.resolve_element("cast", "MARA").unwrap();
        let gun = ws.resolve_element("props", "REVOLVER").unwrap();
        let doc = &ws.scripts[&imported.document.id];
        let blocks = crate::script::blocks(doc);
        let mut accept = Vec::new();
        for (i, b) in blocks.iter().enumerate() {
            for (name, el, cat) in [("MARA", &mara, "cast"), ("REVOLVER", &gun, "props")] {
                if let Some(at) = b.text.find(name) {
                    accept.push(crate::script::Placement {
                        block: i,
                        start: at as u32,
                        len: name.len() as u32,
                        tag: crate::script::Tag {
                            category: cat.into(),
                            name: name.into(),
                            element: Some(el.id.to_string()),
                            status: TagStatus::Accepted,
                        },
                    });
                }
            }
        }
        crate::script::place_tags(doc, &accept);
        // Save the script as the editor would (an empty update still saves).
        let empty = yrs::Doc::new()
            .transact()
            .encode_state_as_update_v1(&yrs::StateVector::default());
        ws.apply_update(imported.document.id, &empty).unwrap();

        let b = ws.add_shoot_day("2027-01-04").unwrap();
        let day = b.days[0].id;
        let kitchen = b.unscheduled[0].sid.clone();
        ws.move_strip(&kitchen, Some(day), 0).unwrap();
        ws.update_location(
            "Kitchen",
            &LocationPatch {
                address: Some("12 Elm St".into()),
                hospital: Some("St. Mary's".into()),
                ..Default::default()
            },
        )
        .unwrap();
        ws.update_cast(
            mara.id,
            &CastPatch {
                actor: Some("Sam Lee".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let crew = ws
            .add_crew(&CrewPatch {
                name: Some("Ana".into()),
                role: Some("DP".into()),
                ..Default::default()
            })
            .unwrap();

        ws.update_call_times(
            day,
            &CallTimesPatch {
                crew_call: Some("7:00 AM".into()),
                ..Default::default()
            },
        )
        .unwrap();
        ws.update_cast_call(
            day,
            Some(mara.id),
            "MARA",
            &CastCallPatch {
                makeup: Some("6:30 AM".into()),
                ..Default::default()
            },
        )
        .unwrap();
        ws.update_cast_call(
            day,
            None,
            "HALE",
            &CastCallPatch {
                on_set: Some("8:00 AM".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let sheet = ws.update_crew_call(day, crew[0].id, "6:00 AM").unwrap();

        assert_eq!(sheet.day_number, 1);
        assert_eq!(sheet.times.crew_call, "7:00 AM");
        assert_eq!(sheet.scenes.len(), 1);
        assert_eq!(sheet.locations[0].address, "12 Elm St");
        let names: Vec<_> = sheet
            .cast
            .iter()
            .map(|c| (c.character.as_str(), c.actor.as_str()))
            .collect();
        assert_eq!(names, [("MARA", "Sam Lee"), ("HALE", "")]);
        assert_eq!(sheet.cast[0].makeup, "6:30 AM");
        assert_eq!(sheet.cast[1].on_set, "8:00 AM");
        assert_eq!(sheet.crew[0].call, "6:00 AM");
        assert_eq!(sheet.needs.len(), 1);
        assert_eq!(sheet.needs[0].items, ["REVOLVER"]);

        // Survives reopening.
        drop(ws);
        let ws = Workspace::open(dir.path().join("p")).unwrap();
        assert_eq!(ws.call_sheet(day).unwrap().cast[0].makeup, "6:30 AM");
    }
}
