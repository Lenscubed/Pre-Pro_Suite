//! Shot lists: the shots a director plans for each scene, typed by people.
//! Nothing here is ever suggested or generated; the app only numbers the
//! shots (1A, 1B…) and keeps them with their scene.
//!
//! Shots live in the catalog document: a Y.Map of shots (each a Y.Map of
//! fields) and, per scene, a Y.Array of shot ids giving their order.

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::{Any, Array, ArrayPrelim, ArrayRef, Doc, Map, MapRef, Out, ReadTxn, Transact};

use crate::board::SceneStrip;
use crate::error::{Error, Result};
use crate::people::{get, read, write};
use crate::workspace::Workspace;

const SHOTS: &str = "shots";
const ORDER: &str = "shot_order";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shot {
    pub id: Uuid,
    /// The scene's stable id.
    pub sid: String,
    /// Scene number plus a letter by position: 12A, 12B…
    pub number: String,
    /// How much of the frame the subject fills: wide, medium, close-up…
    pub size: String,
    /// Where the camera looks from: eye level, low, high…
    pub angle: String,
    /// How the camera moves: static, pan, dolly, handheld…
    pub movement: String,
    pub lens: String,
    pub description: String,
    pub notes: String,
    /// Ticked off once it's filmed.
    pub done: bool,
    /// Has visual effects added in post.
    #[serde(default)]
    pub vfx: bool,
    /// For the effects team: what to film for them, such as a clean
    /// background or green screen.
    #[serde(default)]
    pub plate: String,
    /// Lined script: which paragraphs of the scene it films, as "from-to"
    /// counted from the scene heading (0). Empty means the whole scene.
    #[serde(default)]
    pub covers: String,
    /// Lined script: characters who speak off camera in this shot, comma
    /// separated. Their lines get a wavy line.
    #[serde(default)]
    pub off_camera: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShotPatch {
    pub size: Option<String>,
    pub angle: Option<String>,
    pub movement: Option<String>,
    pub lens: Option<String>,
    pub description: Option<String>,
    pub notes: Option<String>,
    pub done: Option<bool>,
    #[serde(default)]
    pub vfx: Option<bool>,
    #[serde(default)]
    pub plate: Option<String>,
    #[serde(default)]
    pub covers: Option<String>,
    #[serde(default)]
    pub off_camera: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneShots {
    pub scene: SceneStrip,
    pub shots: Vec<Shot>,
}

/// Shot sizes as (short form, full name). The shot list shows the short form.
pub const SHOT_SIZES: [(&str, &str); 11] = [
    ("EWS", "Extreme wide shot"),
    ("WS", "Wide shot"),
    ("FS", "Full shot"),
    ("MWS", "Medium wide shot"),
    ("MS", "Medium shot"),
    ("MCU", "Medium close-up"),
    ("CU", "Close-up"),
    ("ECU", "Extreme close-up"),
    ("INS", "Insert"),
    ("OTS", "Over the shoulder"),
    ("2S", "Two shot"),
];

/// The short form of a size: "Close-up" and "cu" are both "CU". Anything
/// else someone typed stays as written.
pub fn short_size(v: &str) -> String {
    let squash = |x: &str| {
        let x = x.trim().to_lowercase();
        x.strip_suffix(" shot").map(str::to_owned).unwrap_or(x)
    };
    let t = squash(v);
    SHOT_SIZES
        .iter()
        .find(|(s, f)| s.to_lowercase() == t || squash(f) == t)
        .map_or_else(|| v.trim().to_owned(), |(s, _)| (*s).to_owned())
}

/// "3-7" as given, "7-3" turned around, anything else (or "") cleared.
fn clean_covers(v: &str) -> String {
    covers_range(v).map_or_else(String::new, |(a, b)| format!("{a}-{b}"))
}

/// A shot's coverage as paragraph offsets from its scene heading, if set.
pub fn covers_range(v: &str) -> Option<(usize, usize)> {
    let (a, b) = v.trim().split_once('-')?;
    let (a, b): (usize, usize) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
    Some((a.min(b), a.max(b)))
}

/// A, B, … Z, AA, AB…
pub(crate) fn letters(mut n: usize) -> String {
    let mut s = Vec::new();
    loop {
        s.push(b'A' + (n % 26) as u8);
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    s.reverse();
    String::from_utf8(s).expect("ASCII")
}

fn order_of<T: ReadTxn>(txn: &T, order: &MapRef, sid: &str) -> Vec<String> {
    match order.get(txn, sid) {
        Some(Out::YArray(a)) => a
            .iter(txn)
            .filter_map(|v| match v {
                Out::Any(Any::String(s)) => Some(s.to_string()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn order_array(doc: &Doc, order: &MapRef, sid: &str) -> ArrayRef {
    let mut txn = doc.transact_mut();
    match order.get(&txn, sid) {
        Some(Out::YArray(a)) => a,
        _ => order.insert(&mut txn, sid, ArrayPrelim::default()),
    }
}

fn shot_patch_fields(p: &ShotPatch) -> [(&'static str, Option<String>); 11] {
    [
        ("size", p.size.clone()),
        ("angle", p.angle.clone()),
        ("movement", p.movement.clone()),
        ("lens", p.lens.clone()),
        ("description", p.description.clone()),
        ("notes", p.notes.clone()),
        (
            "done",
            p.done.map(|d| if d { "yes" } else { "" }.to_owned()),
        ),
        ("vfx", p.vfx.map(|d| if d { "yes" } else { "" }.to_owned())),
        ("plate", p.plate.clone()),
        ("covers", p.covers.as_deref().map(clean_covers)),
        ("off_camera", p.off_camera.clone()),
    ]
}

fn save_fields(
    doc: &Doc,
    shots: &MapRef,
    id: Uuid,
    extra: &[(&str, Option<String>)],
    p: &ShotPatch,
) {
    let fields = shot_patch_fields(p);
    let all: Vec<(&str, &Option<String>)> = extra
        .iter()
        .map(|(k, v)| (*k, v))
        .chain(fields.iter().map(|(k, v)| (*k, v)))
        .collect();
    write(doc, shots, &id.to_string(), &all);
}

impl Workspace {
    /// Every scene in script order with its shots in order.
    pub fn shot_list(&self) -> Vec<SceneShots> {
        let doc = self.catalog.doc();
        let shots = doc.get_or_insert_map(SHOTS);
        let order = doc.get_or_insert_map(ORDER);
        let txn = doc.transact();
        let all: Vec<(Uuid, crate::people::Fields)> = shots
            .keys(&txn)
            .filter_map(|k| Some((Uuid::parse_str(k).ok()?, read(&txn, &shots, k))))
            .collect();
        self.all_strips()
            .into_iter()
            .map(|scene| {
                let ordered = order_of(&txn, &order, &scene.sid);
                let mut mine: Vec<&(Uuid, crate::people::Fields)> = all
                    .iter()
                    .filter(|(_, f)| get(f, "sid") == scene.sid)
                    .collect();
                // Ordered ids first; any the order lost (concurrent edits) after, by id.
                mine.sort_by_key(|(id, _)| {
                    (
                        ordered
                            .iter()
                            .position(|o| *o == id.to_string())
                            .unwrap_or(usize::MAX),
                        *id,
                    )
                });
                let shots = mine
                    .into_iter()
                    .enumerate()
                    .map(|(i, (id, f))| Shot {
                        id: *id,
                        sid: scene.sid.clone(),
                        number: format!("{}{}", scene.number, letters(i)),
                        size: get(f, "size"),
                        angle: get(f, "angle"),
                        movement: get(f, "movement"),
                        lens: get(f, "lens"),
                        description: get(f, "description"),
                        notes: get(f, "notes"),
                        done: get(f, "done") == "yes",
                        vfx: get(f, "vfx") == "yes",
                        plate: get(f, "plate"),
                        covers: get(f, "covers"),
                        off_camera: get(f, "off_camera"),
                    })
                    .collect();
                SceneShots { scene, shots }
            })
            .collect()
    }

    /// Shots whose scene is no longer in any script (its heading was deleted
    /// or the scene cut), so people can review them instead of losing them.
    /// Numbered "X1", "X2"… since their scene number is gone.
    pub fn orphan_shots(&self) -> Vec<Shot> {
        let live: std::collections::HashSet<String> =
            self.all_strips().into_iter().map(|s| s.sid).collect();
        let doc = self.catalog.doc();
        let shots = doc.get_or_insert_map(SHOTS);
        let txn = doc.transact();
        let mut out: Vec<(Uuid, crate::people::Fields)> = shots
            .keys(&txn)
            .filter_map(|k| Some((Uuid::parse_str(k).ok()?, read(&txn, &shots, k))))
            .filter(|(_, f)| !live.contains(&get(f, "sid")))
            .collect();
        out.sort_by_key(|(id, f)| (get(f, "sid"), *id));
        out.into_iter()
            .enumerate()
            .map(|(i, (id, f))| Shot {
                id,
                sid: get(&f, "sid"),
                number: format!("X{}", i + 1),
                size: get(&f, "size"),
                angle: get(&f, "angle"),
                movement: get(&f, "movement"),
                lens: get(&f, "lens"),
                description: get(&f, "description"),
                notes: get(&f, "notes"),
                done: get(&f, "done") == "yes",
                vfx: get(&f, "vfx") == "yes",
                plate: get(&f, "plate"),
                covers: get(&f, "covers"),
                off_camera: get(&f, "off_camera"),
            })
            .collect()
    }

    /// Adds a shot at the end of a scene's list.
    pub fn add_shot(&mut self, sid: &str, patch: &ShotPatch) -> Result<Vec<SceneShots>> {
        if !self.all_strips().iter().any(|s| s.sid == sid) {
            return Err(Error::Invalid("that scene isn't in any script".into()));
        }
        let doc = self.catalog.doc();
        let shots = doc.get_or_insert_map(SHOTS);
        let order = doc.get_or_insert_map(ORDER);
        let id = Uuid::new_v4();
        save_fields(doc, &shots, id, &[("sid", Some(sid.to_owned()))], patch);
        let arr = order_array(doc, &order, sid);
        {
            let mut txn = doc.transact_mut();
            let len = arr.len(&txn);
            arr.insert(&mut txn, len, id.to_string());
        }
        self.persist_catalog()?;
        Ok(self.shot_list())
    }

    fn shot_sid(&self, id: Uuid) -> Result<String> {
        let doc = self.catalog.doc();
        let shots = doc.get_or_insert_map(SHOTS);
        let txn = doc.transact();
        if shots.get(&txn, &id.to_string()).is_none() {
            return Err(Error::Invalid(format!("no shot with id {id}")));
        }
        Ok(get(&read(&txn, &shots, &id.to_string()), "sid"))
    }

    pub fn update_shot(&mut self, id: Uuid, patch: &ShotPatch) -> Result<Vec<SceneShots>> {
        self.shot_sid(id)?;
        let doc = self.catalog.doc();
        let shots = doc.get_or_insert_map(SHOTS);
        save_fields(doc, &shots, id, &[], patch);
        self.persist_catalog()?;
        Ok(self.shot_list())
    }

    pub fn remove_shot(&mut self, id: Uuid) -> Result<Vec<SceneShots>> {
        let sid = self.shot_sid(id)?;
        let number = self
            .shot_list()
            .into_iter()
            .flat_map(|s| s.shots)
            .find(|s| s.id == id)
            .map(|s| format!("Shot {}", s.number))
            .unwrap_or_default();
        let at = {
            let doc = self.catalog.doc();
            let order = doc.get_or_insert_map(ORDER);
            let txn = doc.transact();
            order_of(&txn, &order, &sid)
                .iter()
                .position(|k| *k == id.to_string())
                .unwrap_or(usize::MAX) as u32
        };
        self.remember_removed(SHOTS, id, number).order = Some((ORDER, sid.clone(), at));
        let doc = self.catalog.doc();
        let shots = doc.get_or_insert_map(SHOTS);
        let order = doc.get_or_insert_map(ORDER);
        let arr = order_array(doc, &order, &sid);
        {
            let mut txn = doc.transact_mut();
            shots.remove(&mut txn, &id.to_string());
            let key = id.to_string();
            let at: Vec<u32> = arr
                .iter(&txn)
                .enumerate()
                .filter(|(_, v)| matches!(v, Out::Any(Any::String(s)) if **s == *key))
                .map(|(i, _)| i as u32)
                .collect();
            for i in at.into_iter().rev() {
                arr.remove(&mut txn, i);
            }
        }
        self.persist_catalog()?;
        Ok(self.shot_list())
    }

    /// Moves a shot to position `to` within its scene.
    pub fn move_shot(&mut self, id: Uuid, to: u32) -> Result<Vec<SceneShots>> {
        let sid = self.shot_sid(id)?;
        let current: Vec<String> = self
            .shot_list()
            .into_iter()
            .find(|s| s.scene.sid == sid)
            .map(|s| s.shots.iter().map(|x| x.id.to_string()).collect())
            .unwrap_or_default();
        let mut next: Vec<String> = current
            .into_iter()
            .filter(|x| *x != id.to_string())
            .collect();
        next.insert((to as usize).min(next.len()), id.to_string());
        let doc = self.catalog.doc();
        let order = doc.get_or_insert_map(ORDER);
        {
            let mut txn = doc.transact_mut();
            order.insert(
                &mut txn,
                sid.as_str(),
                ArrayPrelim::from(next.into_iter().map(Any::from).collect::<Vec<_>>()),
            );
        }
        self.persist_catalog()?;
        Ok(self.shot_list())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shot_sizes_shorten() {
        assert_eq!(short_size("Close-up"), "CU");
        assert_eq!(short_size("wide"), "WS");
        assert_eq!(short_size("Wide shot"), "WS");
        assert_eq!(short_size("mcu"), "MCU");
        assert_eq!(short_size("Cowboy"), "Cowboy");
        assert_eq!(short_size(""), "");
    }

    #[test]
    fn letters_count_like_columns() {
        assert_eq!(letters(0), "A");
        assert_eq!(letters(25), "Z");
        assert_eq!(letters(26), "AA");
        assert_eq!(letters(27), "AB");
    }

    #[test]
    fn add_number_move_and_remove_shots() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "T").unwrap();
        ws.import_script(
            "INT. KITCHEN - NIGHT\n\nMara cooks.\n\nEXT. STREET - DAY\n\nRain.\n",
            "s",
        )
        .unwrap();
        let sid = ws.shot_list()[0].scene.sid.clone();
        let p = |d: &str| ShotPatch {
            size: Some("Wide".into()),
            description: Some(d.into()),
            ..Default::default()
        };
        ws.add_shot(&sid, &p("Kitchen, Mara at sink")).unwrap();
        ws.add_shot(&sid, &p("Hands")).unwrap();
        let list = ws.add_shot(&sid, &p("Door")).unwrap();
        let s = &list[0].shots;
        assert_eq!(
            s.iter().map(|x| x.number.as_str()).collect::<Vec<_>>(),
            ["1A", "1B", "1C"]
        );
        assert!(list[1].shots.is_empty());

        let door = s[2].id;
        let list = ws.move_shot(door, 0).unwrap();
        assert_eq!(list[0].shots[0].description, "Door");
        assert_eq!(list[0].shots[0].number, "1A");

        let list = ws
            .update_shot(
                door,
                &ShotPatch {
                    done: Some(true),
                    lens: Some("35mm".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(list[0].shots[0].done);
        assert_eq!(list[0].shots[0].lens, "35mm");

        let list = ws.remove_shot(door).unwrap();
        assert_eq!(list[0].shots.len(), 2);
        assert!(ws.add_shot("nope", &ShotPatch::default()).is_err());

        drop(ws);
        let ws = Workspace::open(dir.path().join("p")).unwrap();
        let s = &ws.shot_list()[0].shots;
        assert_eq!(
            s.iter().map(|x| x.description.as_str()).collect::<Vec<_>>(),
            ["Kitchen, Mara at sink", "Hands"]
        );
    }
}
