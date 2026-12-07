//! Overheads: top-down plans of a setup, where camera, lighting, grip, and
//! sound mark where their gear goes. One can start from a shot's 3D blocking
//! (its people, props, and camera come along) or from a blank floor.
//!
//! People place everything; the app only stores the plan, draws it, and
//! links each piece of gear to the equipment list when someone asks. Plans
//! live in the catalog document next to shots and equipment, under the
//! equipment list's access.

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::{Map, ReadTxn, Transact};

use crate::error::{Error, Result};
use crate::people::{get, read, write};
use crate::workspace::Workspace;

const OVERHEADS: &str = "overheads";
pub const PLAN_MAX: usize = 256 * 1024;
pub const PICTURE_MAX: usize = 2 * 1024 * 1024;
pub const TITLE_MAX: usize = 120;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Overhead {
    pub id: Uuid,
    /// The scene it's for.
    pub sid: String,
    /// The shot (setup) it's for, if one was picked.
    pub shot: Option<Uuid>,
    /// The storyboard frame whose 3D blocking it started from.
    pub frame: Option<Uuid>,
    pub title: String,
    /// The app's own JSON: the set, cameras, and gear with their places.
    pub plan: String,
    /// The drawing as SVG, kept for PDFs.
    pub picture: String,
}

/// Fields to change; `None` leaves one as it is. An empty `shot` or `frame`
/// clears the link.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverheadPatch {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub shot: Option<String>,
    #[serde(default)]
    pub frame: Option<String>,
    #[serde(default)]
    pub plan: Option<String>,
    #[serde(default)]
    pub picture: Option<String>,
}

/// One piece of gear on a plan, for the PDF's key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverheadGear {
    pub number: usize,
    pub label: String,
    pub department: String,
    /// The equipment list row it's linked to, by name.
    pub equipment: String,
}

fn check_plan(plan: &str) -> Result<()> {
    if plan.len() > PLAN_MAX {
        return Err(Error::Invalid("that overhead is too big".into()));
    }
    if !plan.is_empty()
        && !matches!(
            serde_json::from_str::<serde_json::Value>(plan),
            Ok(serde_json::Value::Object(_))
        )
    {
        return Err(Error::Invalid("that overhead couldn't be read".into()));
    }
    Ok(())
}

fn check_picture(svg: &str) -> Result<()> {
    if svg.len() > PICTURE_MAX {
        return Err(Error::Invalid("that drawing is too big".into()));
    }
    if !svg.is_empty() && !svg.trim_start().starts_with("<svg") {
        return Err(Error::Invalid("that drawing couldn't be read".into()));
    }
    Ok(())
}

/// Which overhead departments ("camera", "lighting", "grip", "sound") a
/// crew department places gear for. Production and direction place all.
fn gear_departments(crew_department: &str) -> Option<&'static [&'static str]> {
    match crew_department {
        "Production" | "Direction" => None,
        "Camera" => Some(&["camera", "notes"]),
        "Lighting and grip" => Some(&["lighting", "grip", "notes"]),
        "Sound" => Some(&["sound", "notes"]),
        _ => Some(&["notes"]),
    }
}

/// Whether the set (actors, furniture, walls) differs between two plans.
fn set_changed(old: &str, new: &str) -> bool {
    let set = |plan: &str| -> serde_json::Value {
        serde_json::from_str::<serde_json::Value>(plan)
            .ok()
            .and_then(|v| v.get("set").cloned())
            .unwrap_or(serde_json::Value::Null)
    };
    let (a, b) = (set(old), set(new));
    let empty = |v: &serde_json::Value| v.is_null() || v.as_array().is_some_and(|a| a.is_empty());
    !(a == b || (empty(&a) && empty(&b)))
}

/// Gear that differs between two plans, by id, with its department.
fn changed_gear(old: &str, new: &str) -> Vec<String> {
    let gear = |plan: &str| -> Vec<serde_json::Value> {
        serde_json::from_str::<serde_json::Value>(plan)
            .ok()
            .and_then(|v| v.get("gear").and_then(|g| g.as_array()).cloned())
            .unwrap_or_default()
    };
    let (a, b) = (gear(old), gear(new));
    let id = |g: &serde_json::Value| {
        g.get("id")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_owned()
    };
    let dept = |g: &serde_json::Value| {
        g.get("dept")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_owned()
    };
    let mut out = Vec::new();
    for g in &a {
        match b.iter().find(|x| id(x) == id(g)) {
            Some(n) if n == g => {}
            Some(n) => {
                out.push(dept(g));
                out.push(dept(n));
            }
            None => out.push(dept(g)),
        }
    }
    for g in &b {
        if !a.iter().any(|x| id(x) == id(g)) {
            out.push(dept(g));
        }
    }
    out
}

impl Workspace {
    /// The overhead departments this person may place gear for: `None` for
    /// all (working alone, the producer, direction, or someone whose job
    /// isn't known here).
    pub fn my_gear_departments(&self) -> Option<Vec<String>> {
        let access = self.access?;
        if access.producer {
            return None;
        }
        let me = self.me()?;
        let roles = crate::access::crew_roles();
        let mut out: Vec<String> = Vec::new();
        for r in &me.roles {
            let dept = roles
                .iter()
                .find(|x| x.role.eq_ignore_ascii_case(r))
                .map(|x| x.department.as_str())
                .unwrap_or("");
            match gear_departments(dept) {
                None => return None,
                Some(d) => out.extend(d.iter().map(|x| (*x).to_owned())),
            }
        }
        out.dedup();
        Some(out)
    }

    /// Overheads in scene order, then the order they were made; only one
    /// scene's when given.
    pub fn overheads(&self, sid: Option<&str>) -> Vec<Overhead> {
        let scene_order: Vec<String> = self.all_strips().into_iter().map(|s| s.sid).collect();
        let doc = self.catalog.doc();
        // Read-only, so it is safe while a caller holds a transaction.
        let txn = doc.transact();
        let Some(map) = txn.get_map(OVERHEADS) else {
            return Vec::new();
        };
        let mut out: Vec<(usize, f64, Overhead)> = map
            .keys(&txn)
            .filter_map(|k| {
                let id = Uuid::parse_str(k).ok()?;
                let f = read(&txn, &map, k);
                let scene = get(&f, "sid");
                if scene.is_empty() || sid.is_some_and(|s| s != scene) {
                    return None;
                }
                Some((
                    scene_order
                        .iter()
                        .position(|s| *s == scene)
                        .unwrap_or(usize::MAX),
                    get(&f, "pos").parse().unwrap_or(0.0),
                    Overhead {
                        id,
                        sid: scene,
                        shot: Uuid::parse_str(&get(&f, "shot")).ok(),
                        frame: Uuid::parse_str(&get(&f, "frame")).ok(),
                        title: get(&f, "title"),
                        plan: get(&f, "plan"),
                        picture: get(&f, "picture"),
                    },
                ))
            })
            .collect();
        out.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then(a.1.total_cmp(&b.1))
                .then(a.2.id.cmp(&b.2.id))
        });
        out.into_iter().map(|(_, _, o)| o).collect()
    }

    fn overhead(&self, id: Uuid) -> Result<Overhead> {
        self.overheads(None)
            .into_iter()
            .find(|o| o.id == id)
            .ok_or_else(|| Error::Invalid("that overhead is gone".into()))
    }

    fn check_links(&self, sid: &str, p: &OverheadPatch) -> Result<()> {
        if let Some(t) = &p.title
            && t.trim().chars().count() > TITLE_MAX
        {
            return Err(Error::Invalid(format!(
                "keep the name short ({TITLE_MAX} characters at most)"
            )));
        }
        if let Some(shot) = p.shot.as_deref().filter(|s| !s.is_empty()) {
            let ok = Uuid::parse_str(shot).is_ok_and(|id| {
                self.shot_list()
                    .into_iter()
                    .filter(|s| s.scene.sid == sid)
                    .flat_map(|s| s.shots)
                    .any(|s| s.id == id)
            });
            if !ok {
                return Err(Error::Invalid(
                    "that shot isn't on this scene's shot list".into(),
                ));
            }
        }
        if let Some(frame) = p.frame.as_deref().filter(|s| !s.is_empty()) {
            let ok =
                Uuid::parse_str(frame).is_ok_and(|id| self.frames(None).iter().any(|f| f.id == id));
            if !ok {
                return Err(Error::Invalid("that storyboard frame is gone".into()));
            }
        }
        if let Some(plan) = &p.plan {
            check_plan(plan)?;
        }
        if let Some(svg) = &p.picture {
            check_picture(svg)?;
        }
        Ok(())
    }

    fn write_overhead(&self, id: Uuid, extra: &[(&str, &Option<String>)], p: &OverheadPatch) {
        let doc = self.catalog.doc();
        let map = doc.get_or_insert_map(OVERHEADS);
        let mut fields: Vec<(&str, &Option<String>)> = extra.to_vec();
        fields.extend([
            ("title", &p.title),
            ("shot", &p.shot),
            ("frame", &p.frame),
            ("plan", &p.plan),
            ("picture", &p.picture),
        ]);
        write(doc, &map, &id.to_string(), &fields);
    }

    /// Adds an overhead to a scene, after its others.
    pub fn add_overhead(&mut self, sid: &str, p: &OverheadPatch) -> Result<Overhead> {
        if !self.all_strips().iter().any(|s| s.sid == sid) {
            return Err(Error::Invalid(
                "that scene isn't in the script any more".into(),
            ));
        }
        self.check_links(sid, p)?;
        let id = Uuid::new_v4();
        let pos = Some(self.overheads(Some(sid)).len().to_string());
        let scene = Some(sid.to_owned());
        self.write_overhead(id, &[("sid", &scene), ("pos", &pos)], p);
        self.persist_catalog()?;
        self.overhead(id)
    }

    pub fn update_overhead(&mut self, id: Uuid, p: &OverheadPatch) -> Result<Overhead> {
        let o = self.overhead(id)?;
        self.check_links(&o.sid, p)?;
        if let (Some(plan), Some(_)) = (&p.plan, self.my_gear_departments())
            && set_changed(&o.plan, plan)
        {
            return Err(Error::ReadOnly(
                "only production and direction move the set on an overhead".into(),
            ));
        }
        if let (Some(plan), Some(mine)) = (&p.plan, self.my_gear_departments())
            && let Some(other) = changed_gear(&o.plan, plan)
                .into_iter()
                .find(|d| !mine.contains(d))
        {
            return Err(Error::ReadOnly(format!(
                "only the {other} department changes its own gear on an overhead"
            )));
        }
        self.write_overhead(id, &[], p);
        self.persist_catalog()?;
        self.overhead(id)
    }

    pub fn remove_overhead(&mut self, id: Uuid) -> Result<()> {
        self.overhead(id)?;
        let doc = self.catalog.doc();
        let map = doc.get_or_insert_map(OVERHEADS);
        map.remove(&mut doc.transact_mut(), &id.to_string());
        self.persist_catalog()
    }

    /// The numbered key of an overhead's gear, as drawn on the plan, with
    /// the names of linked equipment rows.
    pub fn overhead_gear(&self, o: &Overhead) -> Vec<OverheadGear> {
        let Ok(serde_json::Value::Object(plan)) = serde_json::from_str(&o.plan) else {
            return Vec::new();
        };
        let equipment = self.equipment();
        let text = |v: &serde_json::Value, k: &str| {
            v.get(k)
                .and_then(|x| x.as_str())
                .unwrap_or_default()
                .trim()
                .to_owned()
        };
        plan.get("gear")
            .and_then(|g| g.as_array())
            .map(|gear| {
                gear.iter()
                    .enumerate()
                    .map(|(i, g)| OverheadGear {
                        number: i + 1,
                        label: text(g, "label"),
                        department: text(g, "dept"),
                        equipment: Uuid::parse_str(&text(g, "equipment"))
                            .ok()
                            .and_then(|id| equipment.iter().find(|e| e.id == id))
                            .map(|e| e.name.clone())
                            .unwrap_or_default(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::equipment::EquipmentPatch;
    use crate::shots::ShotPatch;

    #[test]
    fn crew_change_only_their_own_gear() {
        let old =
            r#"{"gear":[{"id":"a","dept":"lighting","x":1},{"id":"b","dept":"sound","x":1}]}"#;
        let moved =
            r#"{"gear":[{"id":"a","dept":"lighting","x":2},{"id":"b","dept":"sound","x":1}]}"#;
        assert_eq!(changed_gear(old, moved), ["lighting", "lighting"]);
        let gone = r#"{"gear":[{"id":"a","dept":"lighting","x":1}]}"#;
        assert_eq!(changed_gear(old, gone), ["sound"]);
        assert_eq!(gear_departments("Sound"), Some(&["sound", "notes"][..]));
        assert_eq!(gear_departments("Direction"), None);
        assert!(!set_changed(old, moved), "no set on either side");
        let with_set = r#"{"set":[{"id":"s","x":1}],"gear":[]}"#;
        assert!(set_changed(old, with_set));
        assert!(!set_changed(with_set, with_set));
    }

    #[test]
    fn overheads_belong_to_scenes_and_link_gear() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "Night").unwrap();
        ws.import_script(
            "INT. KITCHEN - NIGHT\n\nMara waits.\n\nEXT. YARD - NIGHT\n\nRain.\n",
            "Draft",
        )
        .unwrap();
        let strips = ws.board().unscheduled;
        let (kitchen, yard) = (strips[0].sid.clone(), strips[1].sid.clone());
        let shot = ws.add_shot(&kitchen, &ShotPatch::default()).unwrap()[0].shots[0].id;

        assert!(ws.add_overhead("nope", &OverheadPatch::default()).is_err());
        let bad_shot = OverheadPatch {
            shot: Some(shot.to_string()),
            ..Default::default()
        };
        assert!(
            ws.add_overhead(&yard, &bad_shot).is_err(),
            "shot is in another scene"
        );
        let lamp = ws
            .add_equipment(&EquipmentPatch {
                department: Some("Grip and electric".into()),
                name: Some("Aputure 300d".into()),
                ..Default::default()
            })
            .unwrap()[0]
            .id;
        let plan = format!(
            r#"{{"v":1,"gear":[{{"label":"Key light","dept":"Lighting","equipment":"{lamp}"}},{{"label":"C-stand","dept":"Grip"}}]}}"#
        );
        let yard_plan = ws.add_overhead(&yard, &OverheadPatch::default()).unwrap();
        let o = ws
            .add_overhead(
                &kitchen,
                &OverheadPatch {
                    title: Some(" Wide ".into()),
                    shot: Some(shot.to_string()),
                    plan: Some(plan),
                    picture: Some("<svg></svg>".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(o.title, "Wide");
        assert_eq!(o.shot, Some(shot));
        let all = ws.overheads(None);
        assert_eq!(
            all.iter().map(|o| o.id).collect::<Vec<_>>(),
            [o.id, yard_plan.id],
            "scene order"
        );
        let gear = ws.overhead_gear(&o);
        assert_eq!(gear[0].equipment, "Aputure 300d");
        assert_eq!((gear[1].number, gear[1].label.as_str()), (2, "C-stand"));

        let mut bad = |p: OverheadPatch| ws.update_overhead(o.id, &p).is_err();
        assert!(bad(OverheadPatch {
            plan: Some("[1]".into()),
            ..Default::default()
        }));
        assert!(bad(OverheadPatch {
            picture: Some("<script>".into()),
            ..Default::default()
        }));
        let cleared = ws
            .update_overhead(
                o.id,
                &OverheadPatch {
                    shot: Some(String::new()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(cleared.shot, None);
        ws.remove_overhead(o.id).unwrap();
        assert_eq!(ws.overheads(Some(&kitchen)).len(), 0);
    }
}
