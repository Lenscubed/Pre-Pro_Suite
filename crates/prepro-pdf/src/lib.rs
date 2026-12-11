//! PDF output for Pre-Pro Suite paperwork, typeset with Typst.
//!
//! Each paperwork type has a Typst template in `templates/`. The data goes in
//! as a JSON file the template reads, so nothing people typed is ever
//! interpreted as markup. Fonts are bundled (both SIL Open Font License), so
//! output looks the same on every computer and needs no network.

use std::sync::LazyLock;

use prepro_core::{
    Board, BoardStrip, CallSheet, CastMember, CategoryStyle, ContactSheet, DailyReport,
    DayOutOfDays, DepartmentItem, EquipmentItem, ExhibitG, Frame, LocationPacket, Scene,
    SceneShots, SceneStatus, SceneStrip, TagStatus, fountain::ElementKind,
};
use serde::Serialize;
use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("couldn't lay out the PDF: {0}")]
    Typeset(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Paper size for printed paperwork.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Paper {
    #[default]
    UsLetter,
    A4,
}

/// Breakdown sheets for every scene of one script, one page per scene.
pub fn breakdown_sheets(
    production: &str,
    script: &str,
    scenes: &[Scene],
    palette: &[CategoryStyle],
    include_suggested: bool,
    paper: Paper,
) -> Result<Vec<u8>> {
    #[derive(Serialize)]
    struct Group<'a> {
        label: &'a str,
        color: &'a str,
        items: Vec<String>,
    }
    #[derive(Serialize)]
    struct SheetScene<'a> {
        number: &'a str,
        heading: &'a str,
        int_ext: &'a str,
        set: &'a str,
        time: &'a str,
        pages: String,
        sheet: usize,
        synopsis: &'a str,
        speaking: &'a [String],
        groups: Vec<Group<'a>>,
    }
    let sheets: Vec<SheetScene> = scenes
        .iter()
        .enumerate()
        .map(|(i, s)| SheetScene {
            sheet: i + 1,
            synopsis: &s.synopsis,
            number: &s.number,
            heading: &s.heading,
            int_ext: s.int_ext.as_deref().unwrap_or(""),
            set: &s.set,
            time: s.time.as_deref().unwrap_or(""),
            pages: pages(s.eighths),
            speaking: &s.speaking,
            groups: palette
                .iter()
                .map(|c| Group {
                    label: &c.label,
                    color: &c.color,
                    items: s
                        .tags
                        .iter()
                        .filter(|t| t.category == c.id)
                        .filter(|t| include_suggested || t.status == TagStatus::Accepted)
                        // Names as the catalog spells them, not the script's capitals.
                        .map(|t| prepro_core::tidy_name(&t.category, &t.name))
                        .collect(),
                })
                .collect(),
        })
        .collect();
    let data = serde_json::json!({
        "production": production,
        "script": script,
        "paper": paper,
        "count": scenes.len(),
        "scenes": sheets,
    });
    render(include_str!("../templates/breakdown.typ"), &data)
}

/// One department's list: each element with its scenes and page count.
pub fn department_list(
    production: &str,
    category: &CategoryStyle,
    items: &[DepartmentItem],
    paper: Paper,
) -> Result<Vec<u8>> {
    let rows: Vec<_> = items
        .iter()
        .map(|i| {
            serde_json::json!({
                "name": i.element.name,
                "notes": i.element.notes,
                "scenes": i.scenes.join(", "),
                "pages": pages(i.eighths),
            })
        })
        .collect();
    let data = serde_json::json!({
        "production": production,
        "label": category.label,
        "color": category.color,
        "paper": paper,
        "items": rows,
    });
    render(include_str!("../templates/department.typ"), &data)
}

/// Strip color by the industry convention: white for interior day, yellow
/// for exterior day, blue for interior night, green for exterior night.
pub fn strip_color(int_ext: Option<&str>, time: Option<&str>) -> &'static str {
    let ext = int_ext.is_some_and(|s| s.trim().to_uppercase().starts_with("EXT"));
    let t = time.unwrap_or("").to_uppercase();
    let night = ["NIGHT", "EVENING", "DUSK"].iter().any(|w| t.contains(w));
    match (ext, night) {
        (false, false) => "#ffffff",
        (true, false) => "#fff3a3",
        (false, true) => "#b9d4ff",
        (true, true) => "#bfe8c4",
    }
}

/// The shooting schedule: every day with its strips, then unscheduled scenes.
///
/// Cast show as their cast ID numbers, the way strips do, with a key at the
/// end; characters not on the cast list keep their names.
pub fn schedule(
    production: &str,
    board: &Board,
    cast: &[CastMember],
    paper: Paper,
) -> Result<Vec<u8>> {
    let mut used = std::collections::BTreeSet::new();
    let mut cast_cell = |s: &SceneStrip| {
        let mut ids = Vec::new();
        let mut names = Vec::new();
        for n in &s.cast {
            match cast.iter().find(|m| m.element.name.eq_ignore_ascii_case(n)) {
                Some(m) => {
                    used.insert(m.number);
                    ids.push(m.number);
                }
                None => names.push(n.clone()),
            }
        }
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter()
            .map(|i| i.to_string())
            .chain(names)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut row = |s: &SceneStrip| {
        serde_json::json!({
            "kind": "scene",
            "number": s.shown_number(),
            "int_ext": s.int_ext.as_deref().unwrap_or(""),
            "set": s.set,
            "time": s.time.as_deref().unwrap_or(""),
            "pages": pages(s.eighths),
            "cast": cast_cell(s),
            "synopsis": s.synopsis,
            "color": strip_color(s.int_ext.as_deref(), s.time.as_deref()),
        })
    };
    let days: Vec<_> = board
        .days
        .iter()
        .map(|d| {
            let strips: Vec<_> = d
                .strips
                .iter()
                .map(|s| match s {
                    BoardStrip::Scene { scene } => row(scene),
                    BoardStrip::Missing { .. } => serde_json::json!({ "kind": "banner", "text": "Scene removed from the script" }),
                    BoardStrip::Banner { text } => serde_json::json!({ "kind": "banner", "text": text }),
                })
                .collect();
            serde_json::json!({
                "label": d.label(),
                "date": d.date,
                "notes": d.notes,
                "pages": pages(d.eighths),
                "strips": strips,
            })
        })
        .collect();
    let unscheduled: Vec<_> = board.unscheduled.iter().map(&mut row).collect();
    let key: Vec<_> = cast
        .iter()
        .filter(|m| used.contains(&m.number))
        .map(|m| {
            serde_json::json!({
                "number": m.number.to_string(),
                "character": m.element.name,
                "actor": m.actor,
            })
        })
        .collect();
    let data = serde_json::json!({
        "production": production,
        "paper": paper,
        "days": days,
        "unscheduled": unscheduled,
        "cast_key": key,
    });
    render(include_str!("../templates/schedule.typ"), &data)
}

/// An actor time sheet (Exhibit G style) for one shoot day, landscape.
pub fn exhibit_g(sheet: &ExhibitG, paper: Paper) -> Result<Vec<u8>> {
    let data = serde_json::json!({
        "paper": paper,
        "production": sheet.production,
        "day_label": format!(
            "{} {} of {}",
            if sheet.second_unit { "2nd unit day" } else { "Day" },
            sheet.day_number,
            sheet.day_count
        ),
        "date": sheet.date,
        "rows": sheet.rows,
        "penalties": sheet.penalties,
    });
    render(include_str!("../templates/exhibit_g.typ"), &data)
}

/// A daily production report.
pub fn daily_report(report: &DailyReport, paper: Paper) -> Result<Vec<u8>> {
    let status = |s: SceneStatus| match s {
        SceneStatus::Unknown => "",
        SceneStatus::Done => "Done",
        SceneStatus::Partial => "Part done",
        SceneStatus::NotShot => "Not shot",
    };
    let scenes: Vec<_> = report
        .scenes
        .iter()
        .map(|s| {
            serde_json::json!({
                "number": s.scene.shown_number(),
                "int_ext": s.scene.int_ext.as_deref().unwrap_or(""),
                "set": s.scene.set,
                "time": s.scene.time.as_deref().unwrap_or(""),
                "pages": pages(s.scene.eighths),
                "shots_done": s.shots_done,
                "shots_total": s.shots_total,
                "status": status(s.status),
            })
        })
        .collect();
    let data = serde_json::json!({
        "production": report.production,
        "paper": paper,
        "day_label": format!(
            "{} {} of {}",
            if report.second_unit { "2nd unit day" } else { "Day" },
            report.day_number,
            report.day_count
        ),
        "date": report.date,
        "planned": report.planned,
        "actual": report.actual,
        "pages_scheduled": pages(report.eighths_scheduled),
        "pages_done": if report.eighths_done == 0 { "0".to_owned() } else { pages(report.eighths_done) },
        "scenes_done": report.scenes.iter().filter(|s| s.status == SceneStatus::Done).count(),
        "shots_done": report.shots_done,
        "shots_total": report.shots_total,
        "scenes": scenes,
        "cast": report.cast,
        "delays": report.delays,
        "incidents": report.incidents,
        "notes": report.notes,
    });
    render(include_str!("../templates/report.typ"), &data)
}

/// Location packets: one or more pages per location, with its photos.
/// `photo` reads a picture's bytes by blob hash.
pub fn location_packets(
    production: &str,
    packets: &[LocationPacket],
    photo: impl Fn(&str) -> Option<Vec<u8>>,
    paper: Paper,
) -> Result<Vec<u8>> {
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut locations = Vec::new();
    for p in packets {
        let mut photos = Vec::new();
        for i in &p.photos {
            let Some(bytes) = photo(&i.blob) else {
                continue;
            };
            let path = format!("/photos/{}", i.blob);
            if !files.iter().any(|(f, _)| *f == path) {
                files.push((path.clone(), bytes));
            }
            photos.push(serde_json::json!({ "path": path, "caption": i.caption }));
        }
        locations.push(serde_json::json!({
            "location": p.location,
            "days": p.days.iter().map(|d| serde_json::json!({
                "label": d.label,
                "date": short_date(&d.date),
            })).collect::<Vec<_>>(),
            "photos": photos,
        }));
    }
    let data = serde_json::json!({
        "production": production,
        "paper": paper,
        "locations": locations,
    });
    render_with(include_str!("../templates/packet.typ"), &data, files)
}

/// Everyone's phone and email on one sheet: crew by department, then cast.
pub fn contact_sheet(sheet: &ContactSheet, paper: Paper) -> Result<Vec<u8>> {
    let mut departments: Vec<(String, Vec<serde_json::Value>)> = Vec::new();
    for m in &sheet.crew {
        let dept = if m.department.trim().is_empty() {
            "Other".to_owned()
        } else {
            m.department.clone()
        };
        let row = serde_json::json!({
            "name": m.name, "role": m.role, "phone": m.phone, "email": m.email,
        });
        match departments.iter_mut().find(|(d, _)| *d == dept) {
            Some((_, rows)) => rows.push(row),
            None => departments.push((dept, vec![row])),
        }
    }
    let mut cast: Vec<&CastMember> = sheet.cast.iter().collect();
    cast.sort_by_key(|m| (m.number, m.element.name.clone()));
    let data = serde_json::json!({
        "production": sheet.production,
        "paper": paper,
        "info": sheet.info,
        "departments": departments
            .into_iter()
            .map(|(name, people)| serde_json::json!({ "name": name, "people": people }))
            .collect::<Vec<_>>(),
        "cast": cast.iter().map(|m| serde_json::json!({
            "number": m.number.to_string(),
            "character": m.element.name,
            "actor": m.actor,
            "phone": m.phone,
            "email": m.email,
        })).collect::<Vec<_>>(),
    });
    render(include_str!("../templates/contacts.typ"), &data)
}

/// One day's call sheet.
pub fn call_sheet(sheet: &CallSheet, paper: Paper) -> Result<Vec<u8>> {
    let plan = sheet.plan.as_ref();
    // Lunch and wrap fall back to the times worked out from scene estimates.
    let mut times = sheet.times.clone();
    if let Some(p) = plan {
        if times.lunch.trim().is_empty() {
            times.lunch = p
                .lunch
                .as_ref()
                .map(|l| format!("About {l}"))
                .unwrap_or_default();
        }
        if times.wrap.trim().is_empty() {
            times.wrap = format!("About {}", p.wrap);
        }
    }
    // Crew and shooting call fall back to the ones worked out from each other.
    if times.crew_call.trim().is_empty() {
        times.crew_call = sheet.auto.crew_call.clone();
    }
    if times.shoot_call.trim().is_empty() {
        times.shoot_call = sheet.auto.shoot_call.clone();
    }
    // Sunrise and sunset fall back to the ones worked out from the location.
    if let Some(sun) = &sheet.sun {
        if times.sunrise.trim().is_empty() {
            times.sunrise = sun.sunrise.clone();
        }
        if times.sunset.trim().is_empty() {
            times.sunset = sun.sunset.clone();
        }
    }
    // Banners sit where they are on the stripboard, timed like the scene after them.
    let banners_at = |i: usize| -> Vec<serde_json::Value> {
        sheet
            .banners
            .iter()
            .zip(&sheet.banner_before)
            .enumerate()
            .filter(|(_, (_, at))| **at == i)
            .filter(|(_, (t, _))| {
                // A Lunch banner shows as the lunch row instead.
                !(t.trim().eq_ignore_ascii_case("lunch")
                    && plan.is_some_and(|p| p.lunch_before == Some(i)))
            })
            .map(|(k, (t, _))| {
                let time = plan
                    .and_then(|p| p.banner_times.get(k).cloned())
                    .unwrap_or_default();
                serde_json::json!({ "text": t, "time": time })
            })
            .collect()
    };
    let minutes = |m: Option<u32>| match m {
        Some(m) if m >= 60 && m % 60 == 0 => format!("{}h", m / 60),
        Some(m) if m >= 60 => format!("{}h {}m", m / 60, m % 60),
        Some(m) => format!("{m}m"),
        None => String::new(),
    };
    let scenes: Vec<_> = sheet
        .scenes
        .iter()
        .enumerate()
        .map(|(i, s)| {
            serde_json::json!({
                "banners": banners_at(i),
                "minutes": minutes(s.minutes),
                "start": plan.and_then(|p| p.starts.get(i)).cloned().unwrap_or_default(),
                "lunch": plan.filter(|p| p.lunch_before == Some(i)).and_then(|p| p.lunch.clone()),
                "number": s.shown_number(),
                "int_ext": s.int_ext.as_deref().unwrap_or(""),
                "set": s.set,
                "time": s.time.as_deref().unwrap_or(""),
                "pages": pages(s.eighths),
                "cast": s.cast.join(", "),
                "synopsis": s.synopsis,
                "color": strip_color(s.int_ext.as_deref(), s.time.as_deref()),
            })
        })
        .collect();
    let data = serde_json::json!({
        "production": sheet.production,
        "paper": paper,
        "day_number": sheet.day_number,
        "day_count": sheet.day_count,
        "day_label": format!(
            "{} {} of {}",
            if sheet.second_unit { "2nd unit day" } else { "Day" },
            sheet.day_number,
            sheet.day_count
        ),
        "date": sheet.date,
        "times": times,
        "pages": pages(sheet.eighths),
        "timed": plan.is_some(),
        "scenes": scenes,
        "banners_after": banners_at(sheet.scenes.len()),
        "locations": sheet.locations,
        "cast": sheet.cast.iter().map(|c| serde_json::json!({
            "number": c.number.map(|n| n.to_string()).unwrap_or_default(),
            "character": c.character,
            "actor": c.actor,
            "phone": c.phone,
            "scenes": c.scenes.join(", "),
            "pickup": c.pickup,
            "makeup": c.makeup,
            "on_set": c.on_set,
        })).collect::<Vec<_>>(),
        "crew": sheet.crew.iter().map(|c| serde_json::json!({
            "name": c.member.name,
            "role": c.member.role,
            "department": c.member.department,
            "phone": c.member.phone,
            "call": if c.call.is_empty() { times.crew_call.clone() } else { c.call.clone() },
        })).collect::<Vec<_>>(),
        "needs": sheet.needs,
        "info": sheet.info,
        "key_contacts": sheet.key_contacts,
    });
    render(include_str!("../templates/callsheet.typ"), &data)
}

/// The rows of a page a lined-script shot covers.
fn shot_rows(
    page: &prepro_core::paging::Page,
    shot: &prepro_core::paging::LinedShot,
) -> Vec<usize> {
    page.lines
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            l.as_ref().is_some_and(|l| {
                l.sid.as_ref() == Some(&shot.sid)
                    && shot.blocks.is_none_or(|(a, b)| (a..=b).contains(&l.block))
            })
        })
        .map(|(r, _)| r)
        .collect()
}

/// A script as printed pages: plain, with one actor's lines highlighted,
/// as sides (other scenes crossed out), or as a lined script. `note` goes at
/// the top of every page, such as "Sides · Day 3".
pub fn script_pages(
    p: &prepro_core::paging::PrintedScript,
    note: &str,
    paper: Paper,
) -> Result<Vec<u8>> {
    use prepro_core::paging::LINES_PER_PAGE;
    let current = p.revision.as_ref().map(|(id, _)| id.as_str());
    let kept = |sid: &Option<String>| match (&p.keep, sid) {
        (None, _) => true,
        (Some(k), Some(s)) => k.contains(s),
        (Some(_), None) => false,
    };
    // Rows spoken off camera: a cue marked O.S., V.O., or O.C., and the
    // lines under it.
    let mut off_now = false;
    let off_rows: Vec<Vec<usize>> = p
        .pages
        .iter()
        .map(|page| {
            let mut rows = Vec::new();
            for (row, l) in page.lines.iter().enumerate() {
                let Some(l) = l else { continue };
                match l.kind {
                    ElementKind::Character => {
                        let t = l.text.to_uppercase().replace(' ', "");
                        off_now = ["(O.S", "(V.O", "(O.C", "(OS)", "(VO)", "(OC)", "(OFF"]
                            .iter()
                            .any(|m| t.contains(m));
                    }
                    ElementKind::Parenthetical | ElementKind::Dialogue => {}
                    _ => off_now = false,
                }
                if off_now {
                    rows.push(row);
                }
            }
            rows
        })
        .collect();
    let pages: Vec<_> = p
        .pages
        .iter()
        .enumerate()
        .map(|(pi, page)| {
            let lines: Vec<_> = page
                .lines
                .iter()
                .enumerate()
                .filter_map(|(row, l)| l.as_ref().map(|l| (row, l)))
                .map(|(row, l)| {
                    let w = l.text.chars().count();
                    let x = match l.align.as_str() {
                        "right" => 60usize.saturating_sub(w),
                        "center" => 60usize.saturating_sub(w) / 2,
                        _ => l.indent,
                    };
                    serde_json::json!({
                        "row": row,
                        "t": l.text,
                        "x": x,
                        "w": w,
                        "num": l.scene_number.clone().unwrap_or_default(),
                        "star": current.is_some() && l.rev.as_deref() == current,
                        "hl": p.highlight.is_some() && l.speaker == p.highlight,
                        "gray": !kept(&l.sid),
                        "bold": false,
                    })
                })
                .collect();
            // Sides: runs of rows from scenes not shot today get a cross.
            let mut cross: Vec<(usize, usize)> = Vec::new();
            if p.keep.is_some() {
                let mut run: Option<(usize, usize)> = None;
                for (row, l) in page.lines.iter().enumerate().take(LINES_PER_PAGE) {
                    match l {
                        Some(l) if !kept(&l.sid) => {
                            run = Some(run.map_or((row, row), |(a, _)| (a, row)));
                        }
                        Some(_) => {
                            if let Some(r) = run.take() {
                                cross.push(r);
                            }
                        }
                        None => {}
                    }
                }
                cross.extend(run);
            }
            // Lined script: a line per shot down the rows it films, wavy
            // where the speaker is off camera, with a crossbar where it ends.
            let mut shots = Vec::new();
            for (k, shot) in p.shots.iter().enumerate() {
                let rows = shot_rows(page, shot);
                let (Some(&from), Some(&to)) = (rows.first(), rows.last()) else {
                    continue;
                };
                let starts = !p.pages[..pi].iter().any(|pg| !shot_rows(pg, shot).is_empty());
                let more = p.pages.get(pi + 1).is_some_and(|pg| !shot_rows(pg, shot).is_empty());
                // Runs of straight and wavy, from the first row to the last.
                let mut segs: Vec<(usize, usize, bool)> = Vec::new();
                let mut wavy = false;
                for (row, line) in page.lines.iter().enumerate().take(to + 1).skip(from) {
                    if let Some(l) = line {
                        wavy = rows.contains(&row) && (off_rows[pi].contains(&row) || l.speaker.as_ref().is_some_and(|sp| shot.off.contains(sp)));
                    }
                    match segs.last_mut() {
                        Some(s) if s.2 == wavy => s.1 = row,
                        _ => segs.push((row, row, wavy)),
                    }
                }
                // Shots of one scene sit side by side; the columns repeat after 12.
                let col = p.shots[..k].iter().filter(|s| s.sid == shot.sid).count();
                let (svg, w) = text_svg(&shot.number, 7.0, if starts { "#c2185b" } else { "#969696" });
                shots.push(serde_json::json!({
                    "shot": shot.number,
                    "svg": svg,
                    "w": w,
                    "x": 4.9 + (col % 12) as f64 * 0.22,
                    "from": from,
                    "to": to,
                    "segs": segs.iter().map(|(a, b, w)| serde_json::json!({ "from": a, "to": b, "wavy": w })).collect::<Vec<_>>(),
                    "label": starts,
                    "more": more,
                }));
            }
            let header = match &p.revision {
                Some((id, name))
                    if page
                        .lines
                        .iter()
                        .flatten()
                        .any(|l| l.rev.as_deref() == Some(id)) =>
                {
                    name.clone()
                }
                _ => String::new(),
            };
            serde_json::json!({
                "number": page.number,
                "header": header,
                "lines": lines,
                "cross": cross.iter().map(|(a, b)| [a, b]).collect::<Vec<_>>(),
                "shots": shots,
            })
        })
        .collect();
    let title = if note.is_empty() {
        p.title.clone()
    } else {
        format!("{} · {note}", p.title)
    };
    let data = serde_json::json!({ "title": title, "note": note, "paper": paper, "pages": pages });
    render(include_str!("../templates/script.typ"), &data)
}

/// The shot list: each scene that has shots, with its shots in order.
pub fn shot_list(production: &str, list: &[SceneShots], paper: Paper) -> Result<Vec<u8>> {
    let scenes: Vec<_> = list
        .iter()
        .filter(|s| !s.shots.is_empty())
        .map(|s| {
            serde_json::json!({
                "heading": s.scene.heading,
                "number": s.scene.shown_number(),
                "color": strip_color(s.scene.int_ext.as_deref(), s.scene.time.as_deref()),
                "shots": s.shots.iter().map(|x| {
                    let mut x = x.clone();
                    x.size = prepro_core::shots::short_size(&x.size);
                    x
                }).collect::<Vec<_>>(),
            })
        })
        .collect();
    let data = serde_json::json!({ "production": production, "paper": paper, "scenes": scenes });
    render(include_str!("../templates/shotlist.typ"), &data)
}

/// Storyboards: every shot with its frames in order, three across. A shot
/// without frames gets an empty panel to sketch in on paper.
pub fn storyboard(
    production: &str,
    list: &[SceneShots],
    frames: &[Frame],
    picture: impl Fn(&str) -> Option<Vec<u8>>,
    paper: Paper,
) -> Result<Vec<u8>> {
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut scenes = Vec::new();
    for s in list.iter().filter(|s| !s.shots.is_empty()) {
        let mut panels = Vec::new();
        for shot in &s.shots {
            let how = [&shot.size, &shot.angle, &shot.movement]
                .into_iter()
                .filter(|v| !v.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(" · ");
            let mine: Vec<&Frame> = frames.iter().filter(|f| f.shot == shot.id).collect();
            let count = mine.len();
            let mut added = false;
            for (i, f) in mine.into_iter().enumerate() {
                let Some(bytes) = picture(&f.blob) else {
                    continue;
                };
                let path = format!("/frames/{}", f.blob);
                if !files.iter().any(|(p, _)| *p == path) {
                    files.push((path.clone(), bytes));
                }
                added = true;
                panels.push(serde_json::json!({
                    "path": path,
                    "number": if count > 1 { format!("{} ({}/{count})", shot.number, i + 1) } else { shot.number.clone() },
                    "how": how,
                    "text": if f.caption.is_empty() { shot.description.clone() } else { f.caption.clone() },
                }));
            }
            if !added {
                panels.push(serde_json::json!({
                    "path": "",
                    "number": shot.number,
                    "how": how,
                    "text": shot.description,
                }));
            }
        }
        scenes.push(serde_json::json!({
            "heading": s.scene.heading,
            "number": s.scene.shown_number(),
            "color": strip_color(s.scene.int_ext.as_deref(), s.scene.time.as_deref()),
            "panels": panels,
        }));
    }
    let data = serde_json::json!({ "production": production, "paper": paper, "scenes": scenes });
    render_with(include_str!("../templates/storyboard.typ"), &data, files)
}

/// One overhead plan for the PDF: its scene, names, drawing, and key.
#[derive(Debug, Clone, Serialize)]
pub struct OverheadPage {
    pub scene_number: String,
    pub heading: String,
    pub int_ext: Option<String>,
    pub time: Option<String>,
    pub title: String,
    /// The shot it's for, such as "1A WS", or empty.
    pub shot: String,
    /// The drawing as SVG.
    pub picture: String,
    pub gear: Vec<prepro_core::OverheadGear>,
}

/// Overheads: one plan per page, with its numbered gear key.
pub fn overheads(production: &str, list: &[OverheadPage], paper: Paper) -> Result<Vec<u8>> {
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let pages: Vec<_> = list
        .iter()
        .enumerate()
        .map(|(i, o)| {
            let path = if o.picture.is_empty() {
                String::new()
            } else {
                let path = format!("/overheads/{i}.svg");
                files.push((path.clone(), o.picture.as_bytes().to_vec()));
                path
            };
            serde_json::json!({
                "number": o.scene_number,
                "heading": o.heading,
                "color": strip_color(o.int_ext.as_deref(), o.time.as_deref()),
                "title": o.title,
                "shot": o.shot,
                "path": path,
                "gear": o.gear,
            })
        })
        .collect();
    let data = serde_json::json!({ "production": production, "paper": paper, "pages": pages });
    render_with(include_str!("../templates/overheads.typ"), &data, files)
}

/// The equipment list, grouped by department.
pub fn equipment(
    production: &str,
    items: &[EquipmentItem],
    costs: bool,
    paper: Paper,
) -> Result<Vec<u8>> {
    let mut groups: Vec<(String, Vec<&EquipmentItem>)> = Vec::new();
    for i in items {
        let dept = if i.department.trim().is_empty() {
            "Other".to_owned()
        } else {
            i.department.clone()
        };
        match groups.iter_mut().find(|(d, _)| *d == dept) {
            Some((_, v)) => v.push(i),
            None => groups.push((dept, vec![i])),
        }
    }
    let row = |i: &EquipmentItem| {
        let rate = if i.rate.trim().is_empty() {
            String::new()
        } else if i.rate_per == "flat" {
            format!("{} flat", i.rate.trim())
        } else {
            format!("{} / {}", i.rate.trim(), i.rate_per)
        };
        serde_json::json!({
            "name": i.name, "quantity": i.quantity, "vendor": i.vendor, "pickup": i.pickup,
            "return_date": i.return_date, "cost": i.cost, "notes": i.notes, "rate": rate,
            "days": i.days.map(|d| d.to_string()).unwrap_or_default(),
            "total": i.total_cents.map(money).unwrap_or_default(),
        })
    };
    let total = |v: &[&EquipmentItem]| money(v.iter().filter_map(|i| i.total_cents).sum());
    let data = serde_json::json!({
        "production": production,
        "paper": paper,
        "costs": costs,
        "total": total(&items.iter().collect::<Vec<_>>()),
        "groups": groups.iter().map(|(d, v)| serde_json::json!({
            "department": d,
            "items": v.iter().map(|i| row(i)).collect::<Vec<_>>(),
            "total": total(v),
        })).collect::<Vec<_>>(),
    });
    render(include_str!("../templates/equipment.typ"), &data)
}

/// Cents as "1,234.56".
pub fn money(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let c = cents.abs();
    let whole = (c / 100).to_string();
    let mut grouped = String::new();
    for (i, ch) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    format!("{sign}{grouped}.{:02}", c % 100)
}

/// Day out of days, with days split into blocks that fit across a page.
pub fn day_out_of_days(production: &str, dood: &DayOutOfDays, paper: Paper) -> Result<Vec<u8>> {
    const PER_BLOCK: usize = 14;
    let days: Vec<_> = dood
        .days
        .iter()
        .map(|d| {
            serde_json::json!({
                "label": d.label,
                "date": short_date(&d.date),
            })
        })
        .collect();
    let blocks: Vec<_> = days
        .chunks(PER_BLOCK)
        .enumerate()
        .map(|(i, c)| serde_json::json!({ "start": i * PER_BLOCK, "days": c }))
        .collect();
    let rows: Vec<_> = dood
        .rows
        .iter()
        .map(|r| {
            serde_json::json!({
                "number": r.number.map(|n| n.to_string()).unwrap_or_default(),
                "character": r.character,
                "actor": r.actor,
                "cells": r.cells,
                "work": r.work,
                "hold": r.hold,
                "travel": r.travel,
                "total": r.total,
                "start": short_date(&r.start),
                "finish": short_date(&r.finish),
            })
        })
        .collect();
    let data = serde_json::json!({
        "production": production,
        "paper": paper,
        "blocks": blocks,
        "rows": rows,
    });
    render(include_str!("../templates/dood.typ"), &data)
}

/// "2027-01-04" as "Jan 4"; anything else as it is.
fn short_date(date: &str) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mut parts = date.split('-');
    match (
        parts.next(),
        parts.next().and_then(|m| m.parse::<usize>().ok()),
        parts.next().and_then(|d| d.parse::<u32>().ok()),
    ) {
        (Some(_), Some(m @ 1..=12), Some(d)) => format!("{} {d}", MONTHS[m - 1]),
        _ => date.to_owned(),
    }
}

/// Page length the way crews write it: "1 3/8", "4/8", "2".
pub fn pages(eighths: u32) -> String {
    match (eighths / 8, eighths % 8) {
        (0, r) => format!("{r}/8"),
        (w, 0) => w.to_string(),
        (w, r) => format!("{w} {r}/8"),
    }
}

const FONT_BOLD: &[u8] = include_bytes!("../fonts/AtkinsonHyperlegible-Bold.ttf");

static FONTS: LazyLock<(LazyHash<FontBook>, Vec<Font>)> = LazyLock::new(|| {
    let files: [&'static [u8]; 4] = [
        include_bytes!("../fonts/AtkinsonHyperlegible-Regular.ttf"),
        FONT_BOLD,
        include_bytes!("../fonts/CourierPrime-Regular.ttf"),
        include_bytes!("../fonts/CourierPrime-Bold.ttf"),
    ];
    let fonts: Vec<Font> = files
        .into_iter()
        .flat_map(|f| Font::iter(Bytes::new(f)))
        .collect();
    let book = FontBook::from_fonts(&fonts);
    (LazyHash::new(book), fonts)
});

static LIBRARY: LazyLock<LazyHash<Library>> = LazyLock::new(|| LazyHash::new(Library::default()));

/// A tiny Typst world: one template, one JSON data file, bundled fonts.
struct Sheet {
    main: Source,
    data_id: FileId,
    data: Bytes,
    /// Pictures the template may read, by path.
    files: Vec<(FileId, Bytes)>,
}

fn file_id(path: &str) -> FileId {
    RootedPath::new(
        VirtualRoot::Project,
        VirtualPath::new(path).expect("static path is valid"),
    )
    .intern()
}

impl World for Sheet {
    fn library(&self) -> &LazyHash<Library> {
        &LIBRARY
    }
    fn book(&self) -> &LazyHash<FontBook> {
        &FONTS.0
    }
    fn main(&self) -> FileId {
        self.main.id()
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() {
            Ok(self.main.clone())
        } else {
            Err(FileError::NotSource)
        }
    }
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.data_id {
            Ok(self.data.clone())
        } else if id == self.main.id() {
            Ok(Bytes::from_string(self.main.text().to_owned()))
        } else if let Some((_, b)) = self.files.iter().find(|(f, _)| *f == id) {
            Ok(b.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }
    fn font(&self, index: usize) -> Option<Font> {
        FONTS.1.get(index).cloned()
    }
    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        None
    }
}

thread_local! {
    static WATERMARK: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Runs `f` with every PDF it makes watermarked with `name` (a person's
/// name across each page, so a leaked copy can be traced). `None` or a
/// blank name means no watermark.
pub fn watermarked<T>(name: Option<&str>, f: impl FnOnce() -> T) -> T {
    let name = name
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(str::to_owned);
    let before = WATERMARK.with(|w| w.replace(name));
    let out = f();
    WATERMARK.with(|w| *w.borrow_mut() = before);
    out
}

/// Draws the watermark over every page, so filled boxes (like a call sheet's
/// yellow ones) never hide it; it's see-through so the words stay readable. It's a picture of the name made
/// of shapes, not text, so selecting text in a PDF editor picks the real
/// words and never the watermark.
fn watermark_preamble(width_pt: f64) -> String {
    format!(
        "#set page(foreground: place(center + horizon, rotate(-35deg, image(\"/watermark.svg\", width: {width_pt:.2}pt))))\n"
    )
}

/// Draws `text` as glyph outlines in an SVG, so PDF viewers can't select or
/// copy it. Returns the SVG and its width in points at `size_pt`.
fn text_svg(text: &str, size_pt: f64, fill: &str) -> (String, f64) {
    struct Path(String);
    impl ttf_parser::OutlineBuilder for Path {
        fn move_to(&mut self, x: f32, y: f32) {
            self.0.push_str(&format!("M{x} {} ", -y));
        }
        fn line_to(&mut self, x: f32, y: f32) {
            self.0.push_str(&format!("L{x} {} ", -y));
        }
        fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
            self.0.push_str(&format!("Q{x1} {} {x} {} ", -y1, -y));
        }
        fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
            self.0
                .push_str(&format!("C{x1} {} {x2} {} {x} {} ", -y1, -y2, -y));
        }
        fn close(&mut self) {
            self.0.push_str("Z ");
        }
    }
    let face = ttf_parser::Face::parse(FONT_BOLD, 0).expect("the bundled font parses");
    let em = f64::from(face.units_per_em());
    let (ascent, descent) = (f64::from(face.ascender()), f64::from(face.descender()));
    let mut x = 0.0f64;
    let mut paths = String::new();
    for c in text.chars() {
        let Some(g) = face.glyph_index(c).or_else(|| face.glyph_index('?')) else {
            continue;
        };
        let mut p = Path(String::new());
        if face.outline_glyph(g, &mut p).is_some() {
            paths.push_str(&format!(
                "<path transform=\"translate({x} 0)\" d=\"{}\"/>",
                p.0.trim_end()
            ));
        }
        x += f64::from(face.glyph_hor_advance(g).unwrap_or(0));
    }
    let width = x.max(1.0);
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 {} {width} {}\"><g fill=\"{fill}\">{paths}</g></svg>",
        -ascent,
        ascent - descent
    );
    (svg, width / em * size_pt)
}

fn render(template: &str, data: &serde_json::Value) -> Result<Vec<u8>> {
    render_with(template, data, Vec::new())
}

fn render_with(
    template: &str,
    data: &serde_json::Value,
    files: Vec<(String, Vec<u8>)>,
) -> Result<Vec<u8>> {
    let mark = WATERMARK.with(|w| w.borrow().clone());
    let mut files = files;
    let main = match mark {
        Some(m) => {
            // The fill carries its own see-through amount, since the mark sits on top.
            let (svg, width) = text_svg(&m, 44.0, "#8a8a8a\" fill-opacity=\"0.28");
            files.push(("/watermark.svg".into(), svg.into_bytes()));
            format!("{}{template}", watermark_preamble(width))
        }
        None => template.to_owned(),
    };
    let data = data.clone();
    let world = Sheet {
        main: Source::new(file_id("/main.typ"), main),
        data_id: file_id("/data.json"),
        data: Bytes::new(serde_json::to_vec(&data).expect("JSON values always serialize")),
        files: files
            .into_iter()
            .map(|(path, bytes)| (file_id(&path), Bytes::new(bytes)))
            .collect(),
    };
    let doc: PagedDocument = typst::compile(&world).output.map_err(diagnostics)?;
    typst_pdf::pdf(&doc, &typst_pdf::PdfOptions::default()).map_err(diagnostics)
}

fn diagnostics(d: impl IntoIterator<Item = SourceDiagnostic>) -> Error {
    Error::Typeset(
        d.into_iter()
            .map(|d| d.message.to_string())
            .collect::<Vec<_>>()
            .join("; "),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use prepro_core::{Element, SceneTag, Uuid, default_palette};

    fn tag(category: &str, name: &str, status: TagStatus) -> SceneTag {
        SceneTag {
            category: category.into(),
            name: name.into(),
            element: None,
            status,
            words: Vec::new(),
        }
    }

    fn cast_member(number: u32, character: &str, actor: &str) -> CastMember {
        CastMember {
            element: prepro_core::Element {
                id: prepro_core::Uuid::new_v4(),
                category: "cast".into(),
                name: character.into(),
                notes: String::new(),
                from_script: false,
                in_post: false,
            },
            number,
            number_fixed: false,
            actor: actor.into(),
            phone: "555-0102".into(),
            email: "ana@example.com".into(),
            scenes: vec!["1".into()],
            eighths: 11,
            minor: false,
        }
    }

    #[test]
    fn renders_contact_sheet() {
        let sheet = ContactSheet {
            production: "The Long Night".into(),
            info: prepro_core::ProductionInfo {
                company: "Lantern Films".into(),
                address: "12 Harbor St, Portland".into(),
                phone: "555-0199".into(),
                email: "office@example.com".into(),
                ..Default::default()
            },
            crew: vec![prepro_core::CrewMember {
                id: prepro_core::Uuid::new_v4(),
                name: "Sam Lee".into(),
                role: "Director".into(),
                department: "Direction".into(),
                phone: "555-0101".into(),
                email: "sam@example.com".into(),
            }],
            cast: vec![cast_member(1, "MARA", "Ana Ruiz")],
        };
        let pdf = contact_sheet(&sheet, Paper::UsLetter).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        out("contacts.pdf", &pdf);
        let empty = ContactSheet {
            production: "X".into(),
            info: Default::default(),
            crew: vec![],
            cast: vec![],
        };
        assert!(
            contact_sheet(&empty, Paper::A4)
                .unwrap()
                .starts_with(b"%PDF")
        );
    }

    fn scene() -> Scene {
        Scene {
            sid: "a".into(),
            number: "1".into(),
            heading: "INT. KITCHEN - NIGHT".into(),
            int_ext: Some("INT.".into()),
            set: "KITCHEN".into(),
            time: Some("NIGHT".into()),
            eighths: 11,
            tags: vec![
                tag("cast", "MARA", TagStatus::Accepted),
                tag("props", "OLD REVOLVER", TagStatus::Accepted),
                tag("wardrobe", "red coat", TagStatus::Accepted),
                tag("sound_music", "KNOCK", TagStatus::Accepted),
                tag("props", "CHIPPED TEAPOT", TagStatus::Suggested),
            ],
            speaking: vec!["HALE".into(), "MARA".into()],
            synopsis: "Mara hides the revolver.".into(),
            revised: Vec::new(),
        }
    }

    fn out(name: &str, pdf: &[u8]) {
        if let Ok(dir) = std::env::var("PREPRO_PDF_OUT") {
            std::fs::write(std::path::Path::new(&dir).join(name), pdf).unwrap();
        }
    }

    #[test]
    fn renders_schedule() {
        use prepro_core::{BoardDay, Uuid};
        let strip = SceneStrip {
            sid: "a".into(),
            script: Uuid::new_v4(),
            number: "1".into(),
            heading: "INT. KITCHEN - NIGHT".into(),
            int_ext: Some("INT.".into()),
            set: "KITCHEN".into(),
            time: Some("NIGHT".into()),
            eighths: 11,
            cast: vec!["MARA".into(), "HALE".into()],
            episode: None,
            cast_ids: vec![],
            synopsis: String::new(),
            minutes: None,
        };
        let board = Board {
            days: vec![BoardDay {
                id: Uuid::new_v4(),
                date: "2027-01-04".into(),
                notes: "Bring rain gear".into(),
                second_unit: false,
                number: 1,
                strips: vec![
                    BoardStrip::Scene {
                        scene: strip.clone(),
                    },
                    BoardStrip::Banner {
                        text: "Company move".into(),
                    },
                    BoardStrip::Missing { sid: "x".into() },
                ],
                eighths: 11,
            }],
            unscheduled: vec![SceneStrip {
                number: "2".into(),
                int_ext: Some("EXT.".into()),
                time: Some("DAY".into()),
                ..strip
            }],
        };
        let cast = [cast_member(1, "MARA", "Ana Ruiz")];
        let pdf = schedule("The Long Night", &board, &cast, Paper::UsLetter).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        out("schedule.pdf", &pdf);
        let empty = Board {
            days: vec![],
            unscheduled: vec![],
        };
        assert!(
            schedule("X", &empty, &[], Paper::A4)
                .unwrap()
                .starts_with(b"%PDF")
        );
        assert_eq!(strip_color(Some("EXT."), Some("NIGHT")), "#bfe8c4");
        assert_eq!(strip_color(Some("INT."), None), "#ffffff");
    }

    #[test]
    fn renders_call_sheet() {
        use prepro_core::{
            CallTimes, CastCall, CrewCall, CrewMember, DayNeeds, Location, SceneStrip, Uuid,
        };
        let strip = SceneStrip {
            sid: "a".into(),
            script: Uuid::new_v4(),
            number: "1".into(),
            heading: "INT. KITCHEN - NIGHT".into(),
            int_ext: Some("INT.".into()),
            set: "KITCHEN".into(),
            time: Some("NIGHT".into()),
            eighths: 11,
            cast: vec!["MARA".into(), "HALE".into()],
            episode: None,
            cast_ids: vec![],
            synopsis: String::new(),
            minutes: None,
        };
        let sheet = CallSheet {
            day: Uuid::new_v4(),
            day_number: 1,
            day_count: 3,
            second_unit: true,
            date: "2027-01-04".into(),
            production: "The Long Night".into(),
            times: CallTimes {
                crew_call: "7:00 AM".into(),
                shoot_call: "8:30 AM".into(),
                lunch: "1:00 PM".into(),
                wrap: "7:00 PM".into(),
                weather: "Rain, 48°F".into(),
                sunrise: "7:18 AM".into(),
                sunset: "4:52 PM".into(),
                notes: "Closed set for scene 1.".into(),
                ..Default::default()
            },
            scenes: vec![strip.clone(), strip],
            sun: None,
            plan: Some(prepro_core::DayPlan {
                starts: vec!["8:00 AM".into(), "1:30 PM".into()],
                lunch: Some("1:00 PM".into()),
                lunch_before: Some(1),
                end: "2:30 PM".into(),
                wrap: "3:00 PM".into(),
                banner_times: vec!["1:30 PM".into()],
            }),
            auto: Default::default(),
            banners: vec!["Company move".into()],
            banner_before: vec![1],
            eighths: 11,
            locations: vec![Location {
                set: "KITCHEN".into(),
                scenes: vec!["1".into()],
                address: "12 Elm St".into(),
                contact: "Pat".into(),
                phone: "555-0100".into(),
                parking: "Street, north side".into(),
                hospital: "St. Mary's, 3 mi".into(),
                notes: String::new(),
                permit: "City permit 2027-114".into(),
                directions: String::new(),
                map_link: String::new(),
                position: String::new(),
            }],
            cast: vec![CastCall {
                element: None,
                number: Some(1),
                character: "MARA".into(),
                actor: "Sam Lee".into(),
                phone: "555-0101".into(),
                scenes: vec!["1".into()],
                pickup: String::new(),
                makeup: "6:30 AM".into(),
                on_set: "8:00 AM".into(),
            }],
            crew: vec![CrewCall {
                member: CrewMember {
                    id: Uuid::new_v4(),
                    name: "Ana Ruiz".into(),
                    role: "Director of photography".into(),
                    department: "Camera".into(),
                    phone: "555-0102".into(),
                    email: String::new(),
                },
                call: String::new(),
            }],
            needs: vec![DayNeeds {
                category: "props".into(),
                label: "Props".into(),
                color: "#8e4ec6".into(),
                items: vec!["OLD REVOLVER".into(), "red coat".into()],
            }],
            info: prepro_core::ProductionInfo {
                company: "Lantern Films".into(),
                address: "12 Harbor St, Portland".into(),
                phone: "555-0199".into(),
                email: "office@example.com".into(),
                ..Default::default()
            },
            key_contacts: vec![prepro_core::KeyContact {
                role: "Director".into(),
                name: "Sam Lee".into(),
                phone: "555-0101".into(),
            }],
        };
        let pdf = call_sheet(&sheet, Paper::UsLetter).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        out("callsheet.pdf", &pdf);
        out(
            "callsheet-watermarked.pdf",
            &watermarked(Some("Ana Ruiz"), || {
                call_sheet(&sheet, Paper::UsLetter).unwrap()
            }),
        );
    }

    #[test]
    fn renders_script_pages() {
        use prepro_core::fountain::ElementKind;
        use prepro_core::paging::{LinedShot, PrintedScript, paginate};
        let lined = |sid: &str, n: &str, blocks, off: &[&str]| LinedShot {
            sid: sid.into(),
            number: n.into(),
            blocks,
            off: off.iter().map(|s| (*s).to_owned()).collect(),
        };
        use prepro_core::script::Block;
        let b = |kind, text: &str| Block {
            kind,
            text: text.into(),
            spans: vec![],
            sid: None,
            number: None,
            rev: None,
        };
        let mut blocks = Vec::new();
        for n in 1..=8 {
            blocks.push(Block {
                sid: Some(format!("s{n}")),
                number: Some(n.to_string()),
                ..b(ElementKind::SceneHeading, "INT. DINER - NIGHT")
            });
            blocks.push(Block {
                rev: (n == 2).then(|| "r1".into()),
                ..b(
                    ElementKind::Action,
                    &"Rain runs down the window of the empty diner. ".repeat(6),
                )
            });
            blocks.push(b(ElementKind::Character, "MARA"));
            blocks.push(b(ElementKind::Parenthetical, "(quietly)"));
            blocks.push(b(
                ElementKind::Dialogue,
                "We close at two. You can stay till then.",
            ));
            blocks.push(b(
                ElementKind::Character,
                if n == 1 { "HALE (O.S.)" } else { "HALE" },
            ));
            blocks.push(b(ElementKind::Dialogue, "Thanks."));
            blocks.push(b(ElementKind::Transition, "CUT TO:"));
        }
        let pages = paginate(&blocks, &[]);
        let mut p = PrintedScript {
            title: "The Long Night".into(),
            pages,
            revision: Some(("r1".into(), "Blue revision, 2027-01-04".into())),
            highlight: Some("MARA".into()),
            keep: None,
            shots: vec![
                lined("s1", "1A", None, &[]),
                lined("s1", "1B", Some((2, 4)), &["MARA"]),
                lined("s3", "3A", None, &[]),
            ],
        };
        let pdf = script_pages(&p, "", Paper::UsLetter).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        out("script.pdf", &pdf);
        p.keep = Some(vec!["s2".into()]);
        p.pages.retain(|pg| pg.scenes().contains(&"s2".to_owned()));
        p.highlight = None;
        p.shots.clear();
        out(
            "sides.pdf",
            &script_pages(&p, "Sides · Day 1", Paper::A4).unwrap(),
        );
    }

    #[test]
    fn renders_shot_list_and_equipment() {
        use prepro_core::{Shot, Uuid};
        let scene = SceneStrip {
            sid: "a".into(),
            script: Uuid::new_v4(),
            number: "1".into(),
            heading: "INT. KITCHEN - NIGHT".into(),
            int_ext: Some("INT.".into()),
            set: "KITCHEN".into(),
            time: Some("NIGHT".into()),
            eighths: 11,
            cast: vec![],
            episode: None,
            cast_ids: vec![],
            synopsis: String::new(),
            minutes: None,
        };
        let shot = |n: &str, d: &str| Shot {
            id: Uuid::new_v4(),
            sid: "a".into(),
            number: n.into(),
            size: "Wide".into(),
            angle: "Eye level".into(),
            movement: "Static".into(),
            lens: "24mm".into(),
            description: d.into(),
            notes: String::new(),
            done: n == "1A",
            vfx: n == "1B",
            plate: if n == "1B" {
                "Clean plate, no actors".into()
            } else {
                String::new()
            },
            covers: String::new(),
            off_camera: String::new(),
        };
        let list = [SceneShots {
            scene,
            shots: vec![shot("1A", "Mara at the sink"), shot("1B", "Her hands")],
        }];
        let pdf = shot_list("The Long Night", &list, Paper::UsLetter).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        out("shotlist.pdf", &pdf);
        assert!(shot_list("X", &[], Paper::A4).unwrap().starts_with(b"%PDF"));

        // Storyboard: 1A has two frames, 1B none (an empty panel).
        const PNG: &[u8] = &[
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1,
            8, 4, 0, 0, 0, 181, 28, 12, 2, 0, 0, 0, 11, 73, 68, 65, 84, 120, 218, 99, 100, 96, 0,
            0, 0, 6, 0, 2, 48, 129, 208, 47, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
        ];
        let frame = |caption: &str| Frame {
            id: Uuid::new_v4(),
            shot: list[0].shots[0].id,
            blob: "abc".into(),
            mime: "image/png".into(),
            drawn: true,
            caption: caption.into(),
            available: true,
            stage: String::new(),
        };
        let frames = [frame("Mara turns"), frame("")];
        let pdf = storyboard(
            "The Long Night",
            &list,
            &frames,
            |_| Some(PNG.to_vec()),
            Paper::UsLetter,
        )
        .unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        out("storyboard.pdf", &pdf);
        assert!(
            storyboard("X", &[], &[], |_| None, Paper::A4)
                .unwrap()
                .starts_with(b"%PDF")
        );

        let item = EquipmentItem {
            id: Uuid::new_v4(),
            department: "Camera".into(),
            name: "Tripod".into(),
            quantity: "2".into(),
            vendor: "Rental house".into(),
            pickup: "2027-01-02".into(),
            return_date: "2027-01-08".into(),
            cost: "$40".into(),
            notes: String::new(),
            element: None,
            rate: "$25".into(),
            rate_per: "day".into(),
            days: Some(7),
            total_cents: Some(35000),
        };
        let pdf = equipment(
            "The Long Night",
            &[
                item.clone(),
                EquipmentItem {
                    department: String::new(),
                    name: "Gaffer tape".into(),
                    ..item.clone()
                },
            ],
            false,
            Paper::UsLetter,
        )
        .unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        out("equipment.pdf", &pdf);
        let pdf = equipment("The Long Night", &[item], true, Paper::UsLetter).unwrap();
        out("equipment-costs.pdf", &pdf);
        assert_eq!(money(123456789), "1,234,567.89");
        assert_eq!(money(5), "0.05");
    }

    #[test]
    fn page_lengths() {
        assert_eq!(pages(1), "1/8");
        assert_eq!(pages(8), "1");
        assert_eq!(pages(11), "1 3/8");
    }

    #[test]
    fn renders_breakdown_sheets() {
        let scenes = [
            scene(),
            Scene {
                number: "2".into(),
                tags: vec![],
                ..scene()
            },
        ];
        let pdf = breakdown_sheets(
            "The Long Night",
            "Draft 1",
            &scenes,
            &default_palette(),
            false,
            Paper::UsLetter,
        )
        .unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        out("breakdown.pdf", &pdf);
        let with = breakdown_sheets(
            "The Long Night",
            "Draft 1",
            &scenes,
            &default_palette(),
            true,
            Paper::A4,
        )
        .unwrap();
        assert!(with.starts_with(b"%PDF"));
        let none = breakdown_sheets("X", "Y", &[], &default_palette(), false, Paper::A4).unwrap();
        assert!(none.starts_with(b"%PDF"));
    }

    #[test]
    fn renders_location_packets() {
        const PNG: &[u8] = &[
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1,
            8, 4, 0, 0, 0, 181, 28, 12, 2, 0, 0, 0, 11, 73, 68, 65, 84, 120, 218, 99, 100, 96, 0,
            0, 0, 6, 0, 2, 48, 129, 208, 47, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
        ];
        let location = prepro_core::Location {
            set: "BUS".into(),
            scenes: vec!["1".into(), "4".into()],
            address: "Depot, 4 Main St".into(),
            contact: "Lee".into(),
            phone: "555-0102".into(),
            parking: "Lot B".into(),
            hospital: "General, 2 mi".into(),
            notes: "Quiet after 10pm".into(),
            permit: "City permit 2027-114".into(),
            directions: "Gate on the east side".into(),
            map_link: "https://www.openstreetmap.org/".into(),
            position: String::new(),
        };
        let photo = prepro_core::RefImage {
            id: Uuid::new_v4(),
            target: "location:BUS".into(),
            blob: "a".repeat(64),
            mime: "image/png".into(),
            name: "bus.png".into(),
            caption: "Front of the depot".into(),
            added_by: "Jo".into(),
            at: String::new(),
            available: true,
        };
        let packets = vec![LocationPacket {
            location,
            days: vec![prepro_core::PacketDay {
                label: "Day 1".into(),
                date: "2027-01-04".into(),
            }],
            photos: vec![photo],
        }];
        let pdf = location_packets(
            "The Long Night",
            &packets,
            |_| Some(PNG.to_vec()),
            Paper::UsLetter,
        )
        .unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        out("packet.pdf", &pdf);
        assert!(
            location_packets("X", &[], |_| None, Paper::A4)
                .unwrap()
                .starts_with(b"%PDF")
        );
    }

    #[test]
    fn renders_exhibit_g() {
        let sheet = prepro_core::ExhibitG {
            day: Uuid::new_v4(),
            day_number: 2,
            day_count: 5,
            second_unit: false,
            date: "2027-01-05".into(),
            production: "Night Shift".into(),
            rows: vec![prepro_core::ActorTimes {
                number: Some(1),
                character: "MARA".into(),
                actor: "Ana Ruiz".into(),
                status: "SW".into(),
                called: "6:30 AM".into(),
                makeup_in: "6:30 AM".into(),
                meal1_out: "1:15 PM".into(),
                meal1_in: "1:45 PM".into(),
                penalties: Some(2),
                ..Default::default()
            }],
            penalties: 2,
        };
        let pdf = exhibit_g(&sheet, Paper::UsLetter).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        out("exhibit_g.pdf", &pdf);
    }

    #[test]
    fn renders_daily_report() {
        let scene = SceneStrip {
            sid: "a".into(),
            script: Uuid::new_v4(),
            number: "1".into(),
            heading: "INT. KITCHEN - NIGHT".into(),
            int_ext: Some("INT.".into()),
            set: "KITCHEN".into(),
            time: Some("NIGHT".into()),
            eighths: 11,
            cast: vec!["MARA".into()],
            episode: None,
            cast_ids: vec![],
            synopsis: String::new(),
            minutes: None,
        };
        let report = DailyReport {
            day: Uuid::new_v4(),
            day_number: 2,
            day_count: 5,
            second_unit: false,
            date: "2027-01-05".into(),
            production: "The Long Night".into(),
            planned: prepro_core::CallTimes {
                crew_call: "7:00 AM".into(),
                ..Default::default()
            },
            actual: prepro_core::ActualTimes {
                crew_call: "7:10 AM".into(),
                lunch_start: "1 PM".into(),
                lunch_end: "1:30 PM".into(),
                ..Default::default()
            },
            scenes: vec![prepro_core::ReportScene {
                scene,
                status: SceneStatus::Partial,
                shots_done: 3,
                shots_total: 5,
            }],
            eighths_scheduled: 11,
            eighths_done: 0,
            shots_done: 3,
            shots_total: 5,
            cast: vec![prepro_core::ReportCast {
                element: None,
                character: "MARA".into(),
                actor: "Ana Ruiz".into(),
                called: "6:30 AM".into(),
                arrived: "6:25 AM".into(),
                wrapped: String::new(),
            }],
            delays: "Rain, 40 minutes".into(),
            incidents: String::new(),
            notes: "Pick up 1 tomorrow".into(),
        };
        let pdf = daily_report(&report, Paper::A4).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        out("report.pdf", &pdf);
    }

    #[test]
    fn renders_day_out_of_days() {
        let days: Vec<_> = (0..20)
            .map(|i| prepro_core::DoodDay {
                id: Uuid::new_v4(),
                date: format!("2027-01-{:02}", i + 1),
                label: format!("Day {}", i + 1),
            })
            .collect();
        let mut cells = vec![String::new(); 20];
        cells[0] = "SW".into();
        cells[1] = "H".into();
        cells[19] = "WF".into();
        let dood = DayOutOfDays {
            days,
            rows: vec![prepro_core::DoodRow {
                element: None,
                number: Some(1),
                character: "MARA #panic()".into(),
                actor: "Ana Ruiz".into(),
                cells,
                work: 2,
                hold: 1,
                travel: 0,
                total: 3,
                start: "2027-01-01".into(),
                finish: "2027-01-20".into(),
            }],
        };
        let pdf = day_out_of_days("Night Bus", &dood, Paper::A4).unwrap();
        let marked = watermarked(Some("Ana Ruiz #panic()"), || {
            day_out_of_days("Night Bus", &dood, Paper::A4).unwrap()
        });
        assert!(marked.starts_with(b"%PDF") && marked != pdf);
        out("dood-watermarked.pdf", &marked);
        // The watermark ends with the call.
        assert_eq!(
            day_out_of_days("Night Bus", &dood, Paper::A4)
                .unwrap()
                .len(),
            pdf.len()
        );
        assert!(pdf.starts_with(b"%PDF"));
        out("dood.pdf", &pdf);
        assert_eq!(short_date("2027-01-04"), "Jan 4");
        assert_eq!(short_date(""), "");
        // An empty chart still prints.
        let empty = DayOutOfDays {
            days: vec![],
            rows: vec![],
        };
        assert!(
            day_out_of_days("X", &empty, Paper::UsLetter)
                .unwrap()
                .starts_with(b"%PDF")
        );
    }

    #[test]
    fn typed_text_is_never_markup() {
        // Text that looks like Typst code must print as plain text, not run.
        let mut s = scene();
        s.tags.push(tag(
            "props",
            "#set page(width: 1pt) *bold* $x$ #panic()",
            TagStatus::Accepted,
        ));
        let pdf = breakdown_sheets(
            "#panic()",
            "*x*",
            &[s],
            &default_palette(),
            false,
            Paper::A4,
        )
        .unwrap();
        assert!(pdf.starts_with(b"%PDF"));
    }

    #[test]
    fn renders_overheads() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 60"><rect x="10" y="10" width="30" height="20" fill="#ccc"/><text x="12" y="50" font-size="8">Key</text></svg>"##;
        let page = OverheadPage {
            scene_number: "1".into(),
            heading: "INT. KITCHEN - NIGHT".into(),
            int_ext: Some("INT.".into()),
            time: Some("NIGHT".into()),
            title: "Wide #panic()".into(),
            shot: "1A WS".into(),
            picture: svg.into(),
            gear: vec![prepro_core::OverheadGear {
                number: 1,
                label: "Key light".into(),
                department: "Lighting".into(),
                equipment: "Aputure 300d".into(),
            }],
        };
        let pdf = overheads("The Long Night", &[page], Paper::UsLetter).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        out("overheads.pdf", &pdf);
        assert!(overheads("X", &[], Paper::A4).unwrap().starts_with(b"%PDF"));
    }

    #[test]
    fn renders_department_list() {
        let props = default_palette()
            .into_iter()
            .find(|c| c.id == "props")
            .unwrap();
        let items = [DepartmentItem {
            element: Element {
                id: Uuid::new_v4(),
                category: "props".into(),
                name: "Old revolver".into(),
                notes: "Rubber, no firing pin".into(),
                from_script: false,
                in_post: false,
            },
            scenes: vec!["1".into(), "4".into()],
            eighths: 13,
        }];
        let pdf = department_list("The Long Night", &props, &items, Paper::UsLetter).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        out("department.pdf", &pdf);
        assert!(
            department_list("X", &props, &[], Paper::A4)
                .unwrap()
                .starts_with(b"%PDF")
        );
    }
}

#[cfg(test)]
mod storyboard_tests {
    use super::*;

    /// A plain grey picture of `w`×`h`.
    fn png(w: u32, h: u32) -> Vec<u8> {
        format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" fill="#888"/></svg>"##).into_bytes()
    }

    #[test]
    fn storyboard_outlines_hug_each_picture() {
        let shot = |n: &str| {
            serde_json::json!({
                "id": prepro_core::Uuid::new_v4(), "sid": "s1", "number": n, "size": "WS", "angle": "", "movement": "",
                "lens": "", "description": "A shot", "notes": "", "done": false
            })
        };
        let shots: Vec<prepro_core::Shot> = vec![
            serde_json::from_value(shot("1A")).unwrap(),
            serde_json::from_value(shot("1B")).unwrap(),
            serde_json::from_value(shot("1C")).unwrap(),
        ];
        let scene: prepro_core::SceneShots = serde_json::from_value(serde_json::json!({
            "scene": { "sid": "s1", "script": prepro_core::Uuid::new_v4(), "number": "1", "heading": "INT. ROOM - DAY",
                "int_ext": "INT", "set": "ROOM", "time": "DAY", "eighths": 8, "cast": [] },
            "shots": shots,
        })).unwrap();
        let frame = |shot: &prepro_core::Shot, blob: &str| -> prepro_core::Frame {
            serde_json::from_value(serde_json::json!({
                "id": prepro_core::Uuid::new_v4(), "shot": shot.id, "blob": blob, "mime": "image/png",
                "drawn": true, "caption": "", "available": true
            })).unwrap()
        };
        let frames = vec![
            frame(&scene.shots[0], "wide"),
            frame(&scene.shots[1], "scope"),
        ];
        let pdf = storyboard(
            "Test",
            &[scene],
            &frames,
            |b| {
                Some(if b == "wide" {
                    png(1280, 720)
                } else {
                    png(1280, 536)
                })
            },
            Paper::UsLetter,
        )
        .unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        if let Ok(dir) = std::env::var("PREPRO_PDF_OUT") {
            std::fs::write(format!("{dir}/storyboard.pdf"), &pdf).unwrap();
        }
    }
}
