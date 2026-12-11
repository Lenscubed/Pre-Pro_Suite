//! Day out of days: a chart of which shoot days each cast member works.
//!
//! Work days come from the stripboard (a character in a scene on that day).
//! Everything else is worked out from them, the way schedulers mark it:
//!
//! - `SW` start work (first day), `W` work, `WF` work finish (last day),
//!   `SWF` when someone works a single day.
//! - `H` hold: a day between work days when they're paid but not shooting.
//! - `T` travel, marked by a person on a day they don't work.
//! - `D` drop: a person can drop someone between work days instead of
//!   holding them; the days after are empty until they come back, and that
//!   day shows `PW` (pick up work), or `PWF` if it's also their last.
//!
//! Marks a person sets live in the stripboard document, so they sync with
//! the schedule and need schedule access to change.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::types::ToJson;
use yrs::{Any, Doc, Map, MapRef, Transact};

use crate::board::BoardStrip;
use crate::error::{Error, Result};
use crate::workspace::Workspace;

const DOOD: &str = "dood";

/// A mark a person can set on a day someone doesn't work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DoodMark {
    Travel,
    Hold,
    Drop,
}

impl DoodMark {
    fn code(self) -> &'static str {
        match self {
            DoodMark::Travel => "T",
            DoodMark::Hold => "H",
            DoodMark::Drop => "D",
        }
    }

    fn from_code(s: &str) -> Option<Self> {
        match s {
            "T" => Some(DoodMark::Travel),
            "H" => Some(DoodMark::Hold),
            "D" => Some(DoodMark::Drop),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoodDay {
    pub id: Uuid,
    /// `YYYY-MM-DD`, or empty when not set.
    pub date: String,
    /// "Day 3", or "2nd unit day 1".
    #[serde(default)]
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoodRow {
    /// The cast element, when the character is on the cast list.
    pub element: Option<Uuid>,
    pub number: Option<u32>,
    pub character: String,
    pub actor: String,
    /// One code per day, in day order: "SW", "W", "WF", "SWF", "PW", "PWF", "H",
    /// "T", "D" or "" (not needed).
    pub cells: Vec<String>,
    pub work: u32,
    pub hold: u32,
    pub travel: u32,
    /// Work, hold, and travel days together: the days to pay or plan for.
    pub total: u32,
    /// Date of the first and last day they work or travel; empty if unset.
    pub start: String,
    pub finish: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayOutOfDays {
    pub days: Vec<DoodDay>,
    pub rows: Vec<DoodRow>,
}

fn row_key(element: Option<Uuid>, character: &str) -> String {
    match element {
        Some(id) => id.to_string(),
        None => format!("name:{}", character.trim().to_uppercase()),
    }
}

fn marks_map(doc: &Doc) -> MapRef {
    doc.get_or_insert_map(DOOD)
}

fn read_marks(doc: &Doc) -> BTreeMap<String, DoodMark> {
    let map = marks_map(doc);
    let txn = doc.transact();
    map.iter(&txn)
        .filter_map(|(k, v)| match v.to_json(&txn) {
            Any::String(s) => DoodMark::from_code(&s).map(|m| (k.to_owned(), m)),
            _ => None,
        })
        .collect()
}

/// Works out one row's codes from the days they work and the marks set.
fn codes(work: &[bool], marks: &[Option<DoodMark>]) -> Vec<String> {
    let n = work.len();
    let first = work.iter().position(|w| *w);
    let last = work.iter().rposition(|w| *w);
    let mut out = vec![String::new(); n];
    let (Some(first), Some(last)) = (first, last) else {
        // Never works: only travel marks mean anything.
        for (i, m) in marks.iter().enumerate() {
            if *m == Some(DoodMark::Travel) {
                out[i] = "T".into();
            }
        }
        return out;
    };
    let mut dropped = false;
    for i in 0..n {
        let mark = marks[i];
        out[i] = if work[i] {
            let picked_up = std::mem::take(&mut dropped);
            match (i == first, i == last, picked_up) {
                (true, true, _) => "SWF",
                (true, false, _) => "SW",
                (false, true, true) => "PWF",
                (false, true, false) => "WF",
                (false, false, true) => "PW",
                (false, false, false) => "W",
            }
            .into()
        } else if mark == Some(DoodMark::Travel) {
            "T".into()
        } else if i > first && i < last {
            if mark == Some(DoodMark::Drop) {
                dropped = true;
                "D".into()
            } else if dropped {
                String::new()
            } else {
                "H".into()
            }
        } else if mark == Some(DoodMark::Hold) {
            // Held before they start or after they finish, e.g. on standby.
            "H".into()
        } else {
            String::new()
        };
    }
    out
}

impl Workspace {
    pub fn day_out_of_days(&self) -> Result<DayOutOfDays> {
        let board = self.board();
        let members = self.cast_list()?;
        let marks = match &self.stripboard {
            Some((_, b)) => read_marks(b.doc()),
            None => BTreeMap::new(),
        };

        // Who works which day, keeping cast-list order for known characters.
        struct Acc {
            element: Option<Uuid>,
            number: Option<u32>,
            character: String,
            actor: String,
            work: Vec<bool>,
        }
        let n = board.days.len();
        let mut rows: Vec<Acc> = Vec::new();
        for (i, d) in board.days.iter().enumerate() {
            for s in &d.strips {
                let BoardStrip::Scene { scene } = s else {
                    continue;
                };
                for name in &scene.cast {
                    let m = members
                        .iter()
                        .find(|m| m.element.name.eq_ignore_ascii_case(name));
                    let character = m.map_or(name.clone(), |m| m.element.name.clone());
                    let idx = match rows
                        .iter()
                        .position(|r| r.character.eq_ignore_ascii_case(&character))
                    {
                        Some(idx) => idx,
                        None => {
                            rows.push(Acc {
                                element: m.map(|m| m.element.id),
                                number: m.map(|m| m.number).filter(|n| *n > 0),
                                character,
                                actor: m.map(|m| m.actor.clone()).unwrap_or_default(),
                                work: vec![false; n],
                            });
                            rows.len() - 1
                        }
                    };
                    rows[idx].work[i] = true;
                }
            }
        }
        // Cast-list members who aren't scheduled yet still get a row.
        for m in &members {
            if !rows
                .iter()
                .any(|r| r.character.eq_ignore_ascii_case(&m.element.name))
            {
                rows.push(Acc {
                    element: Some(m.element.id),
                    number: Some(m.number).filter(|n| *n > 0),
                    character: m.element.name.clone(),
                    actor: m.actor.clone(),
                    work: vec![false; n],
                });
            }
        }
        rows.sort_by(|a, b| {
            (a.number.unwrap_or(u32::MAX), &a.character)
                .cmp(&(b.number.unwrap_or(u32::MAX), &b.character))
        });

        let days: Vec<DoodDay> = board
            .days
            .iter()
            .map(|d| DoodDay {
                id: d.id,
                date: d.date.clone(),
                label: d.label(),
            })
            .collect();
        let rows = rows
            .into_iter()
            .map(|r| {
                let key = row_key(r.element, &r.character);
                let row_marks: Vec<Option<DoodMark>> = days
                    .iter()
                    .map(|d| marks.get(&format!("{}|{key}", d.id)).copied())
                    .collect();
                let cells = codes(&r.work, &row_marks);
                let count = |f: &dyn Fn(&str) -> bool| cells.iter().filter(|c| f(c)).count() as u32;
                let work = count(&|c| matches!(c, "SW" | "W" | "WF" | "SWF" | "PW" | "PWF"));
                let hold = count(&|c| c == "H");
                let travel = count(&|c| c == "T");
                let used: Vec<usize> = cells
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| {
                        matches!(c.as_str(), "SW" | "W" | "WF" | "SWF" | "PW" | "PWF" | "T")
                    })
                    .map(|(i, _)| i)
                    .collect();
                let date_at =
                    |i: Option<&usize>| i.map(|i| days[*i].date.clone()).unwrap_or_default();
                DoodRow {
                    element: r.element,
                    number: r.number,
                    character: r.character,
                    actor: r.actor,
                    start: date_at(used.first()),
                    finish: date_at(used.last()),
                    cells,
                    work,
                    hold,
                    travel,
                    total: work + hold + travel,
                }
            })
            .collect();
        Ok(DayOutOfDays { days, rows })
    }

    /// Sets or clears (`None`) a travel, hold or drop mark for one person on
    /// one day. Marks on days they work are kept but don't show.
    pub fn set_dood_mark(
        &mut self,
        day: Uuid,
        element: Option<Uuid>,
        character: &str,
        mark: Option<DoodMark>,
    ) -> Result<DayOutOfDays> {
        if !self.board().days.iter().any(|d| d.id == day) {
            return Err(Error::Invalid(format!("no shoot day with id {day}")));
        }
        if element.is_none() && character.trim().is_empty() {
            return Err(Error::Invalid("say whose day this is".into()));
        }
        let key = format!("{day}|{}", row_key(element, character));
        self.change_board(|b| {
            let map = marks_map(b.doc());
            let mut txn = b.doc().transact_mut();
            match mark {
                Some(m) => {
                    map.insert(&mut txn, key, m.code());
                }
                None => {
                    map.remove(&mut txn, &key);
                }
            }
            Ok(())
        })?;
        self.day_out_of_days()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<bool> {
        s.chars().map(|c| c == 'w').collect()
    }

    #[test]
    fn codes_follow_scheduling_convention() {
        let none = vec![None; 6];
        assert_eq!(codes(&w("-w--w-"), &none), ["", "SW", "H", "H", "WF", ""]);
        assert_eq!(codes(&w("--w---"), &none), ["", "", "SWF", "", "", ""]);
        assert_eq!(codes(&w("ww-w-w"), &none), ["SW", "W", "H", "W", "H", "WF"]);
        let mut m = none.clone();
        m[0] = Some(DoodMark::Travel);
        m[2] = Some(DoodMark::Drop);
        m[5] = Some(DoodMark::Hold);
        assert_eq!(codes(&w("-w--ww"), &m), ["T", "SW", "D", "", "PW", "WF"]);
        let mut m = none.clone();
        m[5] = Some(DoodMark::Hold);
        assert_eq!(codes(&w("-w-w--"), &m), ["", "SW", "H", "WF", "", "H"]);
        assert_eq!(codes(&w("------"), &none), ["", "", "", "", "", ""]);
    }

    #[test]
    fn chart_from_the_stripboard() {
        let script = "INT. KITCHEN - NIGHT\n\nHALE\nHi.\n\nEXT. STREET - DAY\n\nRain.\n\nINT. HALL - NIGHT\n\nHALE\nBye.\n";
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "Test").unwrap();
        ws.import_script(script, "s").unwrap();
        // On the cast list: only cast reaches the stripboard.
        let on_cast = ws.add_element("cast", "Hale", "").unwrap();
        for date in ["2027-01-04", "2027-01-05", "2027-01-06"] {
            ws.add_shoot_day(date).unwrap();
        }
        let b = ws.board();
        let (d1, d2, d3) = (b.days[0].id, b.days[1].id, b.days[2].id);
        let sids: Vec<String> = b.unscheduled.iter().map(|s| s.sid.clone()).collect();
        ws.move_strip(&sids[0], Some(d1), 0).unwrap();
        ws.move_strip(&sids[1], Some(d2), 0).unwrap();
        ws.move_strip(&sids[2], Some(d3), 0).unwrap();

        let dood = ws.day_out_of_days().unwrap();
        assert_eq!(dood.days.len(), 3);
        let hale = dood.rows.iter().find(|r| r.character == "Hale").unwrap();
        assert_eq!(hale.cells, ["SW", "H", "WF"]);
        assert_eq!((hale.work, hale.hold, hale.total), (2, 1, 3));
        assert_eq!(
            (hale.start.as_str(), hale.finish.as_str()),
            ("2027-01-04", "2027-01-06")
        );

        let dood = ws
            .set_dood_mark(d2, Some(on_cast.id), "hale", Some(DoodMark::Drop))
            .unwrap();
        let hale = dood.rows.iter().find(|r| r.character == "Hale").unwrap();
        assert_eq!(hale.cells, ["SW", "D", "PWF"]);
        let dood = ws
            .set_dood_mark(d2, Some(on_cast.id), "HALE", None)
            .unwrap();
        assert_eq!(dood.rows[0].cells[1], "H");
        assert!(
            ws.set_dood_mark(Uuid::new_v4(), None, "HALE", None)
                .is_err()
        );
    }
}
