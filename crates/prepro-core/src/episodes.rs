//! TV episodes (a pro tool): each imported script can be an episode of a
//! series, with an episode number such as "101" or "3". Scenes from every
//! episode share one stripboard, so a location used by three episodes can be
//! shot in one go (called cross-boarding). With the tool on, scene numbers
//! show their episode, like "101/12", so scene 12 of two episodes can't be
//! mixed up.
//!
//! The episode number lives in the script document itself, so it travels
//! with the script and only people who may edit the script can change it.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::{Any, Doc, Map, Out, Transact};

use crate::error::{Error, Result};
use crate::project::DocumentKind;
use crate::workspace::Workspace;

/// The pro feature key in `pro_features.json`.
pub const FEATURE: &str = "tv_episodes";
const META: &str = "episode";
const NUMBER: &str = "number";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Episode {
    pub script: Uuid,
    /// The script's title, such as "Pilot".
    pub title: String,
    /// "101", "3" and so on; empty while not set.
    pub number: String,
}

/// The episode number stored in a script document, if any.
pub fn episode_number(doc: &Doc) -> Option<String> {
    let map = doc.get_or_insert_map(META);
    let txn = doc.transact();
    match map.get(&txn, NUMBER) {
        Some(Out::Any(Any::String(s))) if !s.trim().is_empty() => Some(s.to_string()),
        _ => None,
    }
}

fn set_number(doc: &Doc, number: &str) {
    let map = doc.get_or_insert_map(META);
    let mut txn = doc.transact_mut();
    if number.is_empty() {
        map.remove(&mut txn, NUMBER);
    } else {
        map.insert(&mut txn, NUMBER, number);
    }
}

/// Orders episode numbers the way people read them: "2" before "10", and
/// numbered episodes before ones without a number.
pub fn compare_numbers(a: &str, b: &str) -> Ordering {
    match (a.is_empty(), b.is_empty()) {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        _ => {}
    }
    let lead = |s: &str| -> (Option<u64>, String) {
        let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
        let rest = s[digits.len()..].to_lowercase();
        (digits.parse().ok(), rest)
    };
    let (na, ra) = lead(a);
    let (nb, rb) = lead(b);
    match (na, nb) {
        (Some(x), Some(y)) => x.cmp(&y).then(ra.cmp(&rb)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => a.to_lowercase().cmp(&b.to_lowercase()),
    }
}

impl Workspace {
    /// Every script with its episode number, in episode order.
    pub fn episodes(&self) -> Vec<Episode> {
        let manifest = self.project.manifest();
        let mut list: Vec<Episode> = manifest
            .documents
            .iter()
            .filter(|d| d.kind == DocumentKind::Script)
            .map(|d| Episode {
                script: d.id,
                title: d.title.clone(),
                number: self
                    .scripts
                    .get(&d.id)
                    .and_then(episode_number)
                    .unwrap_or_default(),
            })
            .collect();
        // A stable sort keeps import order for scripts without a number.
        list.sort_by(|a, b| compare_numbers(&a.number, &b.number));
        list
    }

    /// Sets (or, with an empty string, clears) a script's episode number.
    pub fn set_episode(&mut self, script: Uuid, number: &str) -> Result<Vec<Episode>> {
        self.require(DocumentKind::Script)?;
        let number = number.trim();
        if number.chars().count() > 12 {
            return Err(Error::Invalid(
                "keep the episode number short, like 101 or 3".into(),
            ));
        }
        if !number.is_empty()
            && self
                .episodes()
                .iter()
                .any(|e| e.script != script && e.number.eq_ignore_ascii_case(number))
        {
            return Err(Error::Invalid(format!(
                "another script is already episode {number}"
            )));
        }
        set_number(self.script_doc(script)?, number);
        self.save_script_pub(script)?;
        Ok(self.episodes())
    }

    /// Whether scene numbers should show their episode.
    pub(crate) fn episodes_on(&self) -> bool {
        self.pro_on(FEATURE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::ProTools;

    #[test]
    fn episode_numbers_sort_like_people_read_them() {
        let mut v = vec!["10", "", "2", "101", "1b", "1a", "Pilot"];
        v.sort_by(|a, b| compare_numbers(a, b));
        assert_eq!(v, ["1a", "1b", "2", "10", "101", "Pilot", ""]);
    }

    #[test]
    fn episodes_cross_board_with_labelled_scenes() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "Show").unwrap();
        let a = ws
            .import_script("Title: Second\n\nINT. DINER - DAY\n\nCoffee.\n", "a")
            .unwrap()
            .document
            .id;
        let b = ws
            .import_script("Title: Pilot\n\nINT. DINER - NIGHT\n\nPie.\n", "b")
            .unwrap()
            .document
            .id;
        ws.set_episode(a, "102").unwrap();
        let eps = ws.set_episode(b, " 101 ").unwrap();
        assert_eq!(
            eps.iter().map(|e| e.number.as_str()).collect::<Vec<_>>(),
            ["101", "102"]
        );
        assert!(ws.set_episode(a, "101").is_err(), "numbers are unique");
        assert!(ws.set_episode(a, "1234567890123").is_err());

        // Off: scenes keep their plain numbers, in import order.
        let board = ws.board();
        assert!(board.unscheduled.iter().all(|s| s.episode.is_none()));
        assert_eq!(board.unscheduled[0].script, a);

        // On: episode order, and every number shows its episode.
        ws.set_pro(ProTools {
            enabled: true,
            features: vec![FEATURE.into()],
            ..Default::default()
        })
        .unwrap();
        let board = ws.board();
        let shown: Vec<String> = board.unscheduled.iter().map(|s| s.shown_number()).collect();
        assert_eq!(shown, ["101/1", "102/1"]);

        // Clearing a number drops the label, and survives reopening.
        ws.set_episode(a, "").unwrap();
        drop(ws);
        let ws = Workspace::open(dir.path().join("p")).unwrap();
        let eps = ws.episodes();
        assert_eq!(eps[0].number, "101");
        assert_eq!(eps[1].number, "");
        assert_eq!(ws.board().unscheduled[1].shown_number(), "1");
    }
}
