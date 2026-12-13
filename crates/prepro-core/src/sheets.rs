//! Spreadsheet export: the paperwork as plain tables, for CSV files or one
//! Excel workbook. Other scheduling and budgeting tools almost all read
//! spreadsheets, so this is the widest way out of the app.

use std::collections::BTreeMap;

use rust_xlsxwriter::{Format, Workbook};
use serde::{Deserialize, Serialize};

use crate::board::BoardStrip;
use crate::error::{Error, Result};
use crate::script::TagStatus;
use crate::workspace::Workspace;

/// One sheet: a name, column headings and rows of text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Table {
    /// Stable key, such as "schedule".
    pub key: String,
    /// Shown as the sheet's name, such as "Schedule".
    pub name: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

fn pages(eighths: u32) -> String {
    let (w, r) = (eighths / 8, eighths % 8);
    match (w, r) {
        (0, r) => format!("{r}/8"),
        (w, 0) => w.to_string(),
        (w, r) => format!("{w} {r}/8"),
    }
}

fn table(key: &str, name: &str, headers: &[&str], rows: Vec<Vec<String>>) -> Table {
    Table {
        key: key.into(),
        name: name.into(),
        headers: headers.iter().map(|h| (*h).to_owned()).collect(),
        rows,
    }
}

impl Workspace {
    /// Every list in the production as tables, in a sensible reading order.
    pub fn export_tables(&self) -> Result<Vec<Table>> {
        let board = self.board();
        let mut out = Vec::new();

        // Schedule, one line per scene (a "one-liner").
        let mut rows = Vec::new();
        for d in &board.days {
            for s in &d.strips {
                match s {
                    BoardStrip::Scene { scene } => rows.push(vec![
                        d.label(),
                        d.date.clone(),
                        scene.shown_number(),
                        scene.int_ext.clone().unwrap_or_default(),
                        scene.set.clone(),
                        scene.time.clone().unwrap_or_default(),
                        pages(scene.eighths),
                        scene.cast.join(", "),
                    ]),
                    BoardStrip::Banner { text } => rows.push(vec![
                        d.label(),
                        d.date.clone(),
                        String::new(),
                        String::new(),
                        text.clone(),
                        String::new(),
                        String::new(),
                        String::new(),
                    ]),
                    BoardStrip::Missing { .. } => {}
                }
            }
        }
        for s in &board.unscheduled {
            rows.push(vec![
                "Not scheduled".into(),
                String::new(),
                s.shown_number(),
                s.int_ext.clone().unwrap_or_default(),
                s.set.clone(),
                s.time.clone().unwrap_or_default(),
                pages(s.eighths),
                s.cast.join(", "),
            ]);
        }
        out.push(table(
            "schedule",
            "Schedule",
            &[
                "Day",
                "Date",
                "Scene",
                "Int/Ext",
                "Set",
                "Day/Night",
                "Pages",
                "Cast",
            ],
            rows,
        ));

        // Breakdown: one row per scene, one column per category, accepted tags only.
        let palette = self.project().palette().to_vec();
        let mut headers = vec!["Scene", "Int/Ext", "Set", "Day/Night", "Pages"]
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>();
        headers.extend(palette.iter().map(|c| c.label.clone()));
        // Items go by their catalog name ("Revolver"), not the script's words ("REVOLVER").
        let element_names: std::collections::HashMap<String, String> = self
            .elements()
            .into_iter()
            .map(|e| (e.id.to_string(), e.name))
            .collect();
        let mut rows = Vec::new();
        let episodes: BTreeMap<_, _> = board
            .unscheduled
            .iter()
            .map(|s| (s.sid.clone(), s.shown_number()))
            .chain(board.days.iter().flat_map(|d| {
                d.strips.iter().filter_map(|s| match s {
                    BoardStrip::Scene { scene } => Some((scene.sid.clone(), scene.shown_number())),
                    _ => None,
                })
            }))
            .collect();
        for id in self.script_ids() {
            for s in self.scenes(id)? {
                let mut row = vec![
                    episodes.get(&s.sid).cloned().unwrap_or(s.number.clone()),
                    s.int_ext.clone().unwrap_or_default(),
                    s.set.clone(),
                    s.time.clone().unwrap_or_default(),
                    pages(s.eighths),
                ];
                for c in &palette {
                    let mut names: Vec<String> = s
                        .tags
                        .iter()
                        .filter(|t| t.status == TagStatus::Accepted && t.category == c.id)
                        .map(|t| {
                            t.element
                                .as_ref()
                                .and_then(|e| element_names.get(e))
                                .cloned()
                                .unwrap_or_else(|| crate::catalog::tidy_name(&c.id, &t.name))
                        })
                        .collect();
                    let mut seen = std::collections::HashSet::new();
                    names.retain(|n| seen.insert(n.to_lowercase()));
                    row.push(names.join(", "));
                }
                rows.push(row);
            }
        }
        out.push(Table {
            key: "breakdown".into(),
            name: "Breakdown".into(),
            headers,
            rows,
        });

        let cast = self.cast_list()?;
        out.push(table(
            "cast",
            "Cast",
            &[
                "#",
                "Character",
                "Actor",
                "Phone",
                "Email",
                "Scenes",
                "Under 18",
            ],
            cast.iter()
                .map(|c| {
                    vec![
                        c.number.to_string(),
                        c.element.name.clone(),
                        c.actor.clone(),
                        c.phone.clone(),
                        c.email.clone(),
                        c.scenes.join(", "),
                        if c.minor { "Yes".into() } else { String::new() },
                    ]
                })
                .collect(),
        ));
        out.push(table(
            "crew",
            "Crew",
            &["Name", "Role", "Department", "Phone", "Email"],
            self.crew()
                .iter()
                .map(|c| {
                    vec![
                        c.name.clone(),
                        c.role.clone(),
                        c.department.clone(),
                        c.phone.clone(),
                        c.email.clone(),
                    ]
                })
                .collect(),
        ));
        out.push(table(
            "locations",
            "Locations",
            &[
                "Set",
                "Address",
                "Contact",
                "Phone",
                "Parking",
                "Nearest hospital",
                "Permit",
                "Directions",
                "Map link",
                "Map position",
                "Notes",
                "Scenes",
            ],
            self.locations()
                .iter()
                .map(|l| {
                    vec![
                        l.set.clone(),
                        l.address.clone(),
                        l.contact.clone(),
                        l.phone.clone(),
                        l.parking.clone(),
                        l.hospital.clone(),
                        l.permit.clone(),
                        l.directions.clone(),
                        l.map_link.clone(),
                        l.position.clone(),
                        l.notes.clone(),
                        l.scenes.join(", "),
                    ]
                })
                .collect(),
        ));
        out.push(table(
            "equipment",
            "Equipment",
            &[
                "Department",
                "Item",
                "Qty",
                "Vendor",
                "Pickup",
                "Return",
                "Rate",
                "Per",
                "Days",
                "Notes",
            ],
            self.equipment()
                .iter()
                .map(|e| {
                    vec![
                        e.department.clone(),
                        e.name.clone(),
                        e.quantity.clone(),
                        e.vendor.clone(),
                        e.pickup.clone(),
                        e.return_date.clone(),
                        e.rate.clone(),
                        e.rate_per.clone(),
                        e.days.map(|d| d.to_string()).unwrap_or_default(),
                        e.notes.clone(),
                    ]
                })
                .collect(),
        ));
        let mut rows = Vec::new();
        for s in self.shot_list() {
            for x in &s.shots {
                rows.push(vec![
                    s.scene.shown_number(),
                    x.number.clone(),
                    x.size.clone(),
                    x.angle.clone(),
                    x.movement.clone(),
                    x.lens.clone(),
                    x.description.clone(),
                    x.notes.clone(),
                    if x.done { "Yes".into() } else { String::new() },
                ]);
            }
        }
        out.push(table(
            "shots",
            "Shot list",
            &[
                "Scene",
                "Shot",
                "Size",
                "Angle",
                "Movement",
                "Lens",
                "Description",
                "Notes",
                "Done",
            ],
            rows,
        ));
        Ok(out)
    }
}

/// One table as CSV (comma-separated, quoted where needed, CRLF line ends as
/// spreadsheet apps expect), with a byte-order mark so Excel reads UTF-8.
pub fn to_csv(t: &Table) -> String {
    fn cell(s: &str) -> String {
        // A leading =, +, - or @ would run as a formula in a spreadsheet.
        let s = if s.starts_with(['=', '+', '-', '@']) {
            format!("'{s}")
        } else {
            s.to_owned()
        };
        if s.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s
        }
    }
    let mut out = String::from("\u{feff}");
    for row in std::iter::once(&t.headers).chain(t.rows.iter()) {
        out.push_str(&row.iter().map(|c| cell(c)).collect::<Vec<_>>().join(","));
        out.push_str("\r\n");
    }
    out
}

/// Every table as one Excel workbook, a sheet each.
pub fn to_xlsx(tables: &[Table]) -> Result<Vec<u8>> {
    let fail = |e: rust_xlsxwriter::XlsxError| {
        Error::Invalid(format!("couldn't build the spreadsheet: {e}"))
    };
    let mut book = Workbook::new();
    let bold = Format::new().set_bold();
    for t in tables {
        let sheet = book.add_worksheet();
        sheet.set_name(&t.name).map_err(fail)?;
        for (c, h) in t.headers.iter().enumerate() {
            sheet
                .write_string_with_format(0, c as u16, h, &bold)
                .map_err(fail)?;
        }
        for (r, row) in t.rows.iter().enumerate() {
            for (c, v) in row.iter().enumerate() {
                if !v.is_empty() {
                    sheet
                        .write_string(r as u32 + 1, c as u16, v)
                        .map_err(fail)?;
                }
            }
        }
        sheet.set_freeze_panes(1, 0).map_err(fail)?;
        sheet.autofit();
    }
    book.save_to_buffer().map_err(fail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_quotes_and_defuses_formulas() {
        let t = table(
            "x",
            "X",
            &["A", "B"],
            vec![
                vec!["a, b".into(), "=SUM(1)".into()],
                vec!["say \"hi\"".into(), String::new()],
            ],
        );
        let csv = to_csv(&t);
        assert_eq!(
            csv,
            "\u{feff}A,B\r\n\"a, b\",'=SUM(1)\r\n\"say \"\"hi\"\"\",\r\n"
        );
    }

    #[test]
    fn exports_every_list_as_tables_and_a_workbook() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "X").unwrap();
        ws.import_script(
            "INT. KITCHEN - NIGHT\n\nMARA\nHi.\n\nEXT. ROAD - DAY\n\nSun.\n",
            "s",
        )
        .unwrap();
        ws.add_shoot_day("2027-03-01").unwrap();
        let b = ws.board();
        ws.move_strip(&b.unscheduled[0].sid, Some(b.days[0].id), 0)
            .unwrap();
        let tables = ws.export_tables().unwrap();
        let keys: Vec<&str> = tables.iter().map(|t| t.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "schedule",
                "breakdown",
                "cast",
                "crew",
                "locations",
                "equipment",
                "shots"
            ]
        );
        let sched = &tables[0];
        assert_eq!(sched.rows[0][0], "Day 1");
        assert_eq!(sched.rows[0][4], "KITCHEN");
        assert_eq!(sched.rows[1][0], "Not scheduled");
        assert_eq!(tables[1].rows.len(), 2);
        let xlsx = to_xlsx(&tables).unwrap();
        assert!(xlsx.starts_with(b"PK"), "an xlsx file is a zip");
    }
}
