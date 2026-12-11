//! "Save a package": every PDF a shoot day (or the whole production) needs,
//! in one zip file of separate PDFs, or joined into one PDF with a bookmark
//! for each paper, so it's one thing to send or print.

use std::io::Write;

use prepro_core::Uuid;
use prepro_pdf::Paper;
use tauri::State;

use crate::{AppState, CmdResult, with_ws};

/// What goes in a package, decided up front from the production.
struct Plan {
    days: Vec<(Uuid, String)>,
    scripts: Vec<(Uuid, String)>,
    /// Scripts with shots on the shot list, which get a lined script too.
    lined: std::collections::HashSet<Uuid>,
    departments: Vec<(String, String)>,
    frames: bool,
    overheads: bool,
    packets: bool,
    dood: bool,
    equipment: bool,
    time_sheets: bool,
    /// For one shoot day: the scenes on it, so breakdown sheets are only theirs.
    day_scenes: Option<std::collections::HashSet<String>>,
    /// Paperwork the production hid (Production Home card keys).
    hidden: Vec<String>,
}

impl Plan {
    fn shows(&self, key: &str) -> bool {
        !self.hidden.iter().any(|h| h == key)
    }
}

/// Joins PDFs into one, in order, with a bookmark for each.
fn combine(parts: &[(String, std::path::PathBuf)]) -> Result<Vec<u8>, String> {
    use lopdf::{Bookmark, Document, Object, ObjectId};
    let mut out = Document::with_version("1.7");
    let mut max_id = 1;
    let mut pages: Vec<(ObjectId, Object)> = Vec::new();
    let mut catalog: Option<(ObjectId, Object)> = None;
    let mut tree: Option<(ObjectId, lopdf::Dictionary)> = None;
    for (name, file) in parts {
        let mut doc = Document::load(file).map_err(|e| format!("couldn't read {name}: {e}"))?;
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;
        let mine: Vec<ObjectId> = doc.get_pages().into_values().collect();
        let Some(&first) = mine.first() else { continue };
        let title = name.trim_end_matches(".pdf").replace('/', " - ");
        out.add_bookmark(Bookmark::new(title, [0.0, 0.0, 0.0], 0, first), None);
        for id in &mine {
            if let Ok(o) = doc.get_object(*id) {
                pages.push((*id, o.clone()));
            }
        }
        for (id, object) in doc.objects {
            match object.type_name().unwrap_or(b"") {
                b"Catalog" => {
                    if catalog.is_none() {
                        catalog = Some((id, object));
                    }
                }
                b"Pages" => {
                    if tree.is_none()
                        && let Ok(d) = object.as_dict()
                    {
                        tree = Some((id, d.clone()));
                    }
                }
                b"Page" | b"Outlines" | b"Outline" => {}
                _ => {
                    out.objects.insert(id, object);
                }
            }
        }
    }
    let (Some((catalog_id, catalog)), Some((pages_id, mut tree))) = (catalog, tree) else {
        return Err("there was nothing to put in the PDF".into());
    };
    for (id, page) in &pages {
        if let Ok(d) = page.as_dict() {
            let mut d = d.clone();
            d.set("Parent", pages_id);
            out.objects.insert(*id, Object::Dictionary(d));
        }
    }
    tree.set("Count", pages.len() as u32);
    tree.set(
        "Kids",
        pages
            .iter()
            .map(|(id, _)| Object::Reference(*id))
            .collect::<Vec<_>>(),
    );
    tree.remove(b"Parent");
    out.objects.insert(pages_id, Object::Dictionary(tree));
    let mut catalog = catalog.as_dict().map_err(|e| e.to_string())?.clone();
    catalog.set("Pages", pages_id);
    catalog.set("PageMode", "UseOutlines");
    // These point into the first paper only, so they'd be wrong here.
    for key in [
        &b"Outlines"[..],
        b"Names",
        b"Dests",
        b"StructTreeRoot",
        b"MarkInfo",
        b"PageLabels",
    ] {
        catalog.remove(key);
    }
    out.objects.insert(catalog_id, Object::Dictionary(catalog));
    out.trailer.set("Root", catalog_id);
    out.max_id = out.objects.keys().map(|k| k.0).max().unwrap_or(0);
    out.renumber_objects();
    if let Some(outline) = out.build_outline()
        && let Ok(Object::Dictionary(d)) = out.get_object_mut(catalog_id)
    {
        d.set("Outlines", Object::Reference(outline));
    }
    let mut bytes = Vec::new();
    out.save_to(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes)
}

fn clean(name: &str) -> String {
    name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "-")
        .trim()
        .to_owned()
}

/// Saves the package for one shoot day (`day`) or for the whole
/// production, as a zip at `path`, or as one PDF when `combined`. Returns
/// how many PDFs went in.
#[tauri::command]
pub fn export_package(
    state: State<AppState>,
    day: Option<String>,
    path: String,
    paper: Paper,
    combined: Option<bool>,
) -> CmdResult<usize> {
    let day = day.as_deref().map(crate::parse_id).transpose()?;
    let plan = with_ws(&state, |ws| {
        let board = ws.board();
        let label = |d: &prepro_core::board::BoardDay| {
            format!(
                "{} {}",
                if d.second_unit { "2nd unit day" } else { "Day" },
                d.number
            )
        };
        let days: Vec<(Uuid, String)> = board
            .days
            .iter()
            .filter(|d| day.is_none_or(|x| x == d.id))
            .map(|d| (d.id, label(d)))
            .collect();
        let scripts = ws
            .project()
            .manifest()
            .documents
            .iter()
            .filter(|d| d.kind == prepro_core::project::DocumentKind::Script)
            .map(|d| (d.id, d.title.clone()))
            .collect();
        let lined = ws
            .shot_list()
            .into_iter()
            .filter(|s| !s.shots.is_empty())
            .map(|s| s.scene.script)
            .collect();
        let departments = ws
            .project()
            .manifest()
            .palette
            .iter()
            .filter(|c| ws.department(&c.id).is_ok_and(|items| !items.is_empty()))
            .map(|c| (c.id.clone(), c.label.clone()))
            .collect();
        Ok(Plan {
            days,
            scripts,
            lined,
            departments,
            frames: !ws.frames(None).is_empty(),
            overheads: !ws.overheads(None).is_empty(),
            packets: ws.pro_on("location_packets") && !ws.location_packets(None).is_empty(),
            dood: ws.pro_on("day_out_of_days"),
            equipment: !ws.equipment().is_empty(),
            time_sheets: ws.pro_on("union_paperwork"),
            day_scenes: day.map(|x| {
                board
                    .days
                    .iter()
                    .filter(|d| d.id == x)
                    .flat_map(|d| d.strips.iter())
                    .filter_map(|st| match st {
                        prepro_core::board::BoardStrip::Scene { scene } => Some(scene.sid.clone()),
                        _ => None,
                    })
                    .collect()
            }),
            hidden: ws.project().manifest().pro.hidden.clone(),
        })
    })?;
    if day.is_some() && plan.days.is_empty() {
        return Err("That shoot day isn't on the stripboard any more.".into());
    }

    let tmp = std::env::temp_dir().join(format!("prepro-package-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let mut made: Vec<(String, std::path::PathBuf)> = Vec::new();
    let mut add = |name: String, f: &mut dyn FnMut(String) -> CmdResult<()>| {
        let file = tmp.join(format!("{}.pdf", made.len()));
        // A paper that can't be made (an empty list) is just left out.
        if f(file.to_string_lossy().into_owned()).is_ok() {
            made.push((format!("{}.pdf", clean(&name)), file));
        }
    };
    let s = || state.clone();

    for (id, label) in &plan.days {
        let folder = if day.is_some() {
            String::new()
        } else {
            "Call sheets/".into()
        };
        if plan.shows("call_sheets") {
            add(format!("{folder}Call sheet - {label}"), &mut |p| {
                crate::export_call_sheet_pdf(s(), id.to_string(), p, paper)
            });
            let folder = if day.is_some() {
                String::new()
            } else {
                "Sides/".into()
            };
            add(format!("{folder}Sides - {label}"), &mut |p| {
                crate::export_sides_pdf(s(), id.to_string(), p, paper)
            });
        }
        if plan.time_sheets && plan.shows("exhibit_g") {
            let folder = if day.is_some() {
                String::new()
            } else {
                "Actor time sheets/".into()
            };
            add(format!("{folder}Actor time sheet - {label}"), &mut |p| {
                crate::export_exhibit_g_pdf(s(), id.to_string(), p, paper)
            });
        }
    }
    if day.is_none() && plan.shows("script") {
        for (id, title) in &plan.scripts {
            add(format!("Script - {title}"), &mut |p| {
                crate::export_script_pdf(s(), id.to_string(), "plain".into(), None, None, p, paper)
            });
            if plan.lined.contains(id) && plan.shows("shot_list") {
                add(format!("Lined script - {title}"), &mut |p| {
                    crate::export_script_pdf(
                        s(),
                        id.to_string(),
                        "lined".into(),
                        None,
                        None,
                        p,
                        paper,
                    )
                });
            }
        }
    }
    if plan.shows("stripboard") {
        add("Shooting schedule".into(), &mut |p| {
            crate::export_schedule_pdf(s(), p, paper)
        });
    }
    if plan.shows("shot_list") {
        add("Shot list".into(), &mut |p| {
            crate::export_shot_list_pdf(s(), p, paper)
        });
    }
    if plan.frames && plan.shows("storyboards") {
        add("Storyboards".into(), &mut |p| {
            crate::export_storyboard_pdf(s(), p, paper)
        });
    }
    if plan.overheads && plan.shows("overheads") {
        add("Overheads".into(), &mut |p| {
            crate::export_overheads_pdf(s(), None, p, paper)
        });
    }
    for (id, title) in plan.scripts.iter().filter(|_| plan.shows("breakdown")) {
        add(format!("Breakdown sheets - {title}"), &mut |p| {
            crate::breakdown_pdf(
                s(),
                id.to_string(),
                p,
                false,
                paper,
                plan.day_scenes.as_ref(),
            )
        });
    }
    for (id, label) in plan
        .departments
        .iter()
        .filter(|_| plan.shows("departments"))
    {
        add(format!("Department lists/{label}"), &mut |p| {
            crate::export_department_pdf(s(), id.clone(), p, paper)
        });
    }
    if plan.equipment && plan.shows("equipment") {
        add("Equipment list".into(), &mut |p| {
            crate::export_equipment_pdf(s(), p, paper)
        });
    }
    if plan.shows("people") {
        add("Contact sheet".into(), &mut |p| {
            crate::export_contacts_pdf(s(), p, paper)
        });
    }
    if plan.packets && plan.shows("people") {
        add("Location packets".into(), &mut |p| {
            crate::export_location_packets_pdf(s(), None, p, paper)
        });
    }
    if plan.dood && day.is_none() && plan.shows("day_out_of_days") {
        add("Day out of days".into(), &mut |p| {
            crate::export_dood_pdf(s(), p, paper)
        });
    }

    let result = (|| -> CmdResult<usize> {
        if combined.unwrap_or(false) {
            let bytes = combine(&made)?;
            std::fs::write(&path, bytes)
                .map_err(|e| format!("couldn't save the package to {path}: {e}"))?;
            return Ok(made.len());
        }
        let file = std::fs::File::create(&path)
            .map_err(|e| format!("couldn't save the package to {path}: {e}"))?;
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        for (name, file) in &made {
            let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
            zip.start_file(name.as_str(), opts)
                .map_err(|e| e.to_string())?;
            zip.write_all(&bytes).map_err(|e| e.to_string())?;
        }
        zip.finish().map_err(|e| e.to_string())?;
        Ok(made.len())
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combines_pdfs_in_order_with_every_page() {
        let dir = std::env::temp_dir().join(format!("prepro-combine-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let sheet = |n: usize| prepro_core::ExhibitG {
            day: Uuid::new_v4(),
            day_number: n,
            day_count: 2,
            second_unit: false,
            date: String::new(),
            production: "Night".into(),
            rows: vec![],
            penalties: 0,
        };
        let mut parts = Vec::new();
        for n in 1..=2 {
            let file = dir.join(format!("{n}.pdf"));
            std::fs::write(&file, prepro_pdf::exhibit_g(&sheet(n), Paper::A4).unwrap()).unwrap();
            parts.push((format!("Sheet {n}.pdf"), file));
        }
        let bytes = combine(&parts).unwrap();
        let doc = lopdf::Document::load_mem(&bytes).unwrap();
        assert_eq!(doc.get_pages().len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
