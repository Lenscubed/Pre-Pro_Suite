//! What this computer may change, when the project syncs through a server
//! that hands out access per person. The server checks every change; this
//! side refuses early so nobody types into something that will be thrown
//! away, and explains why in plain words.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::catalog::Catalog;
use crate::error::{Error, Result};
use crate::project::DocumentKind;
use crate::stripboard::Stripboard;
use crate::workspace::Workspace;

/// One person's access to a project. Nothing ticked means view only.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Access {
    /// Edits everything, renames the project, changes breakdown colors and
    /// manages who has access.
    #[serde(default)]
    pub producer: bool,
    /// The screenplay text.
    #[serde(default)]
    pub script: bool,
    /// Breakdown elements, cast, crew, locations, shot lists and equipment.
    #[serde(default)]
    pub breakdown: bool,
    /// The stripboard and schedule (and call sheets, unless `call_sheets` says).
    #[serde(default)]
    pub schedule: bool,
    // Finer, per-paperwork settings. Left out, each follows the broad area
    // it used to be part of (`breakdown` or `schedule`), so older settings
    // keep working.
    /// Cast, crew, and locations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub people: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot_list: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storyboards: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equipment: Option<bool>,
    /// Call sheets and production reports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call_sheets: Option<bool>,
}

/// One kind of paperwork someone may be allowed to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Area {
    Script,
    Breakdown,
    People,
    ShotList,
    Storyboards,
    Equipment,
    Schedule,
    CallSheets,
}

impl Area {
    pub const ALL: [Area; 8] = [
        Area::Script,
        Area::Breakdown,
        Area::People,
        Area::ShotList,
        Area::Storyboards,
        Area::Equipment,
        Area::Schedule,
        Area::CallSheets,
    ];

    /// The words for it in a sentence ("you can view the shot list").
    pub fn label(self) -> &'static str {
        match self {
            Area::Script => "the script",
            Area::Breakdown => "the breakdown",
            Area::People => "cast, crew, and locations",
            Area::ShotList => "the shot list",
            Area::Storyboards => "the storyboards",
            Area::Equipment => "the equipment list",
            Area::Schedule => "the stripboard and schedule",
            Area::CallSheets => "the call sheets and production reports",
        }
    }

    /// Which area a top-level part of a document belongs to; `None` for
    /// parts anyone may change (comments, who opened a call sheet).
    pub fn of_root(kind: DocumentKind, root: &str) -> Option<Area> {
        Some(match kind {
            DocumentKind::Script => Area::Script,
            DocumentKind::Catalog => match root {
                "cast" | "crew" | "locations" => Area::People,
                "shots" | "shot_order" => Area::ShotList,
                "frames" => Area::Storyboards,
                "equipment" | "overheads" => Area::Equipment,
                "estimates" => Area::Schedule,
                _ => Area::Breakdown,
            },
            DocumentKind::Stripboard => match root {
                "calls" | "published" | "reports" | "exhibit_g" => Area::CallSheets,
                "opened" => return None,
                _ => Area::Schedule,
            },
            DocumentKind::CallSheet => Area::CallSheets,
            DocumentKind::ShotList => Area::ShotList,
            DocumentKind::Storyboard => Area::Storyboards,
            DocumentKind::EquipmentList => Area::Equipment,
            _ => return None,
        })
    }
}

/// A crew role from the built-in list, with the access it starts with.
/// People are invited by role; the producer can still adjust their access.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrewRole {
    pub role: String,
    pub department: String,
    /// What the job is, in plain English.
    pub explains: String,
    #[serde(default)]
    pub access: Access,
}

const CREW_ROLES_JSON: &str = include_str!("crew_roles.json");

/// The built-in crew roles, shared with the UI.
pub fn crew_roles() -> Vec<CrewRole> {
    serde_json::from_str(CREW_ROLES_JSON).expect("crew_roles.json is valid")
}

impl Access {
    /// What a role starts with. Roles not on the list (any name people
    /// type) start as view only.
    pub fn for_role(role: &str) -> Access {
        let role = role.trim();
        crew_roles()
            .into_iter()
            .find(|r| r.role.eq_ignore_ascii_case(role))
            .map(|r| r.access)
            .unwrap_or_default()
    }

    pub const FULL: Access = Access {
        producer: true,
        script: true,
        breakdown: true,
        schedule: true,
        people: None,
        shot_list: None,
        storyboards: None,
        equipment: None,
        call_sheets: None,
    };

    /// Whether they may change one kind of paperwork.
    pub fn area(&self, area: Area) -> bool {
        self.producer
            || match area {
                Area::Script => self.script,
                Area::Breakdown => self.breakdown,
                Area::People => self.people.unwrap_or(self.breakdown),
                Area::ShotList => self.shot_list.unwrap_or(self.breakdown),
                Area::Storyboards => self.storyboards.unwrap_or(self.breakdown),
                Area::Equipment => self.equipment.unwrap_or(self.breakdown),
                Area::Schedule => self.schedule,
                Area::CallSheets => self.call_sheets.unwrap_or(self.schedule),
            }
    }

    /// Lets them change (or only view) one kind of paperwork.
    pub fn set_area(&mut self, area: Area, on: bool) {
        match area {
            Area::Script => self.script = on,
            Area::Breakdown => self.breakdown = on,
            Area::People => self.people = Some(on),
            Area::ShotList => self.shot_list = Some(on),
            Area::Storyboards => self.storyboards = Some(on),
            Area::Equipment => self.equipment = Some(on),
            Area::Schedule => self.schedule = on,
            Area::CallSheets => self.call_sheets = Some(on),
        }
    }

    /// Whether they may change any part of a document of this kind; parts
    /// are then checked one by one (`can_edit_root`).
    pub fn can_edit(&self, kind: DocumentKind) -> bool {
        match kind {
            // Everyone may comment, even people who only view.
            DocumentKind::Comments => true,
            DocumentKind::Catalog => [
                Area::Breakdown,
                Area::People,
                Area::ShotList,
                Area::Storyboards,
                Area::Equipment,
                Area::Schedule,
            ]
            .into_iter()
            .any(|a| self.area(a)),
            DocumentKind::Stripboard => self.area(Area::Schedule) || self.area(Area::CallSheets),
            _ => Area::of_root(kind, "").is_some_and(|a| self.area(a)) || self.producer,
        }
    }

    /// Whether they may change one top-level part of a document.
    pub fn can_edit_root(&self, kind: DocumentKind, root: &str) -> bool {
        match Area::of_root(kind, root) {
            Some(a) => self.area(a),
            None => kind == DocumentKind::Comments || self.can_edit(kind),
        }
    }

    /// Plain-English summary, e.g. "Script and schedule".
    pub fn describe(&self) -> String {
        if self.producer {
            return "Producer (edits everything)".into();
        }
        let mut parts: Vec<&str> = Vec::new();
        let fine = [
            self.people,
            self.shot_list,
            self.storyboards,
            self.equipment,
            self.call_sheets,
        ]
        .iter()
        .any(Option::is_some);
        if !fine {
            if self.script {
                parts.push("the script");
            }
            if self.breakdown {
                parts.push("the breakdown and lists");
            }
            if self.schedule {
                parts.push("the schedule and call sheets");
            }
        } else {
            parts = Area::ALL
                .into_iter()
                .filter(|a| self.area(*a))
                .map(Area::label)
                .collect();
        }
        match parts.len() {
            0 => "View only".into(),
            1 => format!("Edits {}", parts[0]),
            _ => {
                let last = parts.pop().unwrap_or_default();
                format!("Edits {} and {last}", parts.join(", "))
            }
        }
    }
}

fn what(kind: DocumentKind) -> &'static str {
    match kind {
        DocumentKind::Script => "the script",
        DocumentKind::Catalog => "the breakdown and lists",
        DocumentKind::Stripboard | DocumentKind::CallSheet => "the schedule and call sheets",
        _ => "this paperwork",
    }
}

pub(crate) fn refused_area(area: Area) -> Error {
    Error::ReadOnly(format!(
        "you can view {} but not change it; ask your producer for edit access",
        area.label()
    ))
}

pub(crate) fn refused(kind: DocumentKind) -> Error {
    Error::ReadOnly(format!(
        "you can view {} but not change it; ask your producer for edit access",
        what(kind)
    ))
}

impl Workspace {
    /// Limits what this computer may change. `None` lifts every limit
    /// (no server, or a project that isn't shared).
    /// Sets what this computer may change, and remembers it with this
    /// computer's settings so the limits hold after a restart, offline too.
    pub fn set_access(&mut self, access: Option<Access>) {
        self.access = access;
        let root = self.project().root().to_path_buf();
        if let Ok(mut s) = crate::device::load(&root)
            && s.access != access
        {
            s.access = access;
            let _ = crate::device::save(&root, &s);
        }
    }

    pub fn access(&self) -> Option<Access> {
        self.access
    }

    pub fn can_edit(&self, kind: DocumentKind) -> bool {
        self.access.is_none_or(|a| a.can_edit(kind))
    }

    /// Kinds of paperwork this computer may only look at, for the UI.
    pub fn read_only_kinds(&self) -> Vec<DocumentKind> {
        let Some(a) = self.access else {
            return Vec::new();
        };
        [
            (DocumentKind::Script, Area::Script),
            (DocumentKind::Catalog, Area::Breakdown),
            (DocumentKind::Stripboard, Area::Schedule),
        ]
        .into_iter()
        .filter(|(_, area)| !a.area(*area))
        .map(|(k, _)| k)
        .collect()
    }

    /// Kinds of paperwork this computer may only look at, one by one.
    pub fn read_only_areas(&self) -> Vec<Area> {
        let Some(a) = self.access else {
            return Vec::new();
        };
        Area::ALL.into_iter().filter(|x| !a.area(*x)).collect()
    }

    pub(crate) fn require(&self, kind: DocumentKind) -> Result<()> {
        if self.can_edit(kind) {
            Ok(())
        } else {
            Err(refused(kind))
        }
    }

    pub(crate) fn require_producer(&self) -> Result<()> {
        if self.access.is_none_or(|a| a.producer) {
            Ok(())
        } else {
            Err(Error::ReadOnly(
                "only the producer can change this; ask them to do it".into(),
            ))
        }
    }

    /// Saves a changed document, or, if this computer may not change it,
    /// puts it back the way it was on disk and says why.
    pub(crate) fn commit(&mut self, id: Uuid, kind: DocumentKind) -> Result<()> {
        let roots = self.outbox.take_touched(id);
        let denied = match self.access {
            None => None,
            Some(a) if !a.can_edit(kind) => Some(refused(kind)),
            // Allowed in this document, but maybe not in every part changed.
            Some(a) => roots
                .iter()
                .filter_map(|r| Area::of_root(kind, r))
                .find(|area| !a.area(*area))
                .map(refused_area),
        };
        let Some(denied) = denied else {
            if let Some(doc) = self.doc_by_id(id) {
                self.project.save_doc(id, doc)?;
            }
            return Ok(());
        };
        self.outbox.forget(id);
        let doc = self.project.load_doc(id)?;
        self.outbox.watch(id, &doc);
        match kind {
            DocumentKind::Catalog => self.catalog = Catalog::new(doc),
            DocumentKind::Stripboard => self.stripboard = Some((id, Stripboard::new(doc))),
            DocumentKind::Script => {
                self.scripts.insert(id, doc);
            }
            DocumentKind::Comments => self.comments = Some((id, doc)),
            _ => {}
        }
        Err(denied)
    }

    /// The local copy of a document, replaced by the server's. Used when the
    /// server refused changes made here (access was taken away while this
    /// computer was offline).
    pub fn replace_doc(&mut self, id: Uuid, full_state: &[u8]) -> Result<()> {
        let kind = self
            .project
            .manifest()
            .documents
            .iter()
            .find(|d| d.id == id)
            .map(|d| d.kind)
            .ok_or_else(|| Error::UnknownDocument(id.to_string()))?;
        let doc = crate::script::new_doc();
        {
            use yrs::Transact;
            use yrs::updates::decoder::Decode;
            let update = yrs::Update::decode_v1(full_state)
                .map_err(|_| Error::BadDocument(id.to_string()))?;
            doc.transact_mut_with(crate::sync::REMOTE)
                .apply_update(update)
                .map_err(|_| Error::BadDocument(id.to_string()))?;
        }
        self.project.save_doc(id, &doc)?;
        self.outbox.forget(id);
        self.outbox.watch(id, &doc);
        match kind {
            DocumentKind::Catalog => self.catalog = Catalog::new(doc),
            DocumentKind::Stripboard => self.stripboard = Some((id, Stripboard::new(doc))),
            DocumentKind::Script => {
                self.scripts.insert(id, doc);
            }
            DocumentKind::Comments => self.comments = Some((id, doc)),
            _ => {}
        }
        self.reindex_pub()
    }
}

/// Which documents in a set of kinds a person may not change, for the server.
pub fn denied_kinds(access: &Access) -> HashSet<DocumentKind> {
    [
        DocumentKind::Catalog,
        DocumentKind::Script,
        DocumentKind::Stripboard,
        DocumentKind::ShotList,
        DocumentKind::Storyboard,
        DocumentKind::EquipmentList,
        DocumentKind::CallSheet,
        DocumentKind::Comments,
    ]
    .into_iter()
    .filter(|k| !access.can_edit(*k))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_give_their_starting_access() {
        let roles = crew_roles();
        assert!(roles.len() > 10);
        assert_eq!(Access::for_role("producer"), Access::FULL);
        let ad = Access::for_role(" 2nd Assistant Director ");
        assert!(ad.schedule && !ad.script && !ad.producer);
        assert_eq!(Access::for_role("Gaffer"), Access::default());
        assert_eq!(Access::for_role("Dolly wrangler"), Access::default());
        // Only the producer role is a producer.
        assert_eq!(roles.iter().filter(|r| r.access.producer).count(), 1);
    }

    #[test]
    fn view_only_changes_are_refused_and_undone() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "X").unwrap();
        ws.add_element("props", "Revolver", "").unwrap();
        ws.set_sync_enabled(true);
        ws.take_outgoing();
        ws.set_access(Some(Access {
            schedule: true,
            ..Default::default()
        }));
        let err = ws.add_element("props", "Pocket watch", "").unwrap_err();
        assert!(matches!(err, Error::ReadOnly(_)), "{err}");
        assert_eq!(ws.elements().len(), 1);
        assert!(ws.take_outgoing().is_empty());
        assert!(ws.set_palette(crate::default_palette()).is_err());
        // The schedule is theirs.
        ws.add_shoot_day("2027-01-04").unwrap();
        assert_eq!(ws.board().days.len(), 1);
        assert_eq!(
            ws.read_only_kinds(),
            vec![DocumentKind::Script, DocumentKind::Catalog]
        );
        assert!(
            ws.import_script("INT. A - DAY\n\nHi.\n", "x").is_err(),
            "no new scripts"
        );
    }

    #[test]
    fn finer_access_checks_each_kind_of_paperwork() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "X").unwrap();
        ws.add_element("props", "Revolver", "").unwrap();
        // A camera person: the shot list and storyboards, nothing else.
        let mut a = Access::default();
        a.set_area(Area::ShotList, true);
        a.set_area(Area::Storyboards, true);
        ws.set_access(Some(a));
        assert!(a.can_edit(DocumentKind::Catalog));
        let err = ws.add_element("props", "Pocket watch", "").unwrap_err();
        assert!(err.to_string().contains("the breakdown"), "{err}");
        assert_eq!(ws.elements().len(), 1, "undone");
        let err = ws
            .add_crew(&crate::people::CrewPatch {
                name: Some("Ana".into()),
                ..Default::default()
            })
            .unwrap_err();
        assert!(
            err.to_string().contains("cast, crew, and locations"),
            "{err}"
        );
        assert!(ws.crew().is_empty());

        // Older settings still mean what they did.
        let old: Access = serde_json::from_str(r#"{"breakdown":true}"#).unwrap();
        assert!(old.area(Area::Equipment) && old.area(Area::People) && !old.area(Area::CallSheets));
        let mut sched = Access {
            schedule: true,
            ..Default::default()
        };
        assert!(sched.area(Area::CallSheets));
        sched.set_area(Area::CallSheets, false);
        assert!(!sched.can_edit_root(DocumentKind::Stripboard, "calls"));
        assert!(sched.can_edit_root(DocumentKind::Stripboard, "days"));
        assert!(sched.can_edit_root(DocumentKind::Comments, "comments"));
        assert_eq!(sched.describe(), "Edits the stripboard and schedule");
    }

    #[test]
    fn describes_access_in_plain_words() {
        assert_eq!(Access::default().describe(), "View only");
        let a = Access {
            script: true,
            schedule: true,
            ..Default::default()
        };
        assert_eq!(
            a.describe(),
            "Edits the script and the schedule and call sheets"
        );
        assert!(Access::FULL.can_edit(DocumentKind::Catalog));
    }
}

#[cfg(test)]
mod roots_tests {
    use yrs::updates::decoder::Decode;
    use yrs::{Doc, Map, MapPrelim, ReadTxn, StateVector, Transact, Update};

    #[test]
    fn an_update_names_the_parts_it_changes() {
        let a = Doc::new();
        let els = a.get_or_insert_map("elements");
        let crew = a.get_or_insert_map("crew");
        {
            let mut t = a.transact_mut();
            els.insert(&mut t, "x", MapPrelim::default());
            crew.insert(&mut t, "c", "Ana");
        }
        let b = Doc::new();
        let full = a
            .transact()
            .encode_state_as_update_v1(&StateVector::default());
        b.transact_mut()
            .apply_update(Update::decode_v1(&full).unwrap())
            .unwrap();
        let before = a.transact().state_vector();
        {
            let mut t = a.transact_mut();
            if let Some(yrs::Out::YMap(m)) = els.get(&t, "x") {
                m.insert(&mut t, "name", "Teapot");
            }
        }
        let update = a.transact().encode_state_as_update_v1(&before);
        let roots = crate::sync::roots_touched(&b, &update).unwrap();
        assert_eq!(roots.into_iter().collect::<Vec<_>>(), ["elements"]);
    }

    #[test]
    fn workspace_updates_name_their_parts() {
        use crate::workspace::Workspace;
        let dir = tempfile::tempdir().unwrap();
        let mut a = Workspace::create(dir.path().join("a"), "X").unwrap();
        a.add_element("props", "Revolver", "").unwrap();
        let b =
            Workspace::create_from_manifest(dir.path().join("b"), a.project().manifest()).unwrap();
        let mut b = b;
        let id = a.project().catalog_id();
        b.apply_remote(&[(id, a.full_state(id).unwrap())]).unwrap();
        a.set_sync_enabled(true);
        a.take_outgoing();
        a.add_element("props", "Teapot", "").unwrap();
        let out = a.take_outgoing();
        let (_, up) = out.iter().find(|(d, _)| *d == id).unwrap();
        let roots = b.roots_touched(id, up).unwrap();
        assert!(roots.contains("elements"), "{roots:?}");
    }
}
