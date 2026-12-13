//! The sample production people can open from the Welcome screen to look
//! around before they bring their own script.
//!
//! The script is the opening of Shakespeare's Macbeth (public domain),
//! laid out as a screenplay: scene headings for each place, his stage
//! directions as action, his lines as dialogue. Keep it that way: never
//! write new story text here.

use crate::board::Board;
use crate::callsheet::CallTimesPatch;
use crate::error::Result;
use crate::fountain::ElementKind;
use crate::script::{self, Placement, Tag, TagStatus};
use crate::shots::ShotPatch;
use crate::workspace::Workspace;

pub const SAMPLE_TITLE: &str = "Macbeth (Sample)";

/// Shared with the browser mock (src/lib/mock.ts).
pub const SAMPLE_SCRIPT: &str = include_str!("sample.fountain");

/// Words already tagged (accepted) in the sample. Anything else the
/// suggester finds stays a suggestion, so there is something to review.
/// Longer names come first: a word already inside an accepted tag
/// ("MACBETH" in "LADY MACBETH") isn't tagged again.
pub const SAMPLE_TAGS: &[(&str, &str)] = &[
    ("LADY MACBETH", "cast"),
    ("MACBETH", "cast"),
    ("BANQUO", "cast"),
    ("DUNCAN", "cast"),
    ("FIRST WITCH", "cast"),
    ("SECOND WITCH", "cast"),
    ("THIRD WITCH", "cast"),
    ("MALCOLM", "cast"),
    ("ROSS", "cast"),
    ("letter", "props"),
    ("torch", "props"),
    ("dishes", "props"),
    ("Thunder", "special_effects"),
    ("lightning", "special_effects"),
    ("Alarum", "sound_music"),
    ("Hautboys", "sound_music"),
    ("Flourish", "sound_music"),
    ("bell", "sound_music"),
    ("Attendants", "extras_atmosphere"),
    ("Servants", "extras_atmosphere"),
    ("bleeding", "makeup_hair"),
];

/// Minutes to shoot each scene, in script order.
const ESTIMATES: [u32; 8] = [30, 90, 180, 75, 90, 45, 120, 75];

/// Shoot days, by scene index in script order: the heath exteriors, the
/// camp and the castle's outside, the interiors by day, then the nights.
const DAYS: [&[usize]; 4] = [&[0, 2], &[1, 5], &[3, 4], &[6, 7]];

/// Crew call and shooting call for each shoot day.
const CALLS: [(&str, &str); 4] = [
    ("6:00 AM", "7:00 AM"),
    ("6:00 AM", "7:00 AM"),
    ("8:00 AM", "9:00 AM"),
    ("4:00 PM", "5:00 PM"),
];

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
    /// tags, four shoot days on `days`, scene times, call times, and a few
    /// shots.
    pub fn fill_sample(&mut self, days: [&str; 4]) -> Result<Board> {
        let id = self.import_script(SAMPLE_SCRIPT, "Macbeth")?.document.id;

        // Accept the sample tags, linked to catalog elements.
        let mut placements = Vec::new();
        for (block, b) in script::blocks(self.script(id)?).iter().enumerate() {
            if !matches!(b.kind, ElementKind::Action | ElementKind::Character) {
                continue;
            }
            let mut taken: Vec<(usize, usize)> = Vec::new();
            for &(word, category) in SAMPLE_TAGS {
                for at in whole_words(&b.text, word) {
                    let end = at + word.len();
                    if taken.iter().any(|&(s, e)| at < e && s < end) {
                        continue;
                    }
                    taken.push((at, end));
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
        // Macbeth is cast #1 and Lady Macbeth #2.
        let lead = self.resolve_element("cast", "MACBETH")?.id;
        let lady = self.resolve_element("cast", "LADY MACBETH")?.id;
        self.reorder_cast(&[lead, lady])?;
        let sids: Vec<String> = self
            .board()
            .unscheduled
            .iter()
            .map(|s| s.sid.clone())
            .collect();
        for (sid, minutes) in sids.iter().zip(ESTIMATES) {
            self.set_estimate(sid, Some(minutes))?;
        }
        for (n, (scenes, (crew, shoot))) in DAYS.iter().zip(CALLS).enumerate() {
            let day = self.add_shoot_day(days[n])?.days[n].id;
            for (index, &i) in scenes.iter().enumerate() {
                if let Some(sid) = sids.get(i) {
                    self.move_strip(sid, Some(day), index as u32)?;
                }
            }
            self.update_call_times(
                day,
                &CallTimesPatch {
                    crew_call: Some(crew.into()),
                    shoot_call: Some(shoot.into()),
                    ..Default::default()
                },
            )?;
        }

        // A few shots for the first scene.
        if let Some(first) = sids.first() {
            for (size, description) in [
                ("WS", "The desert place, three witches"),
                ("MS", "First and Second Witch"),
                ("CU", "Third Witch"),
            ] {
                self.add_shot(
                    first,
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
        let board = ws
            .fill_sample(["2027-01-04", "2027-01-05", "2027-01-06", "2027-01-07"])
            .unwrap();
        assert!(board.unscheduled.is_empty());
        assert_eq!(board.days.len(), 4);
        assert!(board.days.iter().all(|d| d.strips.len() == 2));
        let crate::board::BoardStrip::Scene { scene: heath } = &board.days[0].strips[1] else {
            panic!("the heath is missing")
        };
        assert!(
            heath.cast.contains(&"Macbeth".to_owned()),
            "{:?}",
            heath.cast
        );
        // "MACBETH" inside "LADY MACBETH" isn't a second tag.
        let cast: Vec<String> = ws
            .cast_list()
            .unwrap()
            .into_iter()
            .map(|c| c.element.name)
            .collect();
        assert_eq!(cast[..2], ["Macbeth", "Lady Macbeth"]);
        let props: Vec<String> = ws
            .department("props")
            .unwrap()
            .into_iter()
            .map(|i| i.element.name)
            .collect();
        assert!(props.contains(&"Letter".to_owned()), "{props:?}");
        let sheet = ws.call_sheet(board.days[0].id).unwrap();
        assert_eq!(sheet.times.crew_call, "6:00 AM");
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
        assert!(scene.tags.iter().any(|t| t.name == "bleeding"
            && t.status == TagStatus::Accepted
            && t.element.is_some()));
    }
}

#[cfg(test)]
mod lined_tests {
    use super::*;

    #[test]
    fn lined_script_uses_shot_coverage_and_filmed_only() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("s"), SAMPLE_TITLE).unwrap();
        ws.fill_sample(["2027-01-04", "2027-01-05", "2027-01-06", "2027-01-07"])
            .unwrap();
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
