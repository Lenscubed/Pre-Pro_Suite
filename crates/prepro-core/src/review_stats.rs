//! Suggestion quality: how many suggestions people accepted, moved to
//! another category, or rejected, by category and by where they came from
//! (the word list alone, or the tagging model). The editor counts each
//! review step in the script document's `review_stats` map, keyed
//! `source|category|outcome`; nothing leaves the production.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use yrs::{Any, Map, Out, ReadTxn, Transact};

use crate::workspace::Workspace;

pub const REVIEW_STATS: &str = "review_stats";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewStat {
    pub category: String,
    /// "words" (the word list) or "model" (found or checked by the model).
    pub source: String,
    pub accepted: u64,
    /// Accepted, but as another category.
    pub changed: u64,
    pub rejected: u64,
}

fn count(v: &Out) -> u64 {
    match v {
        Out::Any(Any::Number(n)) => n.as_f64().filter(|n| *n > 0.0).map_or(0, |n| n as u64),
        _ => 0,
    }
}

impl Workspace {
    /// Review counts from every script, by category and source.
    pub fn review_stats(&self) -> Vec<ReviewStat> {
        let mut out: BTreeMap<(String, String), ReviewStat> = BTreeMap::new();
        for id in self.script_ids() {
            let Ok(doc) = self.script(id) else { continue };
            // Read-only, so it is safe while a caller holds a transaction.
            let txn = doc.transact();
            let Some(map) = txn.get_map(REVIEW_STATS) else {
                continue;
            };
            for (key, v) in map.iter(&txn) {
                let mut parts = key.splitn(3, '|');
                let (Some(source), Some(category), Some(outcome)) =
                    (parts.next(), parts.next(), parts.next())
                else {
                    continue;
                };
                if !matches!(source, "words" | "model") {
                    continue;
                }
                let s = out
                    .entry((category.to_owned(), source.to_owned()))
                    .or_insert_with(|| ReviewStat {
                        category: category.to_owned(),
                        source: source.to_owned(),
                        ..Default::default()
                    });
                let n = count(&v);
                match outcome {
                    "accepted" => s.accepted += n,
                    "changed" => s.changed += n,
                    "rejected" => s.rejected += n,
                    _ => {}
                }
            }
        }
        out.into_values().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_add_up_across_scripts() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "Night").unwrap();
        let a = ws
            .import_script("INT. KITCHEN - NIGHT\n\nMara waits.\n", "One")
            .unwrap()
            .document
            .id;
        let b = ws
            .import_script("INT. BUS - NIGHT\n\nRain.\n", "Two")
            .unwrap()
            .document
            .id;
        for (id, n) in [(a, 2.0), (b, 3.0)] {
            let doc = ws.script(id).unwrap();
            let map = doc.get_or_insert_map(REVIEW_STATS);
            let mut txn = doc.transact_mut();
            map.insert(&mut txn, "words|props|accepted", n);
            map.insert(&mut txn, "model|props|rejected", 1.0);
            map.insert(&mut txn, "junk", 9.0);
        }
        let stats = ws.review_stats();
        assert_eq!(
            stats,
            vec![
                ReviewStat {
                    category: "props".into(),
                    source: "model".into(),
                    rejected: 2,
                    ..Default::default()
                },
                ReviewStat {
                    category: "props".into(),
                    source: "words".into(),
                    accepted: 5,
                    ..Default::default()
                },
            ]
        );
    }
}
