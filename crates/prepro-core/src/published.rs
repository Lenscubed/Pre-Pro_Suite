//! Published call sheets (pro tool). Publishing freezes a copy of a day's
//! call sheet as a numbered version; the phone view shows crew the latest
//! published copy and records when each person first opened it.
//!
//! Both live in the stripboard document: "published" maps
//! `"{day}|{version:04}"` to the frozen copy as JSON, and "opened" maps
//! `"{day}|{version:04}|{name, lowercased}"` to who opened it and when.
//! Map keys make two publishes at once land as two entries, never a
//! half-written one.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::types::ToJson;
use yrs::{Any, Doc, Map, MapRef, Transact};

use crate::callsheet::CallSheet;
use crate::error::{Error, Result};
use crate::workspace::Workspace;

const PUBLISHED: &str = "published";
const OPENED: &str = "opened";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedSheet {
    pub day: Uuid,
    pub version: u32,
    /// RFC 3339.
    pub published_at: String,
    pub by: String,
    pub sheet: CallSheet,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opened {
    pub name: String,
    /// RFC 3339, the first time they opened this version.
    pub at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedVersion {
    pub version: u32,
    pub published_at: String,
    pub by: String,
    pub opened: Vec<Opened>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Publishing {
    pub day: Uuid,
    /// Newest first.
    pub versions: Vec<PublishedVersion>,
    /// The call sheet changed since the latest version was published.
    pub changed: bool,
    /// People on the latest version who haven't opened it yet.
    pub not_opened: Vec<String>,
}

fn maps(doc: &Doc) -> (MapRef, MapRef) {
    (
        doc.get_or_insert_map(PUBLISHED),
        doc.get_or_insert_map(OPENED),
    )
}

fn key(day: Uuid, version: u32) -> String {
    format!("{day}|{version:04}")
}

fn name_key(name: &str) -> String {
    name.trim().to_lowercase()
}

/// Every published copy in a document, oldest first.
fn read_published(doc: &Doc) -> Vec<PublishedSheet> {
    let (published, _) = maps(doc);
    let txn = doc.transact();
    let mut all: Vec<PublishedSheet> = published
        .iter(&txn)
        .filter_map(|(_, v)| match v.to_json(&txn) {
            Any::String(s) => serde_json::from_str(&s).ok(),
            _ => None,
        })
        .collect();
    all.sort_by_key(|p| (p.day, p.version));
    all
}

fn read_opened(doc: &Doc, day: Uuid, version: u32) -> Vec<Opened> {
    let (_, opened) = maps(doc);
    let txn = doc.transact();
    let prefix = format!("{}|", key(day, version));
    let mut list: Vec<Opened> = opened
        .iter(&txn)
        .filter(|(k, _)| k.starts_with(&prefix))
        .filter_map(|(_, v)| match v.to_json(&txn) {
            Any::String(s) => serde_json::from_str(&s).ok(),
            _ => None,
        })
        .collect();
    list.sort_by(|a, b| a.at.cmp(&b.at).then(a.name.cmp(&b.name)));
    list
}

/// Everyone named on a sheet: crew, then actors.
fn people_on(sheet: &CallSheet) -> Vec<String> {
    let mut seen = BTreeSet::new();
    sheet
        .crew
        .iter()
        .map(|c| c.member.name.clone())
        .chain(sheet.cast.iter().map(|c| c.actor.clone()))
        .filter(|n| !n.trim().is_empty() && seen.insert(name_key(n)))
        .collect()
}

fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

impl Workspace {
    fn published_for(&self, day: Uuid) -> Vec<PublishedSheet> {
        self.stripboard
            .as_ref()
            .map(|(_, b)| read_published(b.doc()))
            .unwrap_or_default()
            .into_iter()
            .filter(|p| p.day == day)
            .collect()
    }

    /// Every published version's day and number, to spot new ones.
    /// Shoot days whose call sheet has been sent out at least once.
    pub fn sent_call_sheets(&self) -> Vec<Uuid> {
        let mut days: Vec<Uuid> = self.published_keys().into_iter().map(|(d, _)| d).collect();
        days.dedup();
        days
    }

    pub fn published_keys(&self) -> BTreeSet<(Uuid, u32)> {
        self.stripboard
            .as_ref()
            .map(|(_, b)| read_published(b.doc()))
            .unwrap_or_default()
            .into_iter()
            .map(|p| (p.day, p.version))
            .collect()
    }

    /// Freezes the day's call sheet as its next numbered version.
    pub fn publish_call_sheet(&mut self, day: Uuid, by: &str) -> Result<Publishing> {
        let sheet = self.call_sheet(day)?;
        let version = self
            .published_for(day)
            .iter()
            .map(|p| p.version)
            .max()
            .unwrap_or(0)
            + 1;
        let copy = PublishedSheet {
            day,
            version,
            published_at: now(),
            by: by.trim().chars().take(80).collect(),
            sheet,
        };
        let json = serde_json::to_string(&copy).map_err(|e| Error::Invalid(e.to_string()))?;
        self.change_board(|b| {
            let (published, _) = maps(b.doc());
            let mut txn = b.doc().transact_mut();
            published.insert(&mut txn, key(day, version), json);
            Ok(())
        })?;
        self.call_sheet_publishing(day)
    }

    /// Published versions of a day's call sheet and who opened them.
    pub fn call_sheet_publishing(&self, day: Uuid) -> Result<Publishing> {
        let live = self.call_sheet(day)?;
        let mut copies = self.published_for(day);
        copies.reverse();
        let doc = self.stripboard.as_ref().map(|(_, b)| b.doc());
        let versions: Vec<PublishedVersion> = copies
            .iter()
            .map(|p| PublishedVersion {
                version: p.version,
                published_at: p.published_at.clone(),
                by: p.by.clone(),
                opened: doc
                    .map(|d| read_opened(d, day, p.version))
                    .unwrap_or_default(),
            })
            .collect();
        let (changed, not_opened) = match (copies.first(), versions.first()) {
            (Some(latest), Some(v)) => {
                // Day numbers and the production title can shift without
                // anyone touching this day; compare what the crew reads.
                let mut frozen = latest.sheet.clone();
                frozen.day_count = live.day_count;
                frozen.production = live.production.clone();
                let opened: BTreeSet<String> = v.opened.iter().map(|o| name_key(&o.name)).collect();
                (
                    frozen != live,
                    people_on(&latest.sheet)
                        .into_iter()
                        .filter(|n| !opened.contains(&name_key(n)))
                        .collect(),
                )
            }
            _ => (false, Vec::new()),
        };
        Ok(Publishing {
            day,
            versions,
            changed,
            not_opened,
        })
    }

    pub fn published_call_sheet(&self, day: Uuid, version: u32) -> Result<PublishedSheet> {
        self.published_for(day)
            .into_iter()
            .find(|p| p.version == version)
            .ok_or_else(|| Error::Invalid(format!("no version {version} of that call sheet")))
    }

    pub fn latest_published_call_sheet(&self, day: Uuid) -> Option<PublishedSheet> {
        self.published_for(day).pop()
    }

    /// Records the first time a person opened a published version. Returns
    /// whether anything was written.
    pub fn record_call_sheet_opened(
        &mut self,
        day: Uuid,
        version: u32,
        name: &str,
    ) -> Result<bool> {
        let n = name.trim();
        if n.is_empty() {
            return Ok(false);
        }
        let Some((_, b)) = &self.stripboard else {
            return Ok(false);
        };
        let k = format!("{}|{}", key(day, version), name_key(n));
        let (_, opened) = maps(b.doc());
        if opened.get(&b.doc().transact(), &k).is_some() {
            return Ok(false);
        }
        let json = serde_json::to_string(&Opened {
            name: n.to_owned(),
            at: now(),
        })
        .map_err(|e| Error::Invalid(e.to_string()))?;
        self.change_board(|b| {
            let (_, opened) = maps(b.doc());
            let mut txn = b.doc().transact_mut();
            opened.insert(&mut txn, k, json);
            Ok(())
        })?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::callsheet::CallTimesPatch;
    use crate::people::CrewPatch;

    #[test]
    fn publish_track_and_republish() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "T").unwrap();
        ws.import_script("INT. BUS - NIGHT\n\nMARA\nHi.\n", "s")
            .unwrap();
        ws.add_shoot_day("2027-01-04").unwrap();
        let day = ws.board().days[0].id;
        for name in ["Ana", "Ben"] {
            ws.add_crew(&CrewPatch {
                name: Some(name.into()),
                ..Default::default()
            })
            .unwrap();
        }
        assert!(ws.call_sheet_publishing(day).unwrap().versions.is_empty());

        let p = ws.publish_call_sheet(day, "Jo").unwrap();
        assert_eq!(p.versions.len(), 1);
        assert_eq!(
            (p.versions[0].version, p.versions[0].by.as_str()),
            (1, "Jo")
        );
        assert!(!p.changed);
        assert_eq!(p.not_opened, ["Ana", "Ben"]);

        assert!(ws.record_call_sheet_opened(day, 1, "ana ").unwrap());
        assert!(!ws.record_call_sheet_opened(day, 1, "Ana").unwrap());
        let p = ws.call_sheet_publishing(day).unwrap();
        assert_eq!(p.versions[0].opened[0].name, "ana");
        assert_eq!(p.not_opened, ["Ben"]);

        // A change after publishing shows, and the frozen copy keeps the old time.
        ws.update_call_times(
            day,
            &CallTimesPatch {
                crew_call: Some("7am".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(ws.call_sheet_publishing(day).unwrap().changed);
        assert_eq!(
            ws.published_call_sheet(day, 1)
                .unwrap()
                .sheet
                .times
                .crew_call,
            ""
        );

        let p = ws.publish_call_sheet(day, "Jo").unwrap();
        assert_eq!(p.versions[0].version, 2);
        assert!(!p.changed);
        assert_eq!(p.not_opened.len(), 2);
        assert_eq!(
            ws.latest_published_call_sheet(day)
                .unwrap()
                .sheet
                .times
                .crew_call,
            "7am"
        );
        assert_eq!(ws.published_keys().len(), 2);
        assert!(ws.published_call_sheet(day, 9).is_err());
    }
}
