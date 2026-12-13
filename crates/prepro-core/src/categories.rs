//! Script breakdown categories and their default markings.
//!
//! Defaults follow the common industry convention (cast red, stunts orange,
//! and so on; wardrobe circled, makeup and hair with an asterisk, special
//! equipment boxed, production notes underlined). Productions vary, so every
//! project stores its own copy of the palette and can edit it.

use serde::{Deserialize, Serialize};

/// How a tag is drawn on the script page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Marking {
    /// Colored highlight behind the words.
    Highlight,
    /// Words circled.
    Circle,
    /// Asterisk after the words.
    Asterisk,
    /// Words boxed.
    Box,
    /// Words underlined.
    Underline,
}

/// One breakdown category as a project uses it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryStyle {
    /// Stable id stored on tags and elements. Never shown to people.
    pub id: String,
    /// Name shown in the app; editable per project.
    pub label: String,
    /// Display color as `#rrggbb`. Non-highlight markings use it for the mark itself.
    pub color: String,
    pub marking: Marking,
}

/// The palette file shared with the UI, so both sides start from the same defaults.
const DEFAULT_PALETTE_JSON: &str = include_str!("default_palette.json");

/// The palette a new project starts with, in display order.
pub fn default_palette() -> Vec<CategoryStyle> {
    serde_json::from_str(DEFAULT_PALETTE_JSON).expect("default_palette.json is valid")
}

/// Checks a palette a person edited: ids unique and non-empty, colors `#rrggbb`.
pub fn validate_palette(palette: &[CategoryStyle]) -> Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    for c in palette {
        if c.id.trim().is_empty() {
            return Err("a category has an empty id".into());
        }
        // Ids end up in the editor's styles and in file names: keep them plain.
        if c.id.len() > 64
            || !c
                .id
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
        {
            return Err(format!(
                "category id \"{}\" may only use letters, digits, _ and -",
                c.id
            ));
        }
        if !seen.insert(c.id.as_str()) {
            return Err(format!("category id \"{}\" is used twice", c.id));
        }
        if c.label.trim().is_empty() {
            return Err(format!("category \"{}\" needs a name", c.id));
        }
        let hex = c.color.strip_prefix('#').unwrap_or("");
        if hex.len() != 6 || !hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
            return Err(format!(
                "category \"{}\" has color {}, expected #rrggbb",
                c.label, c.color
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_ids_stay_plain() {
        let mut p = default_palette();
        assert!(validate_palette(&p).is_ok());
        p[0].id = "cast\"]{}</style>".into();
        assert!(validate_palette(&p).is_err());
    }

    #[test]
    fn default_palette_matches_convention() {
        let p = default_palette();
        assert_eq!(p.len(), 13);
        assert!(validate_palette(&p).is_ok());
        let get = |id: &str| p.iter().find(|c| c.id == id).unwrap();
        assert_eq!(get("cast").color, "#e5484d");
        assert_eq!(get("wardrobe").marking, Marking::Circle);
        assert_eq!(get("makeup_hair").marking, Marking::Asterisk);
        assert_eq!(get("special_equipment").marking, Marking::Box);
        assert_eq!(get("production_notes").marking, Marking::Underline);
    }

    #[test]
    fn rejects_bad_palettes() {
        let mut p = default_palette();
        p[1].id = "cast".into();
        assert!(validate_palette(&p).unwrap_err().contains("used twice"));
        let mut p = default_palette();
        p[0].color = "red".into();
        assert!(validate_palette(&p).is_err());
    }
}
