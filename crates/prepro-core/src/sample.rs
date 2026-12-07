//! The sample production people can open from the Welcome screen to look
//! around before they bring their own script.
//!
//! The script is stitched together from the short test scenes the app has
//! always used (Mara, Hale, the kitchen, and the diner). Keep it that way:
//! never write new story text here.

use crate::board::Board;
use crate::callsheet::CallTimesPatch;
use crate::error::Result;
use crate::fountain::ElementKind;
use crate::script::{self, Placement, Tag, TagStatus};
use crate::shots::ShotPatch;
use crate::workspace::Workspace;

pub const SAMPLE_TITLE: &str = "The Long Night (Sample)";

/// Shared with the browser mock (src/lib/mock.ts).
pub const SAMPLE_SCRIPT: &str = include_str!("sample.fountain");

/// Words already tagged (accepted) in the sample. Anything else the
/// suggester finds stays a suggestion, so there is something to review.
pub const SAMPLE_TAGS: &[(&str, &str)] = &[
    ("MARA", "cast"),
    ("HALE", "cast"),
    ("REVOLVER", "props"),
    ("LANTERN", "props"),
    ("SUITCASE", "props"),
    ("RED COAT", "wardrobe"),
    ("dog", "vehicles_animals"),
    ("car", "vehicles_animals"),
    ("BARKS", "sound_music"),
    ("Rain", "special_effects"),
];

/// Minutes to shoot each scene, in script order.
const ESTIMATES: [u32; 5] = [90, 45, 75, 40, 30];

/// Byte offsets of `word` in `text` where it stands as a whole word.
fn whole_words(text: &str, word: &str) -> Vec<usize> {
    let alnum = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    text.match_indices(word)
        .map(|(i, _)| i)
        .filter(|&i| {
            !alnum(text[..i].chars().next_back()) && !alnum(text[i + word.len()..].chars().next())
        })
        .collect()
}

impl Workspace {
    /// Fills a new, empty production with the sample: the script with its
    /// tags, two shoot days starting on `days`, scene times, call times,
    /// and a few shots.
    pub fn fill_sample(&mut self, days: [&str; 2]) -> Result<Board> {
        let id = self
            .import_script(SAMPLE_SCRIPT, "The Long Night")?
            .document
            .id;

        // Accept the sample tags, linked to catalog elements.
        let mut placements = Vec::new();
        for (block, b) in script::blocks(self.script(id)?).iter().enumerate() {
            if !matches!(b.kind, ElementKind::Action | ElementKind::Character) {
                continue;
            }
            for &(word, category) in SAMPLE_TAGS {
                for at in whole_words(&b.text, word) {
                    let e = self.resolve_element(category, word)?;
                    placements.push(Placement {
                        block,
                        start: script::utf16_len(&b.text[..at]),
                        len: script::utf16_len(word),
                        tag: Tag {
                            category: category.to_owned(),
                            name: word.to_owned(),
                            element: Some(e.id.to_string()),
                            status: TagStatus::Accepted,
                            check: None,
                        },
                    });
                }
            }
        }
        script::place_tags(self.script(id)?, &placements);
        self.save_script_pub(id)?;
        // Mara is cast #1.
        let mara = self.resolve_element("cast", "MARA")?.id;
        self.reorder_cast(&[mara])?;

        // Kitchen and street on day 1; diner, road, and bus on day 2.
        let sids: Vec<String> = self
            .board()
            .unscheduled
            .iter()
            .map(|s| s.sid.clone())
            .collect();
        for (sid, minutes) in sids.iter().zip(ESTIMATES) {
            self.set_estimate(sid, Some(minutes))?;
        }
        let first = self.add_shoot_day(days[0])?.days[0].id;
        let second = self.add_shoot_day(days[1])?.days[1].id;
        for (i, sid) in sids.iter().enumerate() {
            let (day, index) = if i < 2 { (first, i) } else { (second, i - 2) };
            self.move_strip(sid, Some(day), index as u32)?;
        }
        for (day, crew, shoot) in [
            (first, "5:00 PM", "6:00 PM"),
            (second, "4:00 PM", "5:00 PM"),
        ] {
            self.update_call_times(
                day,
                &CallTimesPatch {
                    crew_call: Some(crew.into()),
                    shoot_call: Some(shoot.into()),
                    ..Default::default()
                },
            )?;
        }

        // A few shots for the kitchen.
        if let Some(kitchen) = sids.first() {
            for (size, description) in [
                ("WS", "Kitchen, Mara at sink"),
                ("INS", "Revolver on the counter"),
                ("CU", "The door"),
            ] {
                self.add_shot(
                    kitchen,
                    &ShotPatch {
                        size: Some(size.into()),
                        description: Some(description.into()),
                        ..Default::default()
                    },
                )?;
            }
        }
        Ok(self.board())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_words_skip_parts_of_words() {
        assert_eq!(whole_words("a car in the carport", "car"), vec![2]);
        assert_eq!(whole_words("Rain. Rain", "Rain"), vec![0, 6]);
    }

    #[test]
    fn sample_fills_every_paperwork_type() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("s"), SAMPLE_TITLE).unwrap();
        let board = ws.fill_sample(["2027-01-04", "2027-01-05"]).unwrap();
        assert!(board.unscheduled.is_empty());
        assert_eq!(board.days.len(), 2);
        assert_eq!(board.days[0].strips.len(), 2);
        assert_eq!(board.days[1].strips.len(), 3);
        let crate::board::BoardStrip::Scene { scene: kitchen } = &board.days[0].strips[0] else {
            panic!("kitchen is missing")
        };
        assert_eq!(kitchen.cast, ["Mara", "Hale"]);
        let props: Vec<String> = ws
            .department("props")
            .unwrap()
            .into_iter()
            .map(|i| i.element.name)
            .collect();
        assert!(props.contains(&"Revolver".to_owned()), "{props:?}");
        let sheet = ws.call_sheet(board.days[0].id).unwrap();
        assert_eq!(sheet.times.crew_call, "5:00 PM");
        assert_eq!(ws.shot_list()[0].shots.len(), 3);
        // Tags in the script are accepted and linked to the catalog.
        let id = ws
            .summary()
            .unwrap()
            .documents
            .iter()
            .find(|d| d.kind == crate::project::DocumentKind::Script)
            .unwrap()
            .id;
        let scene = &ws.scenes(id).unwrap()[1];
        assert!(
            scene
                .tags
                .iter()
                .any(|t| t.name == "dog" && t.status == TagStatus::Accepted && t.element.is_some())
        );
    }
}

#[cfg(test)]
mod lined_tests {
    use super::*;

    #[test]
    fn lined_script_uses_shot_coverage_and_filmed_only() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("s"), SAMPLE_TITLE).unwrap();
        ws.fill_sample(["2027-01-04", "2027-01-05"]).unwrap();
        let id = ws
            .summary()
            .unwrap()
            .documents
            .iter()
            .find(|d| d.kind == crate::project::DocumentKind::Script)
            .unwrap()
            .id;
        let shots = ws.shot_list()[0].shots.clone();
        ws.update_shot(
            shots[1].id,
            &ShotPatch {
                covers: Some("3-1".into()),
                off_camera: Some("hale, ".into()),
                done: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        let all = ws.lined_script(id, false).unwrap();
        assert_eq!(all.shots.len(), 3);
        assert_eq!(all.shots[0].blocks, None);
        // The kitchen heading is paragraph 0, so 1-3 are the next three.
        assert_eq!(all.shots[1].blocks, Some((1, 3)));
        assert_eq!(all.shots[1].off, ["HALE"]);
        let filmed = ws.lined_script(id, true).unwrap();
        assert_eq!(filmed.shots.len(), 1);
        assert_eq!(filmed.shots[0].number, shots[1].number);
    }
}
