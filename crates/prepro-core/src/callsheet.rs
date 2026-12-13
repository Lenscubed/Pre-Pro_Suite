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
    /// The day's notes: the same field as the stripboard's notes for the day.
    pub notes: String,
    /// Minutes to set up between scenes (empty = 20).
    #[serde(default)]
    pub setup: String,
    /// Minutes from crew call to shooting call (empty = 60).
    #[serde(default)]
    pub prep: String,
    /// Minutes from the last scene to wrap (empty = 30).
    #[serde(default)]
    pub wrap_out: String,
}

/// Setup between scenes, crew prep before shooting, and wrapping out, when not typed.
pub const SETUP: u32 = 20;
pub const PREP: u32 = 60;
pub const WRAP_OUT: u32 = 30;

/// Minutes typed for setup, prep, or wrap, or the default.
fn minutes_or(v: &str, default: u32) -> u32 {
    v.trim().parse::<u32>().unwrap_or(default)
}

/// Crew and shooting call worked out from each other, when only one is typed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoCalls {
    pub crew_call: String,
    pub shoot_call: String,
}

pub fn auto_calls(times: &CallTimes) -> AutoCalls {
    let prep = minutes_or(&times.prep, PREP);
    let (crew, shoot) = (parse_time(&times.crew_call), parse_time(&times.shoot_call));
    AutoCalls {
        crew_call: match (crew, shoot) {
            (None, Some((s, twelve))) => format_time((s + 24 * 60 - prep) % (24 * 60), twelve),
            _ => String::new(),
        },
        shoot_call: match (crew, shoot) {
            (Some((c, twelve)), None) => format_time(c + prep, twelve),
            _ => String::new(),
        },
    }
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
    #[serde(default)]
    pub setup: Option<String>,
    #[serde(default)]
    pub prep: Option<String>,
    #[serde(default)]
    pub wrap_out: Option<String>,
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
    /// Where each banner sits: how many of the day's scenes come before it.
    #[serde(default)]
    pub banner_before: Vec<usize>,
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
    /// Scene times, lunch, and wrap worked out from the stripboard's time
    /// estimates, when every scene of the day has one and a call time is set.
    #[serde(default)]
    pub plan: Option<DayPlan>,
    /// Sunrise and sunset worked out from the first location with a map
    /// position and the day's date, written like the call times.
    #[serde(default)]
    pub sun: Option<SunTimes>,
    /// Crew or shooting call worked out from the other one and the prep time.
    #[serde(default)]
    pub auto: AutoCalls,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SunTimes {
    pub sunrise: String,
    pub sunset: String,
    /// The location they were worked out for.
    pub set: String,
}

/// Sunrise and sunset for the day at the first location that has a position.
pub fn sun_times(
    date: &str,
    zone: &str,
    locations: &[Location],
    twelve_hour: bool,
) -> Option<SunTimes> {
    let (l, at) = locations.iter().find_map(|l| l.lat_lon().map(|p| (l, p)))?;
    let (rise, set) = crate::geo::sun_utc(date, at)?;
    let off = crate::geo::utc_offset(date, zone, at) as f64;
    let local = |m: f64| format_time((m + off).round().rem_euclid(1440.0) as u32, twelve_hour);
    Some(SunTimes {
        sunrise: local(rise),
        sunset: local(set),
        set: l.set.clone(),
    })
}

/// The day worked out from scene time estimates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayPlan {
    /// When each scene starts, side by side with `scenes`.
    pub starts: Vec<String>,
    /// When lunch starts, if the day runs long enough to need it.
    pub lunch: Option<String>,
    /// The scene lunch comes right before, as an index into `scenes`.
    #[serde(default)]
    pub lunch_before: Option<usize>,
    /// When the last scene ends; wrap is this plus the wrap time.
    #[serde(default)]
    pub end: String,
    pub wrap: String,
    /// When each banner starts, side by side with the call sheet's `banners`.
    #[serde(default)]
    pub banner_times: Vec<String>,
}

/// Lunch comes within six hours of crew call, the usual rule, and lasts half an hour.
const MEAL_DUE: u32 = 6 * 60;
const LUNCH: u32 = 30;

/// Minutes after midnight for "7:30", "07:30", "7:30 AM", "7am" or "19:30",
/// and whether it was written with AM/PM.
pub fn parse_time(s: &str) -> Option<(u32, bool)> {
    let t = s.trim().to_lowercase().replace('.', "");
    let (t, ampm) = if let Some(x) = t.strip_suffix("am") {
        (x.trim().to_owned(), Some(false))
    } else if let Some(x) = t.strip_suffix("pm") {
        (x.trim().to_owned(), Some(true))
    } else {
        (t, None)
    };
    let (h, m) = match t.split_once(':') {
        Some((h, m)) => (h.trim().parse::<u32>().ok()?, m.trim().parse::<u32>().ok()?),
        None => (t.trim().parse::<u32>().ok()?, 0),
    };
    if m > 59 {
        return None;
    }
    let h = match ampm {
        Some(pm) if (1..=12).contains(&h) => h % 12 + if pm { 12 } else { 0 },
        Some(_) => return None,
        None if h < 24 => h,
        None => return None,
    };
    Some((h * 60 + m, ampm.is_some()))
}

/// Writes minutes after midnight the way the call times were written.
pub fn format_time(min: u32, twelve_hour: bool) -> String {
    let (h, m) = ((min / 60) % 24, min % 60);
    if twelve_hour {
        let h12 = if h % 12 == 0 { 12 } else { h % 12 };
        format!("{h12}:{m:02} {}", if h < 12 { "AM" } else { "PM" })
    } else {
        format!("{h:02}:{m:02}")
    }
}

/// The banners the stripboard offers, and how many minutes each takes on
/// the day. Lunch is the meal break (its time follows the six-hour rule).
pub const BANNERS: [(&str, u32); 6] = [
    ("Lunch", LUNCH),
    ("Company move", 30),
    ("Second meal", 30),
    ("Safety meeting", 15),
    ("Rehearsal", 30),
    ("Break", 15),
];

/// Minutes a banner takes, by its name (0 for one typed before banners had kinds).
pub fn banner_minutes(text: &str) -> u32 {
    BANNERS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(text.trim()))
        .map_or(0, |(_, m)| *m)
}

fn is_lunch(text: &str) -> bool {
    text.trim().eq_ignore_ascii_case("lunch")
}

/// Works the day out from scene estimates: scenes from the shooting call
/// (or crew call plus prep) with setup time between them, banners taking
/// their minutes where they sit, lunch at a Lunch banner (or the typed lunch
/// time, or before the scene that would run past six hours from crew call),
/// and wrap a wrap time after the last scene.
///
/// `banners` are each banner's text and how many scenes come before it.
pub fn plan_day(
    times: &CallTimes,
    scenes: &[SceneStrip],
    banners: &[(String, usize)],
) -> Option<DayPlan> {
    if scenes.is_empty() || scenes.iter().any(|s| s.minutes.is_none()) {
        return None;
    }
    let (setup, prep, wrap_out) = (
        minutes_or(&times.setup, SETUP),
        minutes_or(&times.prep, PREP),
        minutes_or(&times.wrap_out, WRAP_OUT),
    );
    let (start, twelve) = parse_time(&times.shoot_call)
        .or_else(|| parse_time(&times.crew_call).map(|(c, twelve)| (c + prep, twelve)))?;
    let crew = parse_time(&times.crew_call).map_or(start.saturating_sub(prep), |(c, _)| c);
    let typed_lunch = parse_time(&times.lunch).map(|(l, _)| l);
    // A Lunch banner between scenes is where lunch goes.
    let lunch_banner = banners
        .iter()
        .find(|(t, at)| is_lunch(t) && *at > 0 && *at < scenes.len())
        .map(|(_, at)| *at);
    let mut t = start;
    let mut lunch = None;
    let mut lunch_before = None;
    let mut starts = Vec::with_capacity(scenes.len());
    let mut banner_times = vec![String::new(); banners.len()];
    // Banners other than Lunch at position `i`: each starts now and takes its time.
    let mut run_banners = |i: usize, t: &mut u32| {
        for (k, (text, at)) in banners.iter().enumerate() {
            if *at == i && !(is_lunch(text) && lunch_banner == Some(*at)) {
                banner_times[k] = format_time(*t, twelve);
                *t += banner_minutes(text);
            }
        }
    };
    let mut end = start;
    for (i, s) in scenes.iter().enumerate() {
        run_banners(i, &mut t);
        let m = s.minutes.unwrap_or(0);
        // Setup comes before every scene but the first (after lunch too).
        let gap = if i > 0 { setup } else { 0 };
        let due = match (typed_lunch, lunch_banner) {
            (Some(l), _) => t >= l,
            (None, Some(b)) => i == b,
            // Before a scene that would run mostly past six hours from crew call.
            (None, None) => t + gap + m / 2 > crew + MEAL_DUE,
        };
        if lunch.is_none() && due && t > start {
            lunch = Some(t);
            lunch_before = Some(i);
            t += LUNCH;
        }
        t += gap;
        starts.push(format_time(t, twelve));
        t += m;
        end = t;
    }
    run_banners(scenes.len(), &mut t);
    let lunch_text = lunch.map(|l| format_time(l, twelve));
    // The Lunch banner between scenes shows the lunch time.
    for (k, (text, at)) in banners.iter().enumerate() {
        if is_lunch(text) && lunch_banner == Some(*at) {
            banner_times[k] = lunch_text.clone().unwrap_or_default();
        }
    }
    Some(DayPlan {
        starts,
        lunch: lunch_text,
        lunch_before,
        end: format_time(end, twelve),
        wrap: format_time(t + wrap_out, twelve),
        banner_times,
    })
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
        let mut banners: Vec<String> = Vec::new();
        let mut banner_before = Vec::new();
        let mut seen = 0;
        for s in &d.strips {
            match s {
                BoardStrip::Scene { .. } => seen += 1,
                BoardStrip::Banner { text } => {
                    banners.push(text.clone());
                    banner_before.push(seen);
                }
                _ => {}
            }
        }
        let placed: Vec<(String, usize)> = banners
            .iter()
            .cloned()
            .zip(banner_before.iter().copied())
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
        let locations: Vec<Location> = sets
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

        let crew = crate::people::one_per_person(self.crew())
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
        let post = self.post_elements();
        // Items go by their catalog name ("Revolver"), not the script's words ("REVOLVER").
        let names: std::collections::HashMap<String, String> = self
            .catalog
            .elements()
            .into_iter()
            .map(|e| (e.id.to_string(), e.name))
            .collect();
        let needs = self
            .project
            .palette()
            .iter()
            .filter(|c| c.id != "cast" && c.id != crate::workspace::VISUAL_EFFECTS)
            .filter_map(|c| {
                let mut seen = HashSet::new();
                let items: Vec<String> = all_scenes
                    .iter()
                    .filter(|s| day_sids.contains(s.sid.as_str()))
                    .flat_map(|s| s.tags.iter())
                    .filter(|t| t.category == c.id && t.status == TagStatus::Accepted)
                    .filter(|t| t.element.as_ref().is_none_or(|e| !post.contains(e)))
                    .map(|t| {
                        t.element
                            .as_ref()
                            .and_then(|e| names.get(e))
                            .cloned()
                            .unwrap_or_else(|| crate::catalog::tidy_name(&c.id, &t.name))
                    })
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

        let times = CallTimes {
            crew_call: f("crew_call"),
            shoot_call: f("shoot_call"),
            lunch: f("lunch"),
            wrap: f("wrap"),
            weather: f("weather"),
            sunrise: f("sunrise"),
            sunset: f("sunset"),
            // One field with the stripboard's notes (older call sheets kept their own).
            notes: if d.notes.is_empty() {
                f("notes")
            } else {
                d.notes.clone()
            },
            setup: f("setup"),
            prep: f("prep"),
            wrap_out: f("wrap_out"),
        };
        let plan = plan_day(&times, &scenes, &placed);
        let auto = auto_calls(&times);
        let info = self.production_info();
        // Written like the call times; 12-hour unless they're typed as 24-hour.
        let twelve = parse_time(&times.crew_call)
            .or_else(|| parse_time(&times.shoot_call))
            .is_none_or(|(_, ampm)| ampm);
        let sun = sun_times(&d.date, &info.time_zone, &locations, twelve);
        Ok(CallSheet {
            plan,
            auto,
            banner_before,
            sun,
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
            times,
            eighths: d.eighths,
            scenes,
            banners,
            locations,
            cast,
            crew,
            needs,
            info,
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
        if let Some(notes) = &p.notes {
            // Notes live on the stripboard day, so both pages show the same text.
            self.update_shoot_day(
                day,
                &crate::stripboard::DayPatch {
                    notes: Some(notes.clone()),
                    ..Default::default()
                },
            )?;
        }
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
                f("notes", &p.notes.as_ref().map(|_| String::new())),
                f("setup", &p.setup),
                f("prep", &p.prep),
                f("wrap_out", &p.wrap_out),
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

    #[test]
    fn reads_and_writes_times() {
        assert_eq!(parse_time("7:30 AM"), Some((450, true)));
        assert_eq!(parse_time("7pm"), Some((19 * 60, true)));
        assert_eq!(parse_time("12:15 a.m."), Some((15, true)));
        assert_eq!(parse_time("19:05"), Some((1145, false)));
        assert_eq!(parse_time("lunch"), None);
        assert_eq!(format_time(450, true), "7:30 AM");
        assert_eq!(format_time(1145, false), "19:05");
        assert_eq!(format_time(12 * 60, true), "12:00 PM");
    }

    #[test]
    fn plans_the_day_from_estimates() {
        let strip = |m: u32| crate::board::SceneStrip {
            sid: "s".into(),
            script: Uuid::nil(),
            number: "1".into(),
            heading: String::new(),
            int_ext: None,
            set: String::new(),
            time: None,
            eighths: 8,
            cast: vec![],
            episode: None,
            cast_ids: vec![],
            synopsis: String::new(),
            minutes: Some(m),
        };
        let times = CallTimes {
            crew_call: "7:00 AM".into(),
            shoot_call: "8:00 AM".into(),
            ..Default::default()
        };
        // With 20 minutes of setup between scenes: 8:00, 10:20, and the second
        // scene ends at 13:20, past 7:00 + 6h, so lunch comes next, then setup.
        let p = plan_day(&times, &[strip(120), strip(180), strip(90)], &[]).unwrap();
        assert_eq!(p.starts, ["8:00 AM", "10:20 AM", "2:10 PM"]);
        assert_eq!(p.lunch.as_deref(), Some("1:20 PM"));
        assert_eq!(p.lunch_before, Some(2));
        assert_eq!(p.end, "3:40 PM");
        assert_eq!(p.wrap, "4:10 PM", "wrap is 30 minutes after the last scene");
        // A Lunch banner puts lunch where it sits.
        let p = plan_day(
            &times,
            &[strip(60), strip(60), strip(60)],
            &[("Lunch".into(), 1), ("Company move".into(), 2)],
        )
        .unwrap();
        assert_eq!(p.lunch_before, Some(1));
        assert_eq!(p.lunch.as_deref(), Some("9:00 AM"));
        // 9:00 lunch to 9:30, setup, scene 2 9:50 to 10:50, then the move takes 30 minutes.
        assert_eq!(p.banner_times, ["9:00 AM", "10:50 AM"]);
        assert_eq!(p.starts[2], "11:40 AM");
        // Typed setup, and crew call alone: shooting starts after an hour of prep.
        let only_crew = CallTimes {
            crew_call: "7:00 AM".into(),
            setup: "0".into(),
            ..Default::default()
        };
        let p = plan_day(&only_crew, &[strip(60), strip(60)], &[]).unwrap();
        assert_eq!(p.starts, ["8:00 AM", "9:00 AM"]);
        // No plan without a call time or with a scene not estimated.
        assert!(plan_day(&CallTimes::default(), &[strip(60)], &[]).is_none());
        let mut missing = strip(60);
        missing.minutes = None;
        assert!(plan_day(&times, &[strip(60), missing], &[]).is_none());

        // Either call fills the other.
        assert_eq!(auto_calls(&only_crew).shoot_call, "8:00 AM");
        let only_shoot = CallTimes {
            shoot_call: "8:30 AM".into(),
            prep: "45".into(),
            ..Default::default()
        };
        assert_eq!(auto_calls(&only_shoot).crew_call, "7:45 AM");
        assert_eq!(auto_calls(&times), AutoCalls::default(), "typed calls win");
    }

    use crate::people::{CastPatch, CrewPatch, LocationPatch};
    use crate::workspace::Workspace;

    use super::*;

    const SCRIPT: &str = "INT. KITCHEN - NIGHT\n\nMARA lifts the REVOLVER.\n\nHALE (O.S.)\nOpen up.\n\nEXT. STREET - DAY\n\nRain.\n";

    #[test]
    fn call_sheet_reads_the_day() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "The Long Night").unwrap();
        let imported = ws.import_script(SCRIPT, "s").unwrap();
        // On the cast list: only cast reaches the stripboard.
        let hale = ws.add_element("cast", "Hale", "").unwrap();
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
                            check: None,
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
                map_link: Some("https://maps.google.com/?q=45.5231,-122.6765".into()),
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
            Some(hale.id),
            "Hale",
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
        assert_eq!(names, [("Mara", "Sam Lee"), ("Hale", "")]);
        assert_eq!(sheet.cast[0].makeup, "6:30 AM");
        assert_eq!(sheet.cast[1].on_set, "8:00 AM");
        assert_eq!(sheet.crew[0].call, "6:00 AM");
        assert_eq!(sheet.needs.len(), 1);
        assert_eq!(sheet.needs[0].items, ["Revolver"]);
        // Portland in January, from the map link, with no time zone set yet
        // (a guess from the longitude): about 7:51 AM and 4:40 PM.
        let sun = sheet.sun.clone().unwrap();
        assert_eq!(sun.set, "KITCHEN");
        assert!(
            sun.sunrise.starts_with("7:5") && sun.sunrise.ends_with("AM"),
            "{}",
            sun.sunrise
        );
        assert!(
            sun.sunset.starts_with("4:") && sun.sunset.ends_with("PM"),
            "{}",
            sun.sunset
        );

        // Crew call alone fills shooting call an hour later.
        assert_eq!(sheet.auto.shoot_call, "8:00 AM");

        // Notes are one field with the stripboard's notes for the day.
        let sheet = ws
            .update_call_times(
                day,
                &CallTimesPatch {
                    notes: Some("Closed set".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(sheet.times.notes, "Closed set");
        assert_eq!(ws.board().days[0].notes, "Closed set");
        ws.update_shoot_day(
            day,
            &crate::stripboard::DayPatch {
                notes: Some(String::new()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            ws.call_sheet(day).unwrap().times.notes,
            "",
            "cleared in both"
        );

        // Banners keep their place among the scenes.
        ws.add_banner(day, 1, "Company move").unwrap();
        let sheet = ws.call_sheet(day).unwrap();
        assert_eq!(sheet.banners, ["Company move"]);
        assert_eq!(sheet.banner_before, [1]);

        // Survives reopening.
        drop(ws);
        let ws = Workspace::open(dir.path().join("p")).unwrap();
        assert_eq!(ws.call_sheet(day).unwrap().cast[0].makeup, "6:30 AM");
    }
}
