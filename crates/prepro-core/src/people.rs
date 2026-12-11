//! Cast, crew, and locations: the details call sheets need beyond the script.
//!
//! These live in the catalog document next to the elements. A cast member is
//! a cast element plus actor details; a location is a set name from the
//! script plus the real place. Each record is a nested Y.Map of text fields,
//! so different people can fill in different fields at once.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::types::ToJson;
use yrs::{Any, Doc, Map, MapPrelim, MapRef, Out, ReadTxn, Transact};

use crate::catalog::Element;
use crate::error::{Error, Result};
use crate::index::ElementUsage;
use crate::script::Scene;

const CAST: &str = "cast";
const LOCATIONS: &str = "locations";
const CREW: &str = "crew";

/// Text fields of one record. Missing fields read as empty.
pub(crate) type Fields = BTreeMap<String, String>;

pub(crate) fn read<T: ReadTxn>(txn: &T, map: &MapRef, key: &str) -> Fields {
    match map.get(txn, key) {
        Some(Out::YMap(m)) => m
            .iter(txn)
            .filter_map(|(k, v)| match v.to_json(txn) {
                Any::String(s) => Some((k.to_owned(), s.to_string())),
                _ => None,
            })
            .collect(),
        _ => Fields::new(),
    }
}

/// Sets the given fields of a record (trimmed), creating it if needed.
pub(crate) fn write(doc: &Doc, map: &MapRef, key: &str, fields: &[(&str, &Option<String>)]) {
    let mut txn = doc.transact_mut();
    let record = match map.get(&txn, key) {
        Some(Out::YMap(m)) => m,
        _ => map.insert(&mut txn, key, MapPrelim::default()),
    };
    for (name, value) in fields {
        if let Some(v) = value {
            record.insert(&mut txn, *name, v.trim());
        }
    }
}

pub(crate) fn get(f: &Fields, k: &str) -> String {
    f.get(k).cloned().unwrap_or_default()
}

// --- Cast ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CastMember {
    pub element: Element,
    /// Cast ID number used on call sheets: set by a person, or given in order
    /// of how many pages the character is in (the lead is 1).
    pub number: u32,
    /// True when `number` was typed by a person rather than assigned.
    pub number_fixed: bool,
    pub actor: String,
    pub phone: String,
    pub email: String,
    pub scenes: Vec<String>,
    pub eighths: u32,
    /// Under 18, for the rest and hours warnings (pro tool).
    #[serde(default)]
    pub minor: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CastPatch {
    /// Empty string clears a fixed number.
    pub number: Option<String>,
    pub actor: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    #[serde(default)]
    pub minor: Option<bool>,
}

pub fn cast_list(doc: &Doc, elements: &[Element], usage: &[ElementUsage]) -> Vec<CastMember> {
    // Read-only: strips are built while callers hold a read transaction, and
    // creating the map would wait on it forever.
    let txn = doc.transact();
    let map = txn.get_map(CAST);
    let mut out: Vec<CastMember> = elements
        .iter()
        .filter(|e| e.category == "cast")
        .map(|e| {
            let f = map
                .as_ref()
                .map(|m| read(&txn, m, &e.id.to_string()))
                .unwrap_or_default();
            let u = usage.iter().find(|u| u.element == e.id.to_string());
            let fixed = get(&f, "number").parse::<u32>().ok().filter(|n| *n > 0);
            CastMember {
                element: e.clone(),
                number: fixed.unwrap_or(0),
                number_fixed: fixed.is_some(),
                actor: get(&f, "actor"),
                phone: get(&f, "phone"),
                email: get(&f, "email"),
                minor: get(&f, "minor") == "yes",
                scenes: u.map(|u| u.scenes.clone()).unwrap_or_default(),
                eighths: u.map_or(0, |u| u.eighths),
            }
        })
        .collect();
    // Unfixed members get the lowest free numbers, biggest parts first.
    let mut taken: HashSet<u32> = out
        .iter()
        .filter(|c| c.number_fixed)
        .map(|c| c.number)
        .collect();
    let mut order: Vec<usize> = (0..out.len()).filter(|&i| !out[i].number_fixed).collect();
    order.sort_by(|&a, &b| {
        out[b]
            .eighths
            .cmp(&out[a].eighths)
            .then(out[b].scenes.len().cmp(&out[a].scenes.len()))
            .then(out[a].element.name.cmp(&out[b].element.name))
    });
    let mut next = 1;
    for i in order {
        while taken.contains(&next) {
            next += 1;
        }
        out[i].number = next;
        taken.insert(next);
    }
    out.sort_by_key(|c| (c.number, c.element.name.clone()));
    out
}

pub fn update_cast(doc: &Doc, element: Uuid, patch: &CastPatch) -> Result<()> {
    if let Some(n) = &patch.number
        && !n.trim().is_empty()
        && n.trim().parse::<u32>().map_or(true, |n| n == 0)
    {
        return Err(Error::Invalid(format!(
            "\"{}\" is not a cast number (use 1, 2, 3…)",
            n.trim()
        )));
    }
    let map = doc.get_or_insert_map(CAST);
    let minor = patch
        .minor
        .map(|m| if m { "yes".to_owned() } else { String::new() });
    write(
        doc,
        &map,
        &element.to_string(),
        &[
            ("minor", &minor),
            ("number", &patch.number),
            ("actor", &patch.actor),
            ("phone", &patch.phone),
            ("email", &patch.email),
        ],
    );
    Ok(())
}

// --- Locations ----------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Location {
    /// The set name as the script writes it ("KITCHEN").
    pub set: String,
    /// Scene numbers set there, in script order.
    pub scenes: Vec<String>,
    /// Where it is really filmed.
    pub address: String,
    pub contact: String,
    pub phone: String,
    pub parking: String,
    /// Nearest hospital, which every call sheet lists.
    pub hospital: String,
    pub notes: String,
    /// Location packets (pro tool): the filming permit, how to get in, and
    /// a link to a map that people paste.
    #[serde(default)]
    pub permit: String,
    #[serde(default)]
    pub directions: String,
    #[serde(default)]
    pub map_link: String,
    /// Where it is on the map ("45.52310, -122.67650"), for sunrise, sunset,
    /// and the optional lookups. Typed, found by address lookup, or read
    /// from the map link.
    #[serde(default)]
    pub position: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LocationPatch {
    pub address: Option<String>,
    pub contact: Option<String>,
    pub phone: Option<String>,
    pub parking: Option<String>,
    pub hospital: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub permit: Option<String>,
    #[serde(default)]
    pub directions: Option<String>,
    #[serde(default)]
    pub map_link: Option<String>,
    #[serde(default)]
    pub position: Option<String>,
}

impl Location {
    /// Its position: the typed one, or else the one in its map link.
    pub fn lat_lon(&self) -> Option<crate::geo::LatLon> {
        crate::geo::parse_position(&self.position)
            .or_else(|| crate::geo::position_from_link(&self.map_link))
    }
}

pub fn set_key(set: &str) -> String {
    set.trim().to_uppercase()
}

/// Every set in the scripts (in order of first appearance) with its details.
pub fn locations(doc: &Doc, scenes: &[Scene]) -> Vec<Location> {
    let map = doc.get_or_insert_map(LOCATIONS);
    let txn = doc.transact();
    let mut order: Vec<String> = Vec::new();
    let mut by_set: HashMap<String, Vec<String>> = HashMap::new();
    for s in scenes {
        let key = set_key(&s.set);
        if key.is_empty() {
            continue;
        }
        if !by_set.contains_key(&key) {
            order.push(key.clone());
        }
        by_set.entry(key).or_default().push(s.number.clone());
    }
    // Sets people dragged into place come first, in that order; the rest
    // follow in script order.
    let placed = |set: &String| {
        get(&read(&txn, &map, set), "order")
            .parse::<u32>()
            .unwrap_or(u32::MAX)
    };
    order.sort_by_key(|s| placed(s));
    order
        .into_iter()
        .map(|set| {
            let f = read(&txn, &map, &set);
            Location {
                scenes: by_set.remove(&set).unwrap_or_default(),
                address: get(&f, "address"),
                contact: get(&f, "contact"),
                phone: get(&f, "phone"),
                parking: get(&f, "parking"),
                hospital: get(&f, "hospital"),
                notes: get(&f, "notes"),
                permit: get(&f, "permit"),
                directions: get(&f, "directions"),
                map_link: get(&f, "map_link"),
                position: get(&f, "position"),
                set,
            }
        })
        .collect()
}

pub fn update_location(doc: &Doc, set: &str, patch: &LocationPatch) -> Result<()> {
    let key = set_key(set);
    if key.is_empty() {
        return Err(Error::Invalid("a location needs a set name".into()));
    }
    let map = doc.get_or_insert_map(LOCATIONS);
    write(
        doc,
        &map,
        &key,
        &[
            ("address", &patch.address),
            ("contact", &patch.contact),
            ("phone", &patch.phone),
            ("parking", &patch.parking),
            ("hospital", &patch.hospital),
            ("notes", &patch.notes),
            ("permit", &patch.permit),
            ("directions", &patch.directions),
            ("map_link", &patch.map_link),
            ("position", &patch.position),
        ],
    );
    Ok(())
}

// --- Crew -----------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrewMember {
    pub id: Uuid,
    pub name: String,
    /// Job title, such as "Director of photography".
    pub role: String,
    /// Department, such as "Camera".
    pub department: String,
    pub phone: String,
    pub email: String,
}

/// One entry per person, for lists people read (call sheets, the contact
/// sheet). Someone with several jobs, like a producer who also directs, has
/// a crew line per job; here they appear once, in their first line's place,
/// with every job ("Producer, Director") and the first phone and email given.
/// The entry keeps the first line's id, so a call time set for them sticks.
pub fn one_per_person(crew: Vec<CrewMember>) -> Vec<CrewMember> {
    let mut out: Vec<CrewMember> = Vec::new();
    for c in crew {
        let key = c.name.trim().to_lowercase();
        match out
            .iter_mut()
            .find(|o| !key.is_empty() && o.name.trim().to_lowercase() == key)
        {
            Some(o) => {
                let role = c.role.trim();
                if !role.is_empty() && !o.role.split(", ").any(|r| r.eq_ignore_ascii_case(role)) {
                    o.role = if o.role.trim().is_empty() {
                        role.to_owned()
                    } else {
                        format!("{}, {role}", o.role)
                    };
                }
                for (mine, theirs) in [
                    (&mut o.phone, &c.phone),
                    (&mut o.email, &c.email),
                    (&mut o.department, &c.department),
                ] {
                    if mine.trim().is_empty() {
                        *mine = theirs.clone();
                    }
                }
            }
            None => out.push(c),
        }
    }
    out
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CrewPatch {
    pub name: Option<String>,
    pub role: Option<String>,
    pub department: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
}

/// Crew in the order people dragged them into; anyone not placed yet
/// follows, sorted by department, then role, then name.
pub fn crew(doc: &Doc) -> Vec<CrewMember> {
    let map = doc.get_or_insert_map(CREW);
    let txn = doc.transact();
    let mut placed: HashMap<Uuid, u32> = HashMap::new();
    let mut out: Vec<CrewMember> = map
        .keys(&txn)
        .filter_map(|k| {
            let id = Uuid::parse_str(k).ok()?;
            let f = read(&txn, &map, k);
            if let Ok(n) = get(&f, "order").parse::<u32>() {
                placed.insert(id, n);
            }
            Some(CrewMember {
                id,
                name: get(&f, "name"),
                role: get(&f, "role"),
                department: get(&f, "department"),
                phone: get(&f, "phone"),
                email: get(&f, "email"),
            })
        })
        .collect();
    out.sort_by_key(|c| {
        (
            placed.get(&c.id).copied().unwrap_or(u32::MAX),
            c.department.to_lowercase(),
            c.role.to_lowercase(),
            c.name.to_lowercase(),
            c.id,
        )
    });
    out
}

pub fn add_crew(doc: &Doc, patch: &CrewPatch) -> Result<Uuid> {
    if patch.name.as_deref().is_none_or(|n| n.trim().is_empty()) {
        return Err(Error::Invalid("a crew member needs a name".into()));
    }
    let id = Uuid::new_v4();
    update_crew_fields(doc, id, patch);
    Ok(id)
}

pub fn update_crew(doc: &Doc, id: Uuid, patch: &CrewPatch) -> Result<()> {
    let map = doc.get_or_insert_map(CREW);
    if map.get(&doc.transact(), &id.to_string()).is_none() {
        return Err(Error::Invalid(format!("no crew member with id {id}")));
    }
    if patch.name.as_deref().is_some_and(|n| n.trim().is_empty()) {
        return Err(Error::Invalid("a crew member needs a name".into()));
    }
    update_crew_fields(doc, id, patch);
    Ok(())
}

fn update_crew_fields(doc: &Doc, id: Uuid, patch: &CrewPatch) {
    let map = doc.get_or_insert_map(CREW);
    write(
        doc,
        &map,
        &id.to_string(),
        &[
            ("name", &patch.name),
            ("role", &patch.role),
            ("department", &patch.department),
            ("phone", &patch.phone),
            ("email", &patch.email),
        ],
    );
}

pub fn remove_crew(doc: &Doc, id: Uuid) -> bool {
    let map = doc.get_or_insert_map(CREW);
    map.remove(&mut doc.transact_mut(), &id.to_string())
        .is_some()
}

/// Saves a dragged order: each key's position, counted from 1, under `field`.
fn save_order(doc: &Doc, map: &MapRef, keys: &[String], field: &str) {
    for (i, k) in keys.iter().enumerate() {
        write(doc, map, k, &[(field, &Some((i + 1).to_string()))]);
    }
}

impl crate::workspace::Workspace {
    /// Puts the cast in this order, numbering them 1, 2, 3… (the cast ID
    /// numbers on call sheets), and fixes those numbers.
    pub fn reorder_cast(&mut self, elements: &[Uuid]) -> Result<Vec<CastMember>> {
        let current = self.cast_list()?;
        let mut keys: Vec<String> = elements
            .iter()
            .filter(|e| current.iter().any(|c| c.element.id == **e))
            .map(Uuid::to_string)
            .collect();
        // Anyone left out keeps their place after the ones given.
        for c in &current {
            let k = c.element.id.to_string();
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
        let map = self.catalog.doc().get_or_insert_map(CAST);
        save_order(self.catalog.doc(), &map, &keys, "number");
        self.persist_catalog()?;
        self.cast_list()
    }

    pub fn reorder_crew(&mut self, ids: &[Uuid]) -> Result<Vec<CrewMember>> {
        let current = self.crew();
        let mut keys: Vec<String> = ids
            .iter()
            .filter(|i| current.iter().any(|c| c.id == **i))
            .map(Uuid::to_string)
            .collect();
        for c in &current {
            let k = c.id.to_string();
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
        let map = self.catalog.doc().get_or_insert_map(CREW);
        save_order(self.catalog.doc(), &map, &keys, "order");
        self.persist_catalog()?;
        Ok(self.crew())
    }

    pub fn reorder_locations(&mut self, sets: &[String]) -> Result<Vec<Location>> {
        let current = self.locations();
        let mut keys: Vec<String> = sets
            .iter()
            .map(|s| set_key(s))
            .filter(|k| current.iter().any(|l| &l.set == k))
            .collect();
        for l in &current {
            if !keys.contains(&l.set) {
                keys.push(l.set.clone());
            }
        }
        let map = self.catalog.doc().get_or_insert_map(LOCATIONS);
        save_order(self.catalog.doc(), &map, &keys, "order");
        self.persist_catalog()?;
        Ok(self.locations())
    }

    fn all_scenes(&self) -> Vec<Scene> {
        self.script_ids()
            .into_iter()
            .filter_map(|id| self.scripts.get(&id))
            .flat_map(crate::script::scenes)
            .collect()
    }

    pub fn cast_list(&self) -> Result<Vec<CastMember>> {
        Ok(cast_list(
            self.catalog.doc(),
            &self.catalog.elements(),
            &self.index.element_usage()?,
        ))
    }

    pub fn update_cast(&mut self, element: Uuid, patch: &CastPatch) -> Result<Vec<CastMember>> {
        match self.catalog.get(element) {
            Some(e) if e.category == "cast" => {}
            _ => return Err(Error::UnknownElement(element.to_string())),
        }
        update_cast(self.catalog.doc(), element, patch)?;
        self.persist_catalog()?;
        self.cast_list()
    }

    pub fn locations(&self) -> Vec<Location> {
        locations(self.catalog.doc(), &self.all_scenes())
    }

    pub fn update_location(&mut self, set: &str, patch: &LocationPatch) -> Result<Vec<Location>> {
        update_location(self.catalog.doc(), set, patch)?;
        self.persist_catalog()?;
        Ok(self.locations())
    }

    pub fn crew(&self) -> Vec<CrewMember> {
        crew(self.catalog.doc())
    }

    pub fn add_crew(&mut self, patch: &CrewPatch) -> Result<Vec<CrewMember>> {
        add_crew(self.catalog.doc(), patch)?;
        self.persist_catalog()?;
        Ok(self.crew())
    }

    pub fn update_crew(&mut self, id: Uuid, patch: &CrewPatch) -> Result<Vec<CrewMember>> {
        update_crew(self.catalog.doc(), id, patch)?;
        self.persist_catalog()?;
        Ok(self.crew())
    }

    pub fn remove_crew(&mut self, id: Uuid) -> Result<Vec<CrewMember>> {
        let name = self
            .crew()
            .into_iter()
            .find(|c| c.id == id)
            .map(|c| c.name)
            .unwrap_or_default();
        self.remember_removed(CREW, id, name);
        remove_crew(self.catalog.doc(), id);
        self.persist_catalog()?;
        Ok(self.crew())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn el(name: &str) -> Element {
        Element {
            id: Uuid::new_v4(),
            category: "cast".into(),
            name: name.into(),
            notes: String::new(),
            from_script: false,
            in_post: false,
        }
    }

    fn usage(e: &Element, scenes: &[&str], eighths: u32) -> ElementUsage {
        ElementUsage {
            element: e.id.to_string(),
            scenes: scenes.iter().map(|s| s.to_string()).collect(),
            eighths,
        }
    }

    #[test]
    fn cast_numbers_follow_part_size_unless_fixed() {
        let doc = Doc::new();
        let (mara, hale, dog) = (el("MARA"), el("HALE"), el("DOG"));
        let els = [mara.clone(), hale.clone(), dog.clone()];
        let u = [usage(&mara, &["1", "2"], 20), usage(&hale, &["2"], 6)];
        let list = cast_list(&doc, &els, &u);
        let names: Vec<_> = list
            .iter()
            .map(|c| (c.number, c.element.name.as_str()))
            .collect();
        assert_eq!(names, [(1, "MARA"), (2, "HALE"), (3, "DOG")]);

        // Fix Hale as 1: Mara takes the next free number.
        update_cast(
            &doc,
            hale.id,
            &CastPatch {
                number: Some("1".into()),
                actor: Some(" Sam Lee ".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let list = cast_list(&doc, &els, &u);
        let names: Vec<_> = list
            .iter()
            .map(|c| (c.number, c.element.name.as_str(), c.number_fixed))
            .collect();
        assert_eq!(
            names,
            [(1, "HALE", true), (2, "MARA", false), (3, "DOG", false)]
        );
        assert_eq!(list[0].actor, "Sam Lee");
        assert!(
            update_cast(
                &doc,
                hale.id,
                &CastPatch {
                    number: Some("zero".into()),
                    ..Default::default()
                }
            )
            .is_err()
        );
        update_cast(
            &doc,
            hale.id,
            &CastPatch {
                number: Some(String::new()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(!cast_list(&doc, &els, &u).iter().any(|c| c.number_fixed));
    }

    #[test]
    fn locations_from_sets() {
        let doc = Doc::new();
        let scene = |n: &str, set: &str| Scene {
            sid: n.into(),
            number: n.into(),
            heading: String::new(),
            int_ext: None,
            set: set.into(),
            time: None,
            eighths: 1,
            tags: vec![],
            speaking: vec![],
            revised: Vec::new(),
            synopsis: String::new(),
        };
        let scenes = [
            scene("1", "Kitchen"),
            scene("2", "STREET"),
            scene("3", "KITCHEN"),
        ];
        update_location(
            &doc,
            "kitchen",
            &LocationPatch {
                address: Some("12 Elm St".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let l = locations(&doc, &scenes);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].set, "KITCHEN");
        assert_eq!(l[0].scenes, ["1", "3"]);
        assert_eq!(l[0].address, "12 Elm St");
        assert_eq!(l[1].address, "");

        // Dragged order wins over script order.
        let map = doc.get_or_insert_map(LOCATIONS);
        save_order(&doc, &map, &["STREET".into()], "order");
        let l = locations(&doc, &scenes);
        assert_eq!(
            (l[0].set.as_str(), l[1].set.as_str()),
            ("STREET", "KITCHEN")
        );
        assert_eq!(l[1].address, "12 Elm St");
    }

    #[test]
    fn dragged_order_for_crew_and_cast() {
        let doc = Doc::new();
        let p = |n: &str, d: &str| CrewPatch {
            name: Some(n.into()),
            department: Some(d.into()),
            ..Default::default()
        };
        let a = add_crew(&doc, &p("Ana", "Camera")).unwrap();
        let b = add_crew(&doc, &p("Bo", "Art")).unwrap();
        let names = |doc: &Doc| crew(doc).iter().map(|c| c.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&doc), ["Bo", "Ana"]);
        let map = doc.get_or_insert_map(CREW);
        save_order(&doc, &map, &[a.to_string(), b.to_string()], "order");
        let c = add_crew(&doc, &p("Cy", "Art")).unwrap();
        assert_eq!(names(&doc), ["Ana", "Bo", "Cy"]);
        let _ = c;

        let (m, h) = (el("MARA"), el("HALE"));
        let els = [m.clone(), h.clone()];
        let u = [usage(&m, &["1", "2"], 16), usage(&h, &["1"], 8)];
        assert_eq!(cast_list(&doc, &els, &u)[0].element.name, "MARA");
        let map = doc.get_or_insert_map(CAST);
        save_order(&doc, &map, &[h.id.to_string(), m.id.to_string()], "number");
        let list = cast_list(&doc, &els, &u);
        assert_eq!(
            (
                list[0].element.name.as_str(),
                list[0].number,
                list[0].number_fixed
            ),
            ("HALE", 1, true)
        );
        assert_eq!(list[1].number, 2);
    }

    #[test]
    fn crew_add_update_remove() {
        let doc = Doc::new();
        assert!(add_crew(&doc, &CrewPatch::default()).is_err());
        let id = add_crew(
            &doc,
            &CrewPatch {
                name: Some("Ana".into()),
                department: Some("Camera".into()),
                ..Default::default()
            },
        )
        .unwrap();
        update_crew(
            &doc,
            id,
            &CrewPatch {
                role: Some("DP".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let c = crew(&doc);
        assert_eq!(
            (
                c[0].name.as_str(),
                c[0].role.as_str(),
                c[0].department.as_str()
            ),
            ("Ana", "DP", "Camera")
        );
        assert!(remove_crew(&doc, id));
        assert!(crew(&doc).is_empty());
        assert!(update_crew(&doc, id, &CrewPatch::default()).is_err());
    }

    #[test]
    fn one_line_per_person_with_every_job() {
        let line = |name: &str, role: &str, phone: &str| CrewMember {
            id: Uuid::new_v4(),
            name: name.into(),
            role: role.into(),
            department: String::new(),
            phone: phone.into(),
            email: String::new(),
        };
        let first = line("Jo Park", "Producer", "");
        let id = first.id;
        let out = one_per_person(vec![
            first,
            line("Ana", "Gaffer", "555-0101"),
            line("jo park ", "Director", "555-0199"),
            line("Jo Park", "Director", ""),
        ]);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].id, id);
        assert_eq!(out[0].role, "Producer, Director");
        assert_eq!(out[0].phone, "555-0199");
        assert_eq!(out[1].name, "Ana");
    }
}
