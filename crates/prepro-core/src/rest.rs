//! Rest and hours warnings (pro tool): flags when someone's next call
//! comes too soon after the last wrap (called turnaround), or a minor is
//! scheduled longer than their limit. These are warnings only: the
//! production enters its own limits, since union rules and child labor
//! laws differ from place to place.
//!
//! Times come from the call sheets, where people type them freely ("7am",
//! "7:30 PM", "19:30"). Days are compared only when both have dates and
//! the second is the day after the first.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::types::ToJson;
use yrs::{Any, Doc, Map, MapRef, Transact};

use crate::callsheet::CallSheet;
use crate::error::{Error, Result};
use crate::workspace::Workspace;

const RULES: &str = "rules";

/// The production's limits, in hours.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RestRules {
    /// Least rest for crew between wrap and their next call.
    pub crew_rest: f64,
    /// Least rest for cast between wrap and their next call.
    pub cast_rest: f64,
    /// Most hours a minor may be on the clock in a day, first call to wrap.
    pub minor_hours: f64,
}

impl Default for RestRules {
    fn default() -> Self {
        RestRules {
            crew_rest: 10.0,
            cast_rest: 12.0,
            minor_hours: 8.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleWarning {
    /// The day the problem shows up on (the later day for turnaround).
    pub day: Uuid,
    pub day_number: usize,
    /// "Day 3", or "2nd unit day 1".
    pub day_label: String,
    /// "Crew", a crew member's name, or a character and actor.
    pub who: String,
    /// What's wrong, in plain words.
    pub text: String,
}

/// Minutes after midnight for times as people type them: "7", "7am",
/// "7:30 PM", "19:30", "noon", "midnight". `None` if it isn't a time.
pub fn parse_time(s: &str) -> Option<u32> {
    let t = s.trim().to_lowercase().replace('.', "");
    match t.as_str() {
        "" => return None,
        "noon" => return Some(12 * 60),
        "midnight" => return Some(0),
        _ => {}
    }
    let (digits, suffix) = match t.find(|c: char| c.is_ascii_alphabetic()) {
        Some(i) => (t[..i].trim(), t[i..].trim()),
        None => (t.as_str(), ""),
    };
    let (h, m) = match digits.split_once(':') {
        Some((h, m)) => (h.trim().parse::<u32>().ok()?, m.trim().parse::<u32>().ok()?),
        None => (digits.parse::<u32>().ok()?, 0),
    };
    if m > 59 {
        return None;
    }
    let h = match suffix {
        "" => h,
        "am" | "a" => match h {
            12 => 0,
            1..=11 => h,
            _ => return None,
        },
        "pm" | "p" => match h {
            12 => 12,
            1..=11 => h + 12,
            _ => return None,
        },
        _ => return None,
    };
    (h < 24).then_some(h * 60 + m)
}

fn rules_map(doc: &Doc) -> MapRef {
    doc.get_or_insert_map(RULES)
}

fn hours(minutes: i64) -> String {
    let h = minutes as f64 / 60.0;
    if (h - h.round()).abs() < 0.01 {
        format!("{} h", h.round() as i64)
    } else {
        format!("{h:.1} h")
    }
}

/// Wrap as minutes after the day's start; a wrap earlier than the call
/// ran past midnight.
fn wrap_after(call: u32, wrap: u32) -> i64 {
    if wrap < call {
        i64::from(wrap) + 24 * 60
    } else {
        i64::from(wrap)
    }
}

impl Workspace {
    pub fn rest_rules(&self) -> RestRules {
        let Some((_, b)) = &self.stripboard else {
            return RestRules::default();
        };
        let map = rules_map(b.doc());
        let txn = b.doc().transact();
        let num = |k: &str, d: f64| match map.get(&txn, k).map(|v| v.to_json(&txn)) {
            Some(Any::Number(n)) => n.as_f64().filter(|n| *n > 0.0).unwrap_or(d),
            _ => d,
        };
        let d = RestRules::default();
        RestRules {
            crew_rest: num("crew_rest", d.crew_rest),
            cast_rest: num("cast_rest", d.cast_rest),
            minor_hours: num("minor_hours", d.minor_hours),
        }
    }

    pub fn set_rest_rules(&mut self, r: RestRules) -> Result<RestRules> {
        for (v, what) in [
            (r.crew_rest, "crew rest"),
            (r.cast_rest, "cast rest"),
            (r.minor_hours, "a minor's hours"),
        ] {
            if !(v > 0.0 && v <= 24.0) {
                return Err(Error::Invalid(format!(
                    "{what} must be between 0 and 24 hours"
                )));
            }
        }
        self.change_board(|b| {
            let map = rules_map(b.doc());
            let mut txn = b.doc().transact_mut();
            map.insert(&mut txn, "crew_rest", r.crew_rest);
            map.insert(&mut txn, "cast_rest", r.cast_rest);
            map.insert(&mut txn, "minor_hours", r.minor_hours);
            Ok(())
        })?;
        Ok(self.rest_rules())
    }

    /// Every rest and hours problem in the schedule, by day.
    pub fn schedule_warnings(&self) -> Result<Vec<ScheduleWarning>> {
        let rules = self.rest_rules();
        let minors: Vec<Uuid> = self
            .cast_list()?
            .into_iter()
            .filter(|c| c.minor)
            .map(|c| c.element.id)
            .collect();
        let sheets: Vec<CallSheet> = self
            .board()
            .days
            .iter()
            .map(|d| self.call_sheet(d.id))
            .collect::<Result<_>>()?;
        let mut out = Vec::new();
        let warn = |out: &mut Vec<ScheduleWarning>, s: &CallSheet, who: String, text: String| {
            out.push(ScheduleWarning {
                day: s.day,
                day_number: s.day_number,
                day_label: s.label(),
                who,
                text,
            })
        };
        let cast_call = |c: &crate::callsheet::CastCall, crew_call: Option<u32>| {
            [&c.pickup, &c.makeup, &c.on_set]
                .iter()
                .filter_map(|t| parse_time(t))
                .min()
                .or(crew_call)
        };

        for s in &sheets {
            // Minors: first call to wrap.
            let crew_call = parse_time(&s.times.crew_call);
            let Some(wrap) = parse_time(&s.times.wrap) else {
                continue;
            };
            for c in &s.cast {
                if !c.element.is_some_and(|e| minors.contains(&e)) {
                    continue;
                }
                let Some(call) = cast_call(c, crew_call) else {
                    continue;
                };
                let worked = wrap_after(call, wrap) - i64::from(call);
                if worked as f64 > rules.minor_hours * 60.0 {
                    warn(
                        &mut out,
                        s,
                        who_cast(c),
                        format!(
                            "is a minor scheduled for {} ({} to {} wrap); your limit is {}.",
                            hours(worked),
                            s.cast_time_text(c),
                            s.times.wrap.trim(),
                            hours((rules.minor_hours * 60.0) as i64)
                        ),
                    );
                }
            }
        }

        // Rest is counted within each unit's own run of days.
        let units: [Vec<&CallSheet>; 2] =
            [false, true].map(|u| sheets.iter().filter(|s| s.second_unit == u).collect());
        for pair in units.iter().flat_map(|u| u.windows(2)) {
            let (a, b) = (pair[0], pair[1]);
            let consecutive = match (
                NaiveDate::parse_from_str(&a.date, "%Y-%m-%d"),
                NaiveDate::parse_from_str(&b.date, "%Y-%m-%d"),
            ) {
                (Ok(x), Ok(y)) => y.signed_duration_since(x).num_days() == 1,
                _ => false,
            };
            let (Some(a_call), Some(a_wrap)) =
                (parse_time(&a.times.crew_call), parse_time(&a.times.wrap))
            else {
                continue;
            };
            if !consecutive {
                continue;
            }
            // Minutes from the start of day A's date.
            let wrap_at = wrap_after(a_call, a_wrap);
            let rest_until = |next: u32| i64::from(next) + 24 * 60 - wrap_at;
            let b_crew = parse_time(&b.times.crew_call);
            let limit_text = |h: f64| hours((h * 60.0) as i64);

            if let Some(next) = b_crew {
                let rest = rest_until(next);
                if (rest as f64) < rules.crew_rest * 60.0 {
                    warn(
                        &mut out,
                        b,
                        "Crew".into(),
                        format!(
                            "gets {} rest between {} wrap ({}) and this call ({}); your limit is {}.",
                            hours(rest),
                            a.label(),
                            a.times.wrap.trim(),
                            b.times.crew_call.trim(),
                            limit_text(rules.crew_rest)
                        ),
                    );
                }
            }
            for cc in &b.crew {
                let Some(own) = parse_time(&cc.call) else {
                    continue;
                };
                let rest = rest_until(own);
                if (rest as f64) < rules.crew_rest * 60.0 && Some(own) != b_crew {
                    warn(
                        &mut out,
                        b,
                        cc.member.name.clone(),
                        format!(
                            "gets {} rest after {} wrap ({}) before their {} call; your limit is {}.",
                            hours(rest),
                            a.label(),
                            a.times.wrap.trim(),
                            cc.call.trim(),
                            limit_text(rules.crew_rest)
                        ),
                    );
                }
            }
            for c in &b.cast {
                if !a
                    .cast
                    .iter()
                    .any(|x| x.character.eq_ignore_ascii_case(&c.character))
                {
                    continue;
                }
                let Some(next) = cast_call(c, b_crew) else {
                    continue;
                };
                let rest = rest_until(next);
                if (rest as f64) < rules.cast_rest * 60.0 {
                    warn(
                        &mut out,
                        b,
                        who_cast(c),
                        format!(
                            "gets {} rest between {} wrap ({}) and their call ({}); your limit is {}.",
                            hours(rest),
                            a.label(),
                            a.times.wrap.trim(),
                            b.cast_time_text(c),
                            limit_text(rules.cast_rest)
                        ),
                    );
                }
            }
        }
        out.sort_by_key(|w| {
            sheets
                .iter()
                .position(|s| s.day == w.day)
                .unwrap_or(usize::MAX)
        });
        Ok(out)
    }
}

fn who_cast(c: &crate::callsheet::CastCall) -> String {
    if c.actor.trim().is_empty() {
        c.character.clone()
    } else {
        format!("{} ({})", c.character, c.actor.trim())
    }
}

impl CallSheet {
    /// A cast member's earliest typed call, or the crew call.
    pub(crate) fn cast_time_text(&self, c: &crate::callsheet::CastCall) -> String {
        [&c.pickup, &c.makeup, &c.on_set]
            .into_iter()
            .filter(|t| parse_time(t).is_some())
            .min_by_key(|t| parse_time(t))
            .unwrap_or(&self.times.crew_call)
            .trim()
            .to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::callsheet::{CallTimesPatch, CastCallPatch};
    use crate::people::CastPatch;

    #[test]
    fn reads_times_people_type() {
        assert_eq!(parse_time("7"), Some(420));
        assert_eq!(parse_time("7am"), Some(420));
        assert_eq!(parse_time("7:30 PM"), Some(19 * 60 + 30));
        assert_eq!(parse_time("12:15 a.m."), Some(15));
        assert_eq!(parse_time("19:30"), Some(19 * 60 + 30));
        assert_eq!(parse_time("noon"), Some(720));
        assert_eq!(parse_time("13pm"), None);
        assert_eq!(parse_time("after lunch"), None);
        assert_eq!(parse_time(""), None);
    }

    #[test]
    fn warns_about_short_turnaround_and_minor_hours() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "T").unwrap();
        ws.import_script(
            "INT. BUS - NIGHT\n\nKID\nHi.\n\nINT. DINER - NIGHT\n\nKID\nBye.\n",
            "s",
        )
        .unwrap();
        ws.add_element("cast", "KID", "").unwrap();
        let kid = ws.cast_list().unwrap()[0].element.id;
        ws.add_shoot_day("2027-01-04").unwrap();
        ws.add_shoot_day("2027-01-05").unwrap();
        let b = ws.board();
        let (d1, d2) = (b.days[0].id, b.days[1].id);
        let sids: Vec<_> = b.unscheduled.iter().map(|s| s.sid.clone()).collect();
        ws.move_strip(&sids[0], Some(d1), 0).unwrap();
        ws.move_strip(&sids[1], Some(d2), 0).unwrap();
        let times = |call: &str, wrap: &str| CallTimesPatch {
            crew_call: Some(call.into()),
            wrap: Some(wrap.into()),
            ..Default::default()
        };
        ws.update_call_times(d1, &times("8am", "11pm")).unwrap();
        ws.update_call_times(d2, &times("6am", "4pm")).unwrap();
        let w = ws.schedule_warnings().unwrap();
        // 11pm to 6am is 7 hours: short for crew (10) and cast (12).
        assert!(
            w.iter()
                .any(|w| w.who == "Crew" && w.text.starts_with("gets 7 h rest"))
        );
        assert!(w.iter().any(|w| w.who == "KID" && w.day == d2));

        // Not a minor yet; now mark them and give them a long day.
        ws.update_cast(
            kid,
            &CastPatch {
                minor: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        ws.update_cast_call(
            d1,
            Some(kid),
            "KID",
            &CastCallPatch {
                makeup: Some("10:00 AM".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let w = ws.schedule_warnings().unwrap();
        assert!(
            w.iter()
                .any(|w| w.day == d1 && w.text.starts_with("is a minor scheduled for 13 h"))
        );

        // Looser limits clear the turnaround warnings.
        ws.set_rest_rules(RestRules {
            crew_rest: 6.0,
            cast_rest: 6.0,
            minor_hours: 14.0,
        })
        .unwrap();
        assert!(ws.schedule_warnings().unwrap().is_empty());
        assert!(
            ws.set_rest_rules(RestRules {
                crew_rest: 0.0,
                ..RestRules::default()
            })
            .is_err()
        );
    }
}
