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
    /// The stripboard, schedule and call sheets.
    #[serde(default)]
    pub schedule: bool,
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
    };

    pub fn can_edit(&self, kind: DocumentKind) -> bool {
        self.producer
            || match kind {
                DocumentKind::Script => self.script,
                DocumentKind::Catalog => self.breakdown,
                DocumentKind::Stripboard | DocumentKind::CallSheet => self.schedule,
                // Everyone may comment, even people who only view.
                DocumentKind::Comments => true,
                _ => false,
            }
    }

    /// Plain-English summary, e.g. "Script and schedule".
    pub fn describe(&self) -> String {
        if self.producer {
            return "Producer (edits everything)".into();
        }
        let mut parts = Vec::new();
        if self.script {
            parts.push("the script");
        }
        if self.breakdown {
            parts.push("the breakdown and lists");
        }
        if self.schedule {
            parts.push("the schedule and call sheets");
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

pub(crate) fn refused(kind: DocumentKind) -> Error {
    Error::ReadOnly(format!(
        "you can view {} but not change it; ask your producer for edit access",
        what(kind)
    ))
}

impl Workspace {
    /// Limits what this computer may change. `None` lifts every limit
    /// (no server, or a project that isn't shared).
    pub fn set_access(&mut self, access: Option<Access>) {
        self.access = access;
    }

    pub fn access(&self) -> Option<Access> {
        self.access
    }

    pub fn can_edit(&self, kind: DocumentKind) -> bool {
        self.access.is_none_or(|a| a.can_edit(kind))
    }

    /// Kinds of paperwork this computer may only look at, for the UI.
    pub fn read_only_kinds(&self) -> Vec<DocumentKind> {
        [
            DocumentKind::Script,
            DocumentKind::Catalog,
            DocumentKind::Stripboard,
        ]
        .into_iter()
        .filter(|k| !self.can_edit(*k))
        .collect()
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
        if self.can_edit(kind) {
            if let Some(doc) = self.doc_by_id(id) {
                self.project.save_doc(id, doc)?;
            }
            return Ok(());
        }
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
        Err(refused(kind))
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
