//! Spreadsheet import: bring cast contacts, crew, locations and equipment in
//! from CSV or Excel files a production already has. The app guesses which
//! column is which from the headings; the person checks the guess before
//! anything is saved, and can change any column.

use std::io::Cursor;

use calamine::{Data, Reader, open_workbook_auto_from_rs};
use serde::{Deserialize, Serialize};

use crate::equipment::EquipmentPatch;
use crate::error::{Error, Result};
use crate::people::{CastPatch, CrewPatch, LocationPatch, set_key};
use crate::workspace::Workspace;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ListKind {
    Cast,
    Crew,
    Locations,
    Equipment,
}

/// A field the app can fill, and the headings that usually mean it.
struct FieldDef {
    key: &'static str,
    label: &'static str,
    words: &'static [&'static str],
}

const fn f(key: &'static str, label: &'static str, words: &'static [&'static str]) -> FieldDef {
    FieldDef { key, label, words }
}

fn fields(kind: ListKind) -> &'static [FieldDef] {
    const CAST: &[FieldDef] = &[
        f("character", "Character", &["character", "role", "part"]),
        f(
            "actor",
            "Actor",
            &["actor", "talent", "performer", "cast name", "name"],
        ),
        f("phone", "Phone", &["phone", "mobile", "cell", "tel"]),
        f("email", "Email", &["email", "e-mail", "mail"]),
    ];
    const CREW: &[FieldDef] = &[
        f("name", "Name", &["name", "crew member", "person"]),
        f("role", "Role", &["role", "position", "job", "title"]),
        f("department", "Department", &["department", "dept"]),
        f("phone", "Phone", &["phone", "mobile", "cell", "tel"]),
        f("email", "Email", &["email", "e-mail", "mail"]),
    ];
    const LOCATIONS: &[FieldDef] = &[
        f(
            "set",
            "Set",
            &[
                "set",
                "scene location",
                "script location",
                "location name",
                "location",
            ],
        ),
        f("address", "Address", &["address", "street"]),
        f("contact", "Contact", &["contact", "owner", "manager"]),
        f("phone", "Phone", &["phone", "mobile", "cell", "tel"]),
        f("parking", "Parking", &["parking"]),
        f("hospital", "Nearest hospital", &["hospital", "emergency"]),
        f("permit", "Permit", &["permit"]),
        f(
            "position",
            "Map position",
            &["position", "coordinates", "gps", "lat"],
        ),
        f("map_link", "Map link", &["map", "link", "url"]),
        f("notes", "Notes", &["notes", "comments"]),
    ];
    const EQUIPMENT: &[FieldDef] = &[
        f("department", "Department", &["department", "dept"]),
        f(
            "name",
            "Item",
            &["item", "equipment", "description", "gear", "name"],
        ),
        f("quantity", "Qty", &["qty", "quantity", "count", "units"]),
        f(
            "vendor",
            "Vendor",
            &["vendor", "rental house", "supplier", "source"],
        ),
        f("rate", "Rate", &["rate", "price", "cost"]),
        f("notes", "Notes", &["notes", "comments"]),
    ];
    match kind {
        ListKind::Cast => CAST,
        ListKind::Crew => CREW,
        ListKind::Locations => LOCATIONS,
        ListKind::Equipment => EQUIPMENT,
    }
}

/// A field the person can map a column to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportField {
    pub key: String,
    pub label: String,
    /// The column the app guessed, if any.
    pub column: Option<usize>,
}

/// What a file holds, for the person to check before importing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetPreview {
    /// Each sheet's name and its rows of text (a CSV file has one).
    pub sheets: Vec<SheetData>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetData {
    pub name: String,
    pub rows: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportReport {
    pub added: usize,
    pub updated: usize,
    /// Rows left out, such as ones with no name.
    pub skipped: usize,
}

/// Splits CSV text (or tab-separated, if it has more tabs than commas).
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let text = text.trim_start_matches('\u{feff}');
    let first = text.lines().next().unwrap_or("");
    let sep = if first.matches('\t').count() > first.matches(',').count() {
        '\t'
    } else if first.matches(';').count() > first.matches(',').count() {
        ';'
    } else {
        ','
    };
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            ('"', true) => quoted = false,
            ('"', false) if cell.is_empty() => quoted = true,
            (c, false) if c == sep => row.push(std::mem::take(&mut cell)),
            ('\r', false) => {}
            ('\n', false) => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            (c, _) => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows.retain(|r| r.iter().any(|c| !c.trim().is_empty()));
    rows
}

/// One sheet ready to check: its heading row, guessed columns and data rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportSheet {
    pub name: String,
    pub headers: Vec<String>,
    pub fields: Vec<ImportField>,
    pub rows: Vec<Vec<String>>,
}

/// Reads a file and guesses its columns for a list, sheet by sheet.
pub fn prepare_import(bytes: &[u8], file_name: &str, kind: ListKind) -> Result<Vec<ImportSheet>> {
    Ok(read_sheets(bytes, file_name)?
        .sheets
        .into_iter()
        .map(|s| {
            let h = header_row(kind, &s.rows);
            let headers = s.rows[h].clone();
            ImportSheet {
                name: s.name,
                fields: guess_fields(kind, &headers),
                headers,
                rows: s.rows[h + 1..].to_vec(),
            }
        })
        .collect())
}

/// Reads a CSV, Excel (.xlsx, .xls) or OpenDocument (.ods) file's sheets.
pub fn read_sheets(bytes: &[u8], file_name: &str) -> Result<SheetPreview> {
    let lower = file_name.to_lowercase();
    if lower.ends_with(".csv") || lower.ends_with(".tsv") || lower.ends_with(".txt") {
        let text = String::from_utf8_lossy(bytes);
        let name = file_name
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(file_name)
            .to_owned();
        return Ok(SheetPreview {
            sheets: vec![SheetData {
                name,
                rows: parse_csv(&text),
            }],
        });
    }
    let mut book = open_workbook_auto_from_rs(Cursor::new(bytes.to_vec()))
        .map_err(|e| Error::Invalid(format!("couldn't read that spreadsheet: {e}")))?;
    let mut sheets = Vec::new();
    for name in book.sheet_names() {
        let Ok(range) = book.worksheet_range(&name) else {
            continue;
        };
        let rows: Vec<Vec<String>> = range
            .rows()
            .map(|r| {
                r.iter()
                    .map(|c| match c {
                        Data::Empty => String::new(),
                        Data::Float(x) if x.fract() == 0.0 => format!("{x:.0}"),
                        other => other.to_string(),
                    })
                    .collect::<Vec<_>>()
            })
            .filter(|r| r.iter().any(|c| !c.trim().is_empty()))
            .collect();
        if !rows.is_empty() {
            sheets.push(SheetData { name, rows });
        }
    }
    if sheets.is_empty() {
        return Err(Error::Invalid("that spreadsheet is empty".into()));
    }
    Ok(SheetPreview { sheets })
}

fn norm(s: &str) -> String {
    s.trim().to_lowercase().replace(['_', '.', ':'], " ")
}

/// The row that holds the headings: the first of the top ten that matches
/// the most field names.
pub fn header_row(kind: ListKind, rows: &[Vec<String>]) -> usize {
    let score = |r: &Vec<String>| {
        r.iter()
            .filter(|c| {
                fields(kind)
                    .iter()
                    .any(|f| f.words.iter().any(|w| norm(c).contains(w)))
            })
            .count()
    };
    (0..rows.len().min(10))
        .max_by_key(|&i| (score(&rows[i]), std::cmp::Reverse(i)))
        .unwrap_or(0)
}

/// Guesses which column holds each field from the headings.
pub fn guess_fields(kind: ListKind, headers: &[String]) -> Vec<ImportField> {
    let mut taken = vec![false; headers.len()];
    let mut out = Vec::new();
    for f in fields(kind) {
        // Prefer exact matches, then a heading that contains the word.
        let mut column = None;
        'words: for exact in [true, false] {
            for w in f.words {
                if let Some(i) = headers.iter().enumerate().position(|(i, h)| {
                    !taken[i]
                        && if exact {
                            norm(h) == *w
                        } else {
                            norm(h).contains(w)
                        }
                }) {
                    column = Some(i);
                    break 'words;
                }
            }
        }
        if let Some(i) = column {
            taken[i] = true;
        }
        out.push(ImportField {
            key: f.key.into(),
            label: f.label.into(),
            column,
        });
    }
    out
}

impl Workspace {
    /// Saves rows into a list. `fields` say which column holds what; rows
    /// already in the list (same name) are updated, new ones added.
    pub fn import_rows(
        &mut self,
        kind: ListKind,
        fields: &[ImportField],
        rows: &[Vec<String>],
    ) -> Result<ImportReport> {
        let get = |row: &Vec<String>, key: &str| -> Option<String> {
            let col = fields.iter().find(|f| f.key == key)?.column?;
            row.get(col)
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
        };
        let mut report = ImportReport::default();
        match kind {
            ListKind::Cast => {
                for row in rows {
                    let Some(character) = get(row, "character") else {
                        report.skipped += 1;
                        continue;
                    };
                    let existed = self
                        .cast_list()?
                        .iter()
                        .any(|c| c.element.name.eq_ignore_ascii_case(&character));
                    let el = self.resolve_element("cast", &character.to_uppercase())?;
                    self.update_cast(
                        el.id,
                        &CastPatch {
                            actor: get(row, "actor"),
                            phone: get(row, "phone"),
                            email: get(row, "email"),
                            ..Default::default()
                        },
                    )?;
                    if existed {
                        report.updated += 1
                    } else {
                        report.added += 1
                    }
                }
            }
            ListKind::Crew => {
                for row in rows {
                    let Some(name) = get(row, "name") else {
                        report.skipped += 1;
                        continue;
                    };
                    let patch = CrewPatch {
                        name: Some(name.clone()),
                        role: get(row, "role"),
                        department: get(row, "department"),
                        phone: get(row, "phone"),
                        email: get(row, "email"),
                    };
                    match self
                        .crew()
                        .into_iter()
                        .find(|c| c.name.eq_ignore_ascii_case(&name))
                    {
                        Some(c) => {
                            self.update_crew(c.id, &patch)?;
                            report.updated += 1;
                        }
                        None => {
                            self.add_crew(&patch)?;
                            report.added += 1;
                        }
                    }
                }
            }
            ListKind::Locations => {
                for row in rows {
                    let Some(set) = get(row, "set") else {
                        report.skipped += 1;
                        continue;
                    };
                    let existed = self
                        .locations()
                        .iter()
                        .any(|l| set_key(&l.set) == set_key(&set));
                    self.update_location(
                        &set.to_uppercase(),
                        &LocationPatch {
                            address: get(row, "address"),
                            contact: get(row, "contact"),
                            phone: get(row, "phone"),
                            parking: get(row, "parking"),
                            hospital: get(row, "hospital"),
                            notes: get(row, "notes"),
                            permit: get(row, "permit"),
                            directions: None,
                            map_link: get(row, "map_link"),
                            position: get(row, "position"),
                        },
                    )?;
                    if existed {
                        report.updated += 1
                    } else {
                        report.added += 1
                    }
                }
            }
            ListKind::Equipment => {
                for row in rows {
                    let Some(name) = get(row, "name") else {
                        report.skipped += 1;
                        continue;
                    };
                    let department = get(row, "department").unwrap_or_default();
                    let patch = EquipmentPatch {
                        department: Some(department.clone()),
                        name: Some(name.clone()),
                        quantity: get(row, "quantity"),
                        vendor: get(row, "vendor"),
                        rate: get(row, "rate"),
                        notes: get(row, "notes"),
                        ..Default::default()
                    };
                    match self.equipment().into_iter().find(|e| {
                        e.name.eq_ignore_ascii_case(&name)
                            && e.department.eq_ignore_ascii_case(&department)
                    }) {
                        Some(e) => {
                            self.update_equipment(e.id, &patch)?;
                            report.updated += 1;
                        }
                        None => {
                            self.add_equipment(&patch)?;
                            report.added += 1;
                        }
                    }
                }
            }
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_parsing_handles_quotes_and_separators() {
        let rows = parse_csv(
            "\u{feff}Name,Role\r\n\"Rivera, Sam\",\"1st \"\"AD\"\"\"\r\n\r\nPriya,Gaffer",
        );
        assert_eq!(
            rows,
            vec![
                vec!["Name", "Role"],
                vec!["Rivera, Sam", "1st \"AD\""],
                vec!["Priya", "Gaffer"]
            ]
        );
        assert_eq!(parse_csv("a;b\n1;2")[1], vec!["1", "2"]);
        assert_eq!(parse_csv("a\tb\n1\t2")[1], vec!["1", "2"]);
    }

    #[test]
    fn guesses_columns_from_headings() {
        let rows = vec![
            vec!["Crew list".to_owned()],
            ["Dept", "Position", "Full name", "Cell", "E-mail"]
                .map(String::from)
                .to_vec(),
        ];
        let h = header_row(ListKind::Crew, &rows);
        assert_eq!(h, 1);
        let g = guess_fields(ListKind::Crew, &rows[h]);
        let col = |k: &str| g.iter().find(|f| f.key == k).unwrap().column;
        assert_eq!(
            (
                col("name"),
                col("role"),
                col("department"),
                col("phone"),
                col("email")
            ),
            (Some(2), Some(1), Some(0), Some(3), Some(4))
        );
    }

    #[test]
    fn imports_crew_cast_locations_and_equipment() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "X").unwrap();
        ws.import_script("INT. KITCHEN - NIGHT\n\nMARA\nHi.\n", "s")
            .unwrap();
        let r = |cells: &[&str]| cells.iter().map(|s| s.to_string()).collect::<Vec<_>>();

        let crew =
            parse_csv("Name,Role,Phone\nSam Rivera,1st assistant director,555-0100\n,Gaffer,\n");
        let fields = guess_fields(ListKind::Crew, &crew[0]);
        let rep = ws.import_rows(ListKind::Crew, &fields, &crew[1..]).unwrap();
        assert_eq!(
            rep,
            ImportReport {
                added: 1,
                updated: 0,
                skipped: 1
            }
        );
        let rep = ws
            .import_rows(
                ListKind::Crew,
                &fields,
                &[r(&["sam rivera", "Producer", "555-0199"])],
            )
            .unwrap();
        assert_eq!(rep.updated, 1);
        assert_eq!(ws.crew()[0].phone, "555-0199");

        let cast = [r(&["Character", "Actor"]), r(&["Mara", "Jo Lee"])];
        let rep = ws
            .import_rows(
                ListKind::Cast,
                &guess_fields(ListKind::Cast, &cast[0]),
                &cast[1..],
            )
            .unwrap();
        assert_eq!(rep.added + rep.updated, 1);
        assert_eq!(ws.cast_list().unwrap()[0].actor, "Jo Lee");

        let locs = [r(&["Location", "Address"]), r(&["Kitchen", "12 Elm St"])];
        ws.import_rows(
            ListKind::Locations,
            &guess_fields(ListKind::Locations, &locs[0]),
            &locs[1..],
        )
        .unwrap();
        assert_eq!(ws.locations()[0].address, "12 Elm St");

        let gear = [r(&["Dept", "Item", "Qty"]), r(&["Camera", "Tripod", "2"])];
        let rep = ws
            .import_rows(
                ListKind::Equipment,
                &guess_fields(ListKind::Equipment, &gear[0]),
                &gear[1..],
            )
            .unwrap();
        assert_eq!(rep.added, 1);
        assert_eq!(ws.equipment()[0].quantity, "2");
    }
}
