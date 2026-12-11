//! Actor time sheets (advanced tool), modeled on SAG-AFTRA's Exhibit G:
//! the performers' production time report each union shoot day needs.
//! It starts from the day's call sheet (who works, their planned call) and
//! the day out of days (start, work, finish codes); people type the actual
//! times. The app only counts meal penalties from those times.
//!
//! Fields live in the stripboard document's "exhibit_g" map, one nested map
//! per day, like the daily report.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::Transact;

use crate::callsheet::{cast_key, day_fields, set_day_fields};
use crate::error::{Error, Result};
use crate::rest::parse_time;
use crate::workspace::Workspace;

pub(crate) const EXHIBIT_G: &str = "exhibit_g";

/// The times and notes typed for one performer, in form order.
pub const TIME_FIELDS: [&str; 10] = [
    "makeup_in",
    "on_set",
    "meal1_out",
    "meal1_in",
    "meal2_out",
    "meal2_in",
    "dismissed",
    "makeup_out",
    "stunt",
    "outfits",
];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorTimes {
    pub element: Option<Uuid>,
    pub number: Option<u32>,
    pub character: String,
    pub actor: String,
    /// From the day out of days: "SW", "W", "WF", "SWF", "PW", "PWF", or "H".
    pub status: String,
    /// Planned, from the call sheet.
    pub called: String,
    /// Reported to makeup or wardrobe.
    pub makeup_in: String,
    /// Reported on set.
    pub on_set: String,
    pub meal1_out: String,
    pub meal1_in: String,
    pub meal2_out: String,
    pub meal2_in: String,
    /// Dismissed on set.
    pub dismissed: String,
    /// Out of makeup or wardrobe.
    pub makeup_out: String,
    /// A stunt adjustment, as typed.
    pub stunt: String,
    /// How many outfits, as typed.
    pub outfits: String,
    /// Meal penalties from the typed times; `None` until there's a start time.
    pub penalties: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExhibitG {
    pub day: Uuid,
    pub day_number: usize,
    pub day_count: usize,
    pub second_unit: bool,
    pub date: String,
    pub production: String,
    pub rows: Vec<ActorTimes>,
    pub penalties: u32,
}

/// Fields to change; `None` leaves a field as it is.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActorTimesPatch {
    pub makeup_in: Option<String>,
    pub on_set: Option<String>,
    pub meal1_out: Option<String>,
    pub meal1_in: Option<String>,
    pub meal2_out: Option<String>,
    pub meal2_in: Option<String>,
    pub dismissed: Option<String>,
    pub makeup_out: Option<String>,
    pub stunt: Option<String>,
    pub outfits: Option<String>,
}

/// Meal penalties by the basic rule: a meal of at least 30 minutes is due
/// within 6 hours of the first call, and again within 6 hours of the end of
/// the last meal. Each half hour late, or part of one, is one penalty.
/// Times are minutes after midnight in the order they happened; a time
/// earlier than the one before is taken as after midnight.
pub fn meal_penalties(start: u32, meals: &[(u32, u32)], end: Option<u32>) -> u32 {
    let mut last = start;
    let mut later = |t: u32| {
        let mut t = t;
        while t < last {
            t += 24 * 60;
        }
        last = t;
        t
    };
    let late = |at: u32, due: u32| if at > due { (at - due).div_ceil(30) } else { 0 };
    let mut due = start + 6 * 60;
    let mut n = 0;
    for &(out, back) in meals {
        let out = later(out);
        let back = later(back);
        n += late(out, due);
        if back >= out + 30 {
            due = back + 6 * 60;
        }
    }
    if let Some(end) = end {
        n += late(later(end), due);
    }
    n
}

fn penalties_of(r: &ActorTimes) -> Option<u32> {
    let start = [&r.makeup_in, &r.on_set]
        .into_iter()
        .filter_map(|t| parse_time(t))
        .min()?;
    let meals: Vec<(u32, u32)> = [(&r.meal1_out, &r.meal1_in), (&r.meal2_out, &r.meal2_in)]
        .into_iter()
        .filter_map(|(o, i)| Some((parse_time(o)?, parse_time(i)?)))
        .collect();
    let end = [&r.dismissed, &r.makeup_out]
        .into_iter()
        .filter_map(|t| parse_time(t))
        .max();
    Some(meal_penalties(start, &meals, end))
}

impl Workspace {
    fn exhibit_fields(&self, day: Uuid) -> BTreeMap<String, String> {
        match &self.stripboard {
            Some((_, b)) => {
                // Get the map before opening a read transaction: creating it writes.
                let map = b.doc().get_or_insert_map(EXHIBIT_G);
                day_fields(&b.doc().transact(), &map, day)
            }
            None => BTreeMap::new(),
        }
    }

    pub fn exhibit_g(&self, day: Uuid) -> Result<ExhibitG> {
        let sheet = self.call_sheet(day)?;
        let fields = self.exhibit_fields(day);
        let dood = self.day_out_of_days()?;
        let col = dood.days.iter().position(|d| d.id == day);
        let rows: Vec<ActorTimes> = sheet
            .cast
            .iter()
            .map(|c| {
                let key = cast_key(c.element, &c.character);
                let f = |k: &str| {
                    fields
                        .get(&format!("{key}:{k}"))
                        .cloned()
                        .unwrap_or_default()
                };
                let status = dood
                    .rows
                    .iter()
                    .find(|r| match (r.element, c.element) {
                        (Some(a), Some(b)) => a == b,
                        _ => r.character.eq_ignore_ascii_case(&c.character),
                    })
                    .and_then(|r| col.and_then(|i| r.cells.get(i)).cloned())
                    .unwrap_or_default();
                let mut r = ActorTimes {
                    element: c.element,
                    number: c.number,
                    character: c.character.clone(),
                    actor: c.actor.clone(),
                    status,
                    called: sheet.cast_time_text(c),
                    makeup_in: f("makeup_in"),
                    on_set: f("on_set"),
                    meal1_out: f("meal1_out"),
                    meal1_in: f("meal1_in"),
                    meal2_out: f("meal2_out"),
                    meal2_in: f("meal2_in"),
                    dismissed: f("dismissed"),
                    makeup_out: f("makeup_out"),
                    stunt: f("stunt"),
                    outfits: f("outfits"),
                    penalties: None,
                };
                r.penalties = penalties_of(&r);
                r
            })
            .collect();
        Ok(ExhibitG {
            day,
            day_number: sheet.day_number,
            day_count: sheet.day_count,
            second_unit: sheet.second_unit,
            date: sheet.date.clone(),
            production: sheet.production.clone(),
            penalties: rows.iter().filter_map(|r| r.penalties).sum(),
            rows,
        })
    }

    /// Changes one performer's times on a day.
    pub fn set_actor_times(
        &mut self,
        day: Uuid,
        element: Option<Uuid>,
        character: &str,
        p: &ActorTimesPatch,
    ) -> Result<ExhibitG> {
        if !self.board().days.iter().any(|d| d.id == day) {
            return Err(Error::Invalid(format!("no shoot day with id {day}")));
        }
        let key = cast_key(element, character);
        let values = [
            &p.makeup_in,
            &p.on_set,
            &p.meal1_out,
            &p.meal1_in,
            &p.meal2_out,
            &p.meal2_in,
            &p.dismissed,
            &p.makeup_out,
            &p.stunt,
            &p.outfits,
        ];
        let fields: Vec<(String, &Option<String>)> = TIME_FIELDS
            .iter()
            .zip(values)
            .map(|(k, v)| (format!("{key}:{k}"), v))
            .collect();
        self.change_board(|b| {
            set_day_fields(b.doc(), EXHIBIT_G, day, &fields);
            Ok(())
        })?;
        self.exhibit_g(day)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_meal_penalties_by_the_half_hour() {
        let h = |h: u32, m: u32| h * 60 + m;
        // Lunch on time: none.
        assert_eq!(
            meal_penalties(h(7, 0), &[(h(12, 30), h(13, 0))], Some(h(18, 0))),
            0
        );
        // Lunch 31 minutes late: two.
        assert_eq!(meal_penalties(h(7, 0), &[(h(13, 31), h(14, 1))], None), 2);
        // No meal at all, dismissed 7 hours in: two.
        assert_eq!(meal_penalties(h(7, 0), &[], Some(h(14, 0))), 2);
        // A 20 minute meal doesn't reset the clock.
        assert_eq!(
            meal_penalties(h(7, 0), &[(h(12, 0), h(12, 20))], Some(h(13, 30))),
            1
        );
        // Second meal due 6 hours after the first ends, past midnight.
        assert_eq!(
            meal_penalties(h(18, 0), &[(h(23, 30), h(0, 0))], Some(h(6, 30))),
            1
        );
    }

    #[test]
    fn fills_from_the_call_sheet_and_keeps_typed_times() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "T").unwrap();
        ws.import_script("INT. BUS - NIGHT\n\nMARA\nHi.\n", "s")
            .unwrap();
        // On the cast list: only cast reaches the stripboard.
        let mara = ws.add_element("cast", "Mara", "").unwrap();
        ws.add_shoot_day("2027-01-04").unwrap();
        let b = ws.board();
        let day = b.days[0].id;
        ws.move_strip(&b.unscheduled[0].sid.clone(), Some(day), 0)
            .unwrap();

        let g = ws.exhibit_g(day).unwrap();
        assert_eq!(g.rows.len(), 1);
        assert_eq!(g.rows[0].character, "Mara");
        assert_eq!(g.rows[0].status, "SWF");
        assert_eq!(g.rows[0].penalties, None);

        let g = ws
            .set_actor_times(
                day,
                Some(mara.id),
                "Mara",
                &ActorTimesPatch {
                    makeup_in: Some("6am".into()),
                    meal1_out: Some("12:45 PM".into()),
                    meal1_in: Some("1:15 PM".into()),
                    dismissed: Some("5pm".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(g.rows[0].makeup_in, "6am");
        assert_eq!(g.rows[0].penalties, Some(2));
        assert_eq!(g.penalties, 2);
    }
}
