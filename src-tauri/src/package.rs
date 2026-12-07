//! "Save a package": every PDF a shoot day (or the whole production) needs,
//! in one zip file of separate PDFs, so it's one thing to send or print.

use std::io::Write;

use prepro_core::Uuid;
use prepro_pdf::Paper;
use tauri::State;

use crate::{AppState, CmdResult, with_ws};

/// What goes in a package, decided up front from the production.
struct Plan {
    days: Vec<(Uuid, String)>,
    scripts: Vec<(Uuid, String)>,
    departments: Vec<(String, String)>,
    frames: bool,
    packets: bool,
    dood: bool,
    equipment: bool,
}

fn clean(name: &str) -> String {
    name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "-")
        .trim()
        .to_owned()
}

/// Saves the package for one shoot day (`day`) or for the whole
/// production, as a zip at `path`. Returns how many PDFs went in.
#[tauri::command]
pub fn export_package(
    state: State<AppState>,
    day: Option<String>,
    path: String,
    paper: Paper,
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
            departments,
            frames: !ws.frames(None).is_empty(),
            packets: ws.pro_on("location_packets") && !ws.location_packets(None).is_empty(),
            dood: ws.pro_on("day_out_of_days"),
            equipment: !ws.equipment().is_empty(),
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
    if day.is_none() {
        for (id, title) in &plan.scripts {
            add(format!("Script - {title}"), &mut |p| {
                crate::export_script_pdf(s(), id.to_string(), "plain".into(), None, None, p, paper)
            });
        }
    }
    add("Shooting schedule".into(), &mut |p| {
        crate::export_schedule_pdf(s(), p, paper)
    });
    add("Shot list".into(), &mut |p| {
        crate::export_shot_list_pdf(s(), p, paper)
    });
    if plan.frames {
        add("Storyboards".into(), &mut |p| {
            crate::export_storyboard_pdf(s(), p, paper)
        });
    }
    for (id, title) in &plan.scripts {
        add(format!("Breakdown sheets - {title}"), &mut |p| {
            crate::export_breakdown_pdf(s(), id.to_string(), p, false, paper)
        });
    }
    for (id, label) in &plan.departments {
        add(format!("Department lists/{label}"), &mut |p| {
            crate::export_department_pdf(s(), id.clone(), p, paper)
        });
    }
    if plan.equipment {
        add("Equipment list".into(), &mut |p| {
            crate::export_equipment_pdf(s(), p, paper)
        });
    }
    add("Contact sheet".into(), &mut |p| {
        crate::export_contacts_pdf(s(), p, paper)
    });
    if plan.packets {
        add("Location packets".into(), &mut |p| {
            crate::export_location_packets_pdf(s(), None, p, paper)
        });
    }
    if plan.dood && day.is_none() {
        add("Day out of days".into(), &mut |p| {
            crate::export_dood_pdf(s(), p, paper)
        });
    }

    let result = (|| -> CmdResult<usize> {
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
