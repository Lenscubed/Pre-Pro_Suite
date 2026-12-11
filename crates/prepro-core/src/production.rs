//! Production details that go at the top of printed paperwork: the company,
//! the production office, the key contacts, and a one-line synopsis per
//! scene for breakdown sheets and strips.
//!
//! All of it is typed by people. Synopses are never written for them: the
//! app only labels and formats what people wrote. Everything lives in the
//! catalog document next to cast and crew, so it needs breakdown access.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use yrs::{Any, Doc, Map, Out, ReadTxn, Transact};

use crate::error::{Error, Result};
use crate::people::{CastMember, CrewMember, get, read, write};
use crate::workspace::Workspace;

const PRODUCTION: &str = "production";
const INFO: &str = "info";
const SYNOPSES: &str = "synopses";
/// Estimated shooting minutes per scene, by scene id.
const ESTIMATES: &str = "estimates";

/// The longest synopsis kept: a breakdown synopsis is one short line.
pub const SYNOPSIS_MAX: usize = 160;

/// Who's making the film and how to reach the production office.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductionInfo {
    /// Production company, or the school or collective making the film.
    pub company: String,
    /// The production office, where paperwork and questions go.
    pub address: String,
    pub phone: String,
    pub email: String,
    /// The production's own icon on Home and the start screen: a name from
    /// the app's icon set ("clapperboard"), and a color ("#e5484d").
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub color: String,
    /// A banner picture across the top of Home: a blob hash, or empty.
    #[serde(default)]
    pub banner: String,
    /// A photo used as the production's icon instead of the preset one: a
    /// blob hash, or empty.
    #[serde(default)]
    pub photo: String,
    /// A picture behind Home and every page, dimmed and blurred by the app:
    /// a blob hash, or empty.
    #[serde(default)]
    pub wallpaper: String,
    /// Where the shoot happens, as a time zone name ("America/Los_Angeles"),
    /// for sunrise and sunset. Filled from the computer when empty.
    #[serde(default)]
    pub time_zone: String,
    /// How this production boards its shots: "pictures", "drawings", or
    /// "blocking" (3D), or empty until someone picks. New shots lead with it.
    #[serde(default)]
    pub board_style: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProductionInfoPatch {
    pub company: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    /// Only clearing (an empty string) goes through a patch; pictures are
    /// set with `set_production_banner`.
    #[serde(default)]
    pub banner: Option<String>,
    /// Only clearing, like `banner`; photos are set with `set_production_photo`.
    #[serde(default)]
    pub photo: Option<String>,
    /// Only clearing; wallpapers are set with `set_production_wallpaper`.
    #[serde(default)]
    pub wallpaper: Option<String>,
    #[serde(default)]
    pub time_zone: Option<String>,
    #[serde(default)]
    pub board_style: Option<String>,
}

/// Someone everyone may need to reach on a shoot day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyContact {
    pub role: String,
    pub name: String,
    pub phone: String,
}

/// Roles that go in the "key contacts" box, in the order they're listed.
const KEY_ROLES: [&str; 5] = [
    "Producer",
    "Director",
    "Production manager",
    "1st assistant director",
    "Location manager",
];

/// The first crew member in each key role, in the usual order.
pub fn key_contacts(crew: &[CrewMember]) -> Vec<KeyContact> {
    KEY_ROLES
        .iter()
        .filter_map(|role| {
            crew.iter()
                .find(|m| m.role.trim().eq_ignore_ascii_case(role) && !m.name.is_empty())
                .map(|m| KeyContact {
                    role: m.role.clone(),
                    name: m.name.clone(),
                    phone: m.phone.clone(),
                })
        })
        .collect()
}

/// Everyone's contact details on one sheet, for handing out before a shoot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContactSheet {
    pub production: String,
    pub info: ProductionInfo,
    /// Crew sorted by department, then role, then name.
    pub crew: Vec<CrewMember>,
    /// Cast by cast ID number.
    pub cast: Vec<CastMember>,
}

fn info(doc: &Doc) -> ProductionInfo {
    let map = doc.get_or_insert_map(PRODUCTION);
    let f = read(&doc.transact(), &map, INFO);
    ProductionInfo {
        company: get(&f, "company"),
        address: get(&f, "address"),
        phone: get(&f, "phone"),
        email: get(&f, "email"),
        icon: get(&f, "icon"),
        color: get(&f, "color"),
        banner: get(&f, "banner"),
        photo: get(&f, "photo"),
        wallpaper: get(&f, "wallpaper"),
        time_zone: get(&f, "time_zone"),
        board_style: get(&f, "board_style"),
    }
}

/// Every typed synopsis, by scene id.
pub(crate) fn synopses(doc: &Doc) -> HashMap<String, String> {
    // Read-only, for the same reason as `people::cast_list`.
    let txn = doc.transact();
    let Some(map) = txn.get_map(SYNOPSES) else {
        return HashMap::new();
    };
    map.iter(&txn)
        .filter_map(|(k, v)| match v {
            Out::Any(Any::String(s)) if !s.is_empty() => Some((k.to_owned(), s.to_string())),
            _ => None,
        })
        .collect()
}

/// Every scene's estimated shooting time in minutes, by scene id.
pub(crate) fn estimates(doc: &Doc) -> HashMap<String, u32> {
    let txn = doc.transact();
    let Some(map) = txn.get_map(ESTIMATES) else {
        return HashMap::new();
    };
    map.iter(&txn)
        .filter_map(|(k, v)| match v {
            Out::Any(Any::String(s)) => s
                .parse::<u32>()
                .ok()
                .filter(|m| *m > 0)
                .map(|m| (k.to_owned(), m)),
            _ => None,
        })
        .collect()
}

impl Workspace {
    pub fn production_info(&self) -> ProductionInfo {
        info(self.catalog.doc())
    }

    pub fn update_production_info(
        &mut self,
        patch: &ProductionInfoPatch,
    ) -> Result<ProductionInfo> {
        let doc = self.catalog.doc();
        let map = doc.get_or_insert_map(PRODUCTION);
        write(
            doc,
            &map,
            INFO,
            &[
                ("company", &patch.company),
                ("address", &patch.address),
                ("phone", &patch.phone),
                ("email", &patch.email),
                ("icon", &patch.icon),
                ("color", &patch.color),
                ("time_zone", &patch.time_zone),
                (
                    "board_style",
                    &patch
                        .board_style
                        .as_ref()
                        .filter(|s| ["", "pictures", "drawings", "blocking"].contains(&s.as_str()))
                        .cloned(),
                ),
                (
                    "banner",
                    &patch.banner.as_ref().filter(|b| b.is_empty()).cloned(),
                ),
                (
                    "photo",
                    &patch.photo.as_ref().filter(|b| b.is_empty()).cloned(),
                ),
                (
                    "wallpaper",
                    &patch.wallpaper.as_ref().filter(|b| b.is_empty()).cloned(),
                ),
            ],
        );
        self.persist_catalog()?;
        Ok(self.production_info())
    }

    /// Puts a picture across the top of Production Home.
    pub fn set_production_banner(&mut self, bytes: &[u8]) -> Result<ProductionInfo> {
        let blob = crate::images::store_image(&self.project, bytes)?;
        let doc = self.catalog.doc();
        let map = doc.get_or_insert_map(PRODUCTION);
        write(doc, &map, INFO, &[("banner", &Some(blob))]);
        self.persist_catalog()?;
        Ok(self.production_info())
    }

    /// Uses a photo as the production's icon.
    pub fn set_production_photo(&mut self, bytes: &[u8]) -> Result<ProductionInfo> {
        let blob = crate::images::store_image(&self.project, bytes)?;
        let doc = self.catalog.doc();
        let map = doc.get_or_insert_map(PRODUCTION);
        write(doc, &map, INFO, &[("photo", &Some(blob))]);
        self.persist_catalog()?;
        Ok(self.production_info())
    }

    /// Puts a picture behind Home and the pages.
    pub fn set_production_wallpaper(&mut self, bytes: &[u8]) -> Result<ProductionInfo> {
        let blob = crate::images::store_image(&self.project, bytes)?;
        let doc = self.catalog.doc();
        let map = doc.get_or_insert_map(PRODUCTION);
        write(doc, &map, INFO, &[("wallpaper", &Some(blob))]);
        self.persist_catalog()?;
        Ok(self.production_info())
    }

    pub fn key_contacts(&self) -> Vec<KeyContact> {
        key_contacts(&self.crew())
    }

    /// Sets (or, with an empty string, clears) a scene's one-line synopsis.
    pub fn set_synopsis(&mut self, sid: &str, text: &str) -> Result<()> {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.chars().count() > SYNOPSIS_MAX {
            return Err(Error::Invalid(format!(
                "keep the synopsis to one short line ({SYNOPSIS_MAX} characters at most)"
            )));
        }
        let doc = self.catalog.doc();
        let map = doc.get_or_insert_map(SYNOPSES);
        {
            let mut txn = doc.transact_mut();
            if text.is_empty() {
                map.remove(&mut txn, sid);
            } else {
                map.insert(&mut txn, sid, text);
            }
        }
        self.persist_catalog()
    }

    /// Sets (or, with `None` or 0, clears) how many minutes a scene should
    /// take to shoot. Call sheets use these for scene times, lunch, and wrap.
    pub fn set_estimate(&mut self, sid: &str, minutes: Option<u32>) -> Result<()> {
        self.require(crate::project::DocumentKind::Stripboard)?;
        if minutes.is_some_and(|m| m > 24 * 60) {
            return Err(Error::Invalid("a scene can't take more than a day".into()));
        }
        let doc = self.catalog.doc();
        let map = doc.get_or_insert_map(ESTIMATES);
        {
            let mut txn = doc.transact_mut();
            match minutes.filter(|m| *m > 0) {
                Some(m) => {
                    map.insert(&mut txn, sid, m.to_string());
                }
                None => {
                    map.remove(&mut txn, sid);
                }
            }
        }
        self.persist_catalog()
    }

    pub(crate) fn estimates(&self) -> HashMap<String, u32> {
        estimates(self.catalog.doc())
    }

    pub(crate) fn synopses(&self) -> HashMap<String, String> {
        synopses(self.catalog.doc())
    }

    pub fn contact_sheet(&self) -> Result<ContactSheet> {
        Ok(ContactSheet {
            production: self.project().manifest().title.clone(),
            info: self.production_info(),
            crew: crate::people::one_per_person(self.crew()),
            cast: self.cast_list()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::people::CrewPatch;

    fn crew(role: &str, name: &str) -> CrewPatch {
        CrewPatch {
            name: Some(name.into()),
            role: Some(role.into()),
            phone: Some("555-0100".into()),
            ..Default::default()
        }
    }

    #[test]
    fn icon_color_and_banner() {
        const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "The Long Night").unwrap();
        ws.update_production_info(&ProductionInfoPatch {
            icon: Some("moon".into()),
            color: Some("#8e4ec6".into()),
            // A banner can't be set by naming a blob, only by a picture.
            banner: Some("abc".into()),
            ..Default::default()
        })
        .unwrap();
        let i = ws.production_info();
        assert_eq!(
            (i.icon.as_str(), i.color.as_str(), i.banner.as_str()),
            ("moon", "#8e4ec6", "")
        );

        let i = ws.set_production_banner(PNG).unwrap();
        assert!(!i.banner.is_empty());
        assert!(ws.referenced_blobs().contains(&i.banner));
        assert!(ws.set_production_banner(b"not a picture").is_err());

        ws.update_production_info(&ProductionInfoPatch {
            banner: Some(String::new()),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(ws.production_info().banner, "");
        assert_eq!(ws.production_info().icon, "moon");

        // A photo as the icon, and back to the preset.
        let i = ws.set_production_photo(PNG).unwrap();
        assert!(ws.referenced_blobs().contains(&i.photo));
        ws.update_production_info(&ProductionInfoPatch {
            photo: Some(String::new()),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(ws.production_info().photo, "");
        let i = ws.set_production_wallpaper(PNG).unwrap();
        assert!(ws.referenced_blobs().contains(&i.wallpaper));
        ws.update_production_info(&ProductionInfoPatch {
            wallpaper: Some("someone-elses-blob".into()),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(
            ws.production_info().wallpaper,
            i.wallpaper,
            "only clearing goes through a patch"
        );
    }

    #[test]
    fn details_contacts_and_synopses_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "The Long Night").unwrap();
        ws.import_script("INT. KITCHEN - NIGHT\n\nMARA\nWhere is he?\n", "Draft")
            .unwrap();
        ws.update_production_info(&ProductionInfoPatch {
            company: Some(" Lantern Films ".into()),
            phone: Some("555-0199".into()),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(ws.production_info().company, "Lantern Films");

        ws.add_crew(&crew("Director", "Sam Lee")).unwrap();
        ws.add_crew(&crew("Gaffer", "Ola")).unwrap();
        ws.add_crew(&crew("producer", "Jo Park")).unwrap();
        let keys = ws.key_contacts();
        let names: Vec<_> = keys.iter().map(|k| k.name.as_str()).collect();
        assert_eq!(
            names,
            ["Jo Park", "Sam Lee"],
            "key roles only, producer first"
        );

        // Strips carry the cast ID numbers of who's in the scene.
        ws.add_element("cast", "MARA", "").unwrap();
        assert_eq!(ws.board().unscheduled[0].cast_ids, [Some(1)]);

        let sid = ws.board().unscheduled[0].sid.clone();
        ws.set_synopsis(&sid, "  Mara waits\n for news. ").unwrap();
        assert_eq!(ws.board().unscheduled[0].synopsis, "Mara waits for news.");
        let id = ws.script_ids()[0];
        assert_eq!(ws.scenes(id).unwrap()[0].synopsis, "Mara waits for news.");
        assert!(
            ws.set_synopsis(&sid, &"x".repeat(SYNOPSIS_MAX + 1))
                .is_err()
        );
        ws.set_synopsis(&sid, "").unwrap();
        assert!(ws.board().unscheduled[0].synopsis.is_empty());

        let sheet = ws.contact_sheet().unwrap();
        assert_eq!(sheet.production, "The Long Night");
        assert_eq!(sheet.crew.len(), 3);
    }
}
