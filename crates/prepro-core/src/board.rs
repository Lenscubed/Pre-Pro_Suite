//! The stripboard as the app shows it: shoot days with scene strips filled in
//! from the scripts, plus the scenes not scheduled yet.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{Error, Result};
use crate::project::DocumentKind;
use crate::script::{self, Scene, TagStatus};
use crate::stripboard::{DayPatch, Strip, Stripboard};
use crate::workspace::Workspace;

/// What a strip shows about its scene.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneStrip {
    pub sid: String,
    pub script: Uuid,
    pub number: String,
    pub heading: String,
    pub int_ext: Option<String>,
    pub set: String,
    pub time: Option<String>,
    pub eighths: u32,
    /// Accepted cast, then anyone who speaks, without repeats.
    pub cast: Vec<String>,
    /// The script's episode number, set only while the TV episodes pro
    /// tool is on.
    #[serde(default)]
    pub episode: Option<String>,
    /// Each person's cast ID number, side by side with `cast`; none for
    /// characters not on the cast list. Cast with numbers come first, lowest
    /// first, the way strips list them.
    #[serde(default)]
    pub cast_ids: Vec<Option<u32>>,
    /// The scene's one-line synopsis, if someone typed one.
    #[serde(default)]
    pub synopsis: String,
    /// How long it should take to shoot, in minutes, if someone estimated it.
    #[serde(default)]
    pub minutes: Option<u32>,
}

impl SceneStrip {
    /// The scene number as people should see it: "101/12" for scene 12 of
    /// episode 101, or just "12".
    pub fn shown_number(&self) -> String {
        match &self.episode {
            Some(e) => format!("{e}/{}", self.number),
            None => self.number.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
// Scenes are by far the common case, so boxing them would only add noise.
#[allow(clippy::large_enum_variant)]
pub enum BoardStrip {
    Scene {
        scene: SceneStrip,
    },
    /// A scheduled scene that no longer exists in any script.
    Missing {
        sid: String,
    },
    Banner {
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardDay {
    pub id: Uuid,
    pub date: String,
    pub notes: String,
    pub strips: Vec<BoardStrip>,
    /// Page length of the day's scenes, in eighths.
    pub eighths: u32,
    /// Shot by the second unit (pro tool).
    pub second_unit: bool,
    /// 1-based day number within its unit: main unit days and second unit
    /// days are counted separately.
    pub number: usize,
}

impl BoardDay {
    /// "Day 3", or "2nd unit day 1".
    pub fn label(&self) -> String {
        if self.second_unit {
            format!("2nd unit day {}", self.number)
        } else {
            format!("Day {}", self.number)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    pub days: Vec<BoardDay>,
    /// Scenes on no day, in script order.
    pub unscheduled: Vec<SceneStrip>,
}

/// `cast` holds the [`script::match_key`] of everyone on the cast: accepted
/// cast tags anywhere, and the cast list. Speakers who aren't on it stay
/// off the strip, so an unaccepted suggestion never reaches the schedule.
fn strip_of(
    script: Uuid,
    episode: Option<String>,
    s: &Scene,
    cast: &HashSet<String>,
) -> SceneStrip {
    let mut seen = HashSet::new();
    let cast = s
        .tags
        .iter()
        .filter(|t| t.category == "cast" && t.status == TagStatus::Accepted)
        .map(|t| t.name.clone())
        .chain(
            s.speaking
                .iter()
                .filter(|n| cast.contains(&crate::script::match_key(n)))
                .cloned(),
        )
        .filter(|n| seen.insert(n.to_uppercase()))
        .collect();
    SceneStrip {
        sid: s.sid.clone(),
        script,
        number: s.number.clone(),
        heading: s.heading.clone(),
        int_ext: s.int_ext.clone(),
        set: s.set.clone(),
        time: s.time.clone(),
        eighths: s.eighths,
        cast,
        episode,
        cast_ids: Vec::new(),
        synopsis: String::new(),
        minutes: None,
    }
}

impl Workspace {
    /// Every scene of every script, in order: import order, or episode
    /// order while the TV episodes tool is on.
    pub(crate) fn all_strips(&self) -> Vec<SceneStrip> {
        let ids: Vec<(Uuid, Option<String>)> = if self.episodes_on() {
            self.episodes()
                .into_iter()
                .map(|e| (e.script, Some(e.number).filter(|n| !n.is_empty())))
                .collect()
        } else {
            self.script_ids().into_iter().map(|id| (id, None)).collect()
        };
        // Cast by upper-case name: their number and catalog spelling.
        let numbers: HashMap<String, (u32, String)> = self
            .cast_list()
            .unwrap_or_default()
            .into_iter()
            .map(|m| (m.element.name.to_uppercase(), (m.number, m.element.name)))
            .collect();
        let synopses = self.synopses();
        let estimates = self.estimates();
        let all: Vec<_> = ids
            .into_iter()
            .filter_map(|(id, ep)| self.scripts.get(&id).map(|d| (id, ep, script::scenes(d))))
            .collect();
        let mut cast: HashSet<String> = all
            .iter()
            .flat_map(|(_, _, scenes)| script::cast_names(scenes).into_keys())
            .collect();
        cast.extend(numbers.keys().map(|n| script::match_key(n)));
        all.into_iter()
            .flat_map(|(id, ep, scenes)| {
                scenes
                    .iter()
                    .map(|s| {
                        let mut strip = strip_of(id, ep.clone(), s, &cast);
                        let mut people: Vec<(Option<u32>, String)> = strip
                            .cast
                            .drain(..)
                            .map(|n| match numbers.get(&n.to_uppercase()) {
                                Some((number, name)) => (Some(*number), name.clone()),
                                None => (None, crate::catalog::tidy_name("cast", &n)),
                            })
                            .collect();
                        // Stable: unnumbered people keep their order, last.
                        people.sort_by_key(|(id, _)| id.unwrap_or(u32::MAX));
                        (strip.cast_ids, strip.cast) = people.into_iter().unzip();
                        strip.synopsis = synopses.get(&s.sid).cloned().unwrap_or_default();
                        strip.minutes = estimates.get(&s.sid).copied();
                        strip
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    pub fn board(&self) -> Board {
        let all = self.all_strips();
        let days = self
            .stripboard
            .as_ref()
            .map(|(_, b)| b.days())
            .unwrap_or_default();
        let mut scheduled = HashSet::new();
        let (mut main, mut second) = (0, 0);
        let days = days
            .into_iter()
            .map(|d| {
                let strips: Vec<BoardStrip> = d
                    .strips
                    .into_iter()
                    .map(|s| match s {
                        Strip::Scene { sid } => {
                            scheduled.insert(sid.clone());
                            match all.iter().find(|x| x.sid == sid) {
                                Some(scene) => BoardStrip::Scene {
                                    scene: scene.clone(),
                                },
                                None => BoardStrip::Missing { sid },
                            }
                        }
                        Strip::Banner { text } => BoardStrip::Banner { text },
                    })
                    .collect();
                let eighths = strips
                    .iter()
                    .map(|s| match s {
                        BoardStrip::Scene { scene } => scene.eighths,
                        _ => 0,
                    })
                    .sum();
                let number = if d.second_unit {
                    second += 1;
                    second
                } else {
                    main += 1;
                    main
                };
                BoardDay {
                    id: d.id,
                    date: d.date,
                    notes: d.notes,
                    strips,
                    eighths,
                    second_unit: d.second_unit,
                    number,
                }
            })
            .collect();
        let unscheduled = all
            .into_iter()
            .filter(|s| !scheduled.contains(&s.sid))
            .collect();
        Board { days, unscheduled }
    }

    /// The stripboard document, created on first use.
    fn stripboard_mut(&mut self) -> Result<&Stripboard> {
        self.require(DocumentKind::Stripboard)?;
        if self.stripboard.is_none() {
            let id = self.project.stripboard_id();
            let meta =
                self.project
                    .add_document_with_id(DocumentKind::Stripboard, "Stripboard", id)?;
            let board = Stripboard::new(crate::script::new_doc());
            self.outbox.watch(meta.id, board.doc());
            self.project.save_doc(meta.id, board.doc())?;
            self.stripboard = Some((meta.id, board));
            // Watched from its first change, so making a day can be undone.
            self.undo_sync();
        }
        Ok(&self.stripboard.as_ref().expect("just created").1)
    }

    pub(crate) fn change_board(
        &mut self,
        f: impl FnOnce(&Stripboard) -> Result<()>,
    ) -> Result<Board> {
        f(self.stripboard_mut()?)?;
        let (id, _) = self.stripboard.as_ref().expect("created above");
        self.commit(*id, DocumentKind::Stripboard)?;
        Ok(self.board())
    }

    pub fn add_shoot_day(&mut self, date: &str) -> Result<Board> {
        self.change_board(|b| b.add_day(date).map(|_| ()))
    }

    pub fn update_shoot_day(&mut self, id: Uuid, patch: &DayPatch) -> Result<Board> {
        self.change_board(|b| {
            b.update_day(id, patch)?;
            if patch.notes.is_some() {
                // The call sheet shows these notes; drop any it kept on its own.
                crate::callsheet::set_day_fields(
                    b.doc(),
                    "calls",
                    id,
                    &[("notes".into(), &Some(String::new()))],
                );
            }
            Ok(())
        })
    }

    pub fn remove_shoot_day(&mut self, id: Uuid) -> Result<Board> {
        self.change_board(|b| b.remove_day(id))
    }

    pub fn move_shoot_day(&mut self, id: Uuid, to: u32) -> Result<Board> {
        self.change_board(|b| b.move_day(id, to))
    }

    /// Schedules a scene on a day at a position, or unschedules it (`day: None`).
    pub fn move_strip(&mut self, sid: &str, day: Option<Uuid>, index: u32) -> Result<Board> {
        if day.is_some() && !self.all_strips().iter().any(|s| s.sid == sid) {
            return Err(Error::Invalid("that scene isn't in any script".into()));
        }
        self.change_board(|b| b.move_scene(sid, day, index))
    }

    pub fn add_banner(&mut self, day: Uuid, index: u32, text: &str) -> Result<Board> {
        self.change_board(|b| b.add_banner(day, index, text))
    }

    pub fn move_banner(
        &mut self,
        from_day: Uuid,
        from: u32,
        to_day: Uuid,
        to: u32,
    ) -> Result<Board> {
        self.change_board(|b| b.move_banner(from_day, from, to_day, to))
    }

    pub fn remove_banner(&mut self, day: Uuid, index: u32) -> Result<Board> {
        self.change_board(|b| b.remove_banner(day, index))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = "INT. KITCHEN - NIGHT\n\nMARA cooks.\n\nHALE\nHi.\n\nEXT. STREET - DAY\n\nRain.\n\nINT. HALL - NIGHT\n\nDark.\n";

    #[test]
    fn only_cast_reaches_the_strips() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "Test").unwrap();
        ws.import_script(SCRIPT, "s").unwrap();
        // HALE speaks, but nobody put him on the cast yet.
        assert!(ws.board().unscheduled[0].cast.is_empty());
        ws.add_element("cast", "Hale", "").unwrap();
        assert_eq!(ws.board().unscheduled[0].cast, ["Hale"]);
    }

    #[test]
    fn schedule_scenes_on_days() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "Test").unwrap();
        ws.import_script(SCRIPT, "s").unwrap();
        // On the cast list: only cast reaches the stripboard.
        ws.add_element("cast", "Hale", "").unwrap();
        // On the cast list: only cast reaches the stripboard.
        ws.add_element("cast", "Mara", "").unwrap();
        let b = ws.board();
        assert!(b.days.is_empty());
        assert_eq!(b.unscheduled.len(), 3);
        assert_eq!(b.unscheduled[0].cast, ["Hale"]);

        let b = ws.add_shoot_day("2027-01-04").unwrap();
        let day = b.days[0].id;
        let sid = b.unscheduled[2].sid.clone();
        let b = ws.move_strip(&sid, Some(day), 0).unwrap();
        assert_eq!(b.unscheduled.len(), 2);
        assert_eq!(
            b.days[0].eighths,
            b.days[0]
                .strips
                .iter()
                .map(|s| match s {
                    BoardStrip::Scene { scene } => scene.eighths,
                    _ => 0,
                })
                .sum::<u32>()
        );
        assert!(ws.move_strip("nope", Some(day), 0).is_err());
        let b = ws.add_banner(day, 1, "Company move").unwrap();
        assert!(
            matches!(&b.days[0].strips[1], BoardStrip::Banner { text } if text == "Company move")
        );
        // Dragging the banner to the top of the day.
        let b = ws.move_banner(day, 1, day, 0).unwrap();
        assert!(
            matches!(&b.days[0].strips[0], BoardStrip::Banner { text } if text == "Company move")
        );
        let b = ws.move_banner(day, 0, day, 2).unwrap();
        assert!(matches!(&b.days[0].strips[1], BoardStrip::Banner { .. }));
        assert!(
            ws.move_banner(day, 0, day, 1).is_err(),
            "only banners move this way"
        );

        // Survives closing and reopening.
        drop(ws);
        let ws = Workspace::open(dir.path().join("p")).unwrap();
        let b = ws.board();
        assert_eq!(b.days.len(), 1);
        assert_eq!(b.days[0].date, "2027-01-04");
        assert_eq!(b.days[0].strips.len(), 2);
        assert_eq!(b.unscheduled.len(), 2);
    }

    #[test]
    fn second_unit_days_are_counted_on_their_own() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "T").unwrap();
        ws.import_script(SCRIPT, "s").unwrap();
        for _ in 0..3 {
            ws.add_shoot_day("2027-01-04").unwrap();
        }
        let id = ws.board().days[1].id;
        let b = ws
            .update_shoot_day(
                id,
                &DayPatch {
                    second_unit: Some(true),
                    ..Default::default()
                },
            )
            .unwrap();
        let labels: Vec<String> = b.days.iter().map(BoardDay::label).collect();
        assert_eq!(labels, ["Day 1", "2nd unit day 1", "Day 2"]);
        let sheet = ws.call_sheet(id).unwrap();
        assert_eq!(
            (sheet.day_number, sheet.day_count, sheet.second_unit),
            (1, 1, true)
        );
        assert_eq!(ws.call_sheet(b.days[2].id).unwrap().day_count, 2);
    }
}
