//! Daily production report (pro tool): the end-of-day record of what was
//! actually shot. It starts from the day's call sheet (planned times, the
//! scenes and cast) and people fill in what happened. Nothing is written
//! for them: the app only adds up pages and shots from what they ticked.
//!
//! Fields live in the stripboard document's "reports" map, one nested map
//! per day, like call sheet fields.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::Transact;

use crate::board::SceneStrip;
use crate::callsheet::{CallTimes, cast_key, day_fields, set_day_fields};
use crate::error::{Error, Result};
use crate::workspace::Workspace;

const REPORTS: &str = "reports";

/// What happened to a scheduled scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SceneStatus {
    /// Not filled in yet.
    #[default]
    Unknown,
    Done,
    /// Started but not finished; it needs another day.
    Partial,
    /// Not shot at all.
    NotShot,
}

impl SceneStatus {
    fn key(self) -> &'static str {
        match self {
            SceneStatus::Unknown => "",
            SceneStatus::Done => "done",
            SceneStatus::Partial => "partial",
            SceneStatus::NotShot => "not_shot",
        }
    }

    fn parse(s: &str) -> Self {
        match s {
            "done" => SceneStatus::Done,
            "partial" => SceneStatus::Partial,
            "not_shot" => SceneStatus::NotShot,
            _ => SceneStatus::Unknown,
        }
    }
}

/// When things actually happened, as people typed them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActualTimes {
    pub crew_call: String,
    pub first_shot: String,
    pub lunch_start: String,
    pub lunch_end: String,
    pub camera_wrap: String,
    pub wrap: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportScene {
    pub scene: SceneStrip,
    pub status: SceneStatus,
    pub shots_done: u32,
    pub shots_total: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportCast {
    pub element: Option<Uuid>,
    pub character: String,
    pub actor: String,
    /// Planned, from the call sheet.
    pub called: String,
    pub arrived: String,
    pub wrapped: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyReport {
    pub day: Uuid,
    pub day_number: usize,
    pub day_count: usize,
    pub second_unit: bool,
    pub date: String,
    pub production: String,
    /// Planned, from the call sheet.
    pub planned: CallTimes,
    pub actual: ActualTimes,
    pub scenes: Vec<ReportScene>,
    /// Page lengths in eighths: scheduled for the day, and of scenes marked done.
    pub eighths_scheduled: u32,
    pub eighths_done: u32,
    pub shots_done: u32,
    pub shots_total: u32,
    pub cast: Vec<ReportCast>,
    pub delays: String,
    pub incidents: String,
    pub notes: String,
}

/// Fields to change; `None` leaves a field as it is.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DailyReportPatch {
    pub crew_call: Option<String>,
    pub first_shot: Option<String>,
    pub lunch_start: Option<String>,
    pub lunch_end: Option<String>,
    pub camera_wrap: Option<String>,
    pub wrap: Option<String>,
    pub delays: Option<String>,
    pub incidents: Option<String>,
    pub notes: Option<String>,
}

impl Workspace {
    fn report_fields(&self, day: Uuid) -> BTreeMap<String, String> {
        match &self.stripboard {
            Some((_, b)) => {
                // Get the map before opening a read transaction: creating it writes.
                let map = b.doc().get_or_insert_map(REPORTS);
                day_fields(&b.doc().transact(), &map, day)
            }
            None => BTreeMap::new(),
        }
    }

    pub fn daily_report(&self, day: Uuid) -> Result<DailyReport> {
        let sheet = self.call_sheet(day)?;
        let fields = self.report_fields(day);
        let f = |k: &str| fields.get(k).cloned().unwrap_or_default();
        let shots = self.shot_list();
        let scenes: Vec<ReportScene> = sheet
            .scenes
            .iter()
            .map(|s| {
                let list = shots
                    .iter()
                    .find(|x| x.scene.sid == s.sid)
                    .map(|x| x.shots.as_slice())
                    .unwrap_or_default();
                ReportScene {
                    scene: s.clone(),
                    status: SceneStatus::parse(&f(&format!("scene:{}", s.sid))),
                    shots_done: list.iter().filter(|x| x.done).count() as u32,
                    shots_total: list.len() as u32,
                }
            })
            .collect();
        let cast = sheet
            .cast
            .iter()
            .map(|c| {
                let key = cast_key(c.element, &c.character);
                ReportCast {
                    element: c.element,
                    character: c.character.clone(),
                    actor: c.actor.clone(),
                    called: sheet.cast_time_text(c),
                    arrived: f(&format!("{key}:arrived")),
                    wrapped: f(&format!("{key}:wrapped")),
                }
            })
            .collect();
        Ok(DailyReport {
            day,
            day_number: sheet.day_number,
            day_count: sheet.day_count,
            second_unit: sheet.second_unit,
            date: sheet.date.clone(),
            production: sheet.production.clone(),
            actual: ActualTimes {
                crew_call: f("crew_call"),
                first_shot: f("first_shot"),
                lunch_start: f("lunch_start"),
                lunch_end: f("lunch_end"),
                camera_wrap: f("camera_wrap"),
                wrap: f("wrap"),
            },
            eighths_scheduled: sheet.eighths,
            eighths_done: scenes
                .iter()
                .filter(|s| s.status == SceneStatus::Done)
                .map(|s| s.scene.eighths)
                .sum(),
            shots_done: scenes.iter().map(|s| s.shots_done).sum(),
            shots_total: scenes.iter().map(|s| s.shots_total).sum(),
            scenes,
            cast,
            planned: sheet.times,
            delays: f("delays"),
            incidents: f("incidents"),
            notes: f("notes"),
        })
    }

    fn change_report(
        &mut self,
        day: Uuid,
        fields: &[(String, &Option<String>)],
    ) -> Result<DailyReport> {
        if !self.board().days.iter().any(|d| d.id == day) {
            return Err(Error::Invalid(format!("no shoot day with id {day}")));
        }
        self.change_board(|b| {
            set_day_fields(b.doc(), REPORTS, day, fields);
            Ok(())
        })?;
        self.daily_report(day)
    }

    pub fn update_daily_report(&mut self, day: Uuid, p: &DailyReportPatch) -> Result<DailyReport> {
        let f = |k: &str, v| (k.to_owned(), v);
        self.change_report(
            day,
            &[
                f("crew_call", &p.crew_call),
                f("first_shot", &p.first_shot),
                f("lunch_start", &p.lunch_start),
                f("lunch_end", &p.lunch_end),
                f("camera_wrap", &p.camera_wrap),
                f("wrap", &p.wrap),
                f("delays", &p.delays),
                f("incidents", &p.incidents),
                f("notes", &p.notes),
            ],
        )
    }

    pub fn set_report_scene(
        &mut self,
        day: Uuid,
        sid: &str,
        status: SceneStatus,
    ) -> Result<DailyReport> {
        let v = Some(status.key().to_owned());
        self.change_report(day, &[(format!("scene:{sid}"), &v)])
    }

    /// When an actor actually arrived and wrapped.
    pub fn set_report_cast(
        &mut self,
        day: Uuid,
        element: Option<Uuid>,
        character: &str,
        arrived: Option<String>,
        wrapped: Option<String>,
    ) -> Result<DailyReport> {
        let key = cast_key(element, character);
        self.change_report(
            day,
            &[
                (format!("{key}:arrived"), &arrived),
                (format!("{key}:wrapped"), &wrapped),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shots::ShotPatch;

    #[test]
    fn fills_in_from_the_call_sheet_and_adds_up() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "T").unwrap();
        ws.import_script(
            "INT. BUS - NIGHT\n\nMARA\nHi.\n\nEXT. ROAD - DAY\n\nMARA\nBye.\n",
            "s",
        )
        .unwrap();
        // On the cast list: only cast reaches the stripboard.
        let mara = ws.add_element("cast", "Mara", "").unwrap();
        ws.add_shoot_day("2027-01-04").unwrap();
        let b = ws.board();
        let day = b.days[0].id;
        let sids: Vec<_> = b.unscheduled.iter().map(|s| s.sid.clone()).collect();
        ws.move_strip(&sids[0], Some(day), 0).unwrap();
        ws.move_strip(&sids[1], Some(day), 1).unwrap();
        ws.add_shot(&sids[0], &ShotPatch::default()).unwrap();
        let list = ws.add_shot(&sids[0], &ShotPatch::default()).unwrap();
        let shot = list[0].shots[0].id;
        ws.update_shot(
            shot,
            &ShotPatch {
                done: Some(true),
                ..Default::default()
            },
        )
        .unwrap();

        let r = ws.daily_report(day).unwrap();
        assert_eq!(r.scenes.len(), 2);
        assert_eq!((r.shots_done, r.shots_total), (1, 2));
        assert_eq!(r.eighths_done, 0);
        assert_eq!(r.cast[0].character, "Mara");

        let r = ws
            .set_report_scene(day, &sids[0], SceneStatus::Done)
            .unwrap();
        assert_eq!(r.scenes[0].status, SceneStatus::Done);
        assert_eq!(r.eighths_done, r.scenes[0].scene.eighths);
        let r = ws
            .set_report_scene(day, &sids[1], SceneStatus::Partial)
            .unwrap();
        assert_eq!(r.scenes[1].status, SceneStatus::Partial);

        let r = ws
            .update_daily_report(
                day,
                &DailyReportPatch {
                    first_shot: Some(" 8:40 AM ".into()),
                    delays: Some("Rain, 40 minutes".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(r.actual.first_shot, "8:40 AM");
        assert_eq!(r.delays, "Rain, 40 minutes");
        let r = ws
            .set_report_cast(day, Some(mara.id), "Mara", Some("7am".into()), None)
            .unwrap();
        assert_eq!(r.cast[0].arrived, "7am");
        // The call sheet's own fields are untouched.
        assert_eq!(ws.call_sheet(day).unwrap().times.notes, "");
    }
}
